//! Multi-line widget evaluation, merge/orphan pruning, flex alignment, and width budgeting.

use unicode_segmentation::UnicodeSegmentation;

use crate::config::{Config, HideCondition, MergeMode, WidgetInstance, widget_ids};
use crate::ingest::RenderContext;
use crate::render::pipeline::{
    NoopPostProcessor, RenderOptions, RenderPostProcessor, RenderedLine, RenderedStatusLine,
    ResolvedSeparator, SeparatorRenderer, SeparatorSlotContext, StandardSeparatorRenderer,
    StyledRun, WidgetHitSpan,
};
use crate::render::style::{
    EffectivePadding, InheritedColors, ResolvedStyle, SpanStyleContext, effective_merge_mode,
    resolve_slot_padding, resolve_span_style_with_context, resolve_widget_base_style_with_context,
    suppresses_separator,
};
use crate::render::width::{display_width_plain, grapheme_width};
use crate::widgets::{
    RenderEvalOptions, RenderedSegment, WidgetCategory, WidgetOutput, WidgetRegistry,
};

const DEFAULT_WIDGET_PRIORITY: u8 = 128;

/// Renders all configured status lines using [`StandardSeparatorRenderer`] and
/// [`NoopPostProcessor`].
#[must_use]
pub fn render_status_line(
    config: &Config,
    ctx: &RenderContext,
    registry: &WidgetRegistry,
    options: &RenderOptions,
) -> RenderedStatusLine {
    render_status_line_with_hooks(
        config,
        ctx,
        registry,
        options,
        &StandardSeparatorRenderer,
        &NoopPostProcessor,
    )
}

/// Renders all configured status lines with injectable v2 [`SeparatorRenderer`] and
/// [`RenderPostProcessor`] hooks.
#[must_use]
pub fn render_status_line_with_hooks(
    config: &Config,
    ctx: &RenderContext,
    registry: &WidgetRegistry,
    options: &RenderOptions,
    separator_renderer: &dyn SeparatorRenderer,
    post_processor: &dyn RenderPostProcessor,
) -> RenderedStatusLine {
    let effective_width = options.resolve_terminal_width(ctx);
    let color_level = options.resolve_color_level(&config.globals);

    let mut lines: Vec<RenderedLine> = config
        .lines
        .iter()
        .enumerate()
        .map(|(line_index, line_cfg)| {
            layout_single_line(
                line_index,
                &line_cfg.widgets,
                config,
                ctx,
                registry,
                options,
                effective_width,
                separator_renderer,
            )
        })
        .collect();

    for line in &mut lines {
        line.reconcile_runs();
    }

    post_processor.process(config, &mut lines);

    for line in &mut lines {
        line.finalize(color_level);
    }

    RenderedStatusLine { lines }
}

enum EvaluatedKind {
    Content(RenderedSegment),
    ExplicitSeparator(RenderedSegment),
    FlexSpacer,
}

struct EvaluatedToken<'a> {
    widget_index: usize,
    instance: &'a WidgetInstance,
    category: Option<WidgetCategory>,
    kind: EvaluatedKind,
    active: bool,
}

impl EvaluatedToken<'_> {
    const fn is_content(&self) -> bool {
        matches!(self.kind, EvaluatedKind::Content(_))
    }

    const fn is_separator(&self) -> bool {
        matches!(self.kind, EvaluatedKind::ExplicitSeparator(_))
    }

    const fn is_flex(&self) -> bool {
        matches!(self.kind, EvaluatedKind::FlexSpacer)
    }
}

struct StyledContentSpan {
    text: String,
    style: ResolvedStyle,
    hyperlink: Option<String>,
    width: usize,
}

struct NormalizedContent<'a> {
    token_pos: usize,
    widget_index: usize,
    instance: &'a WidgetInstance,
    padding: EffectivePadding,
    base_style: ResolvedStyle,
    spans: Vec<StyledContentSpan>,
    content_width: usize,
    merged_with_prev: bool,
    truncated: bool,
}

enum NormalizedItem<'a> {
    Content(NormalizedContent<'a>),
    Separator(ResolvedSeparator),
    FlexSpacer,
}

struct NormalizedLine<'a> {
    items: Vec<NormalizedItem<'a>>,
    content_count: usize,
    flex_count: usize,
    content_and_sep_width: usize,
}

#[derive(Clone, Copy)]
enum FlexMode {
    Unbounded,
    Bounded(usize),
    Collapsed,
}

#[allow(clippy::too_many_arguments)]
fn layout_single_line(
    line_index: usize,
    widgets: &[WidgetInstance],
    config: &Config,
    ctx: &RenderContext,
    registry: &WidgetRegistry,
    options: &RenderOptions,
    effective_width: Option<usize>,
    separator_renderer: &dyn SeparatorRenderer,
) -> RenderedLine {
    let mut tokens = evaluate_line_widgets(widgets, config, ctx, registry, options);
    let mut norm = normalize_tokens(line_index, &tokens, config, separator_renderer);

    if norm.content_count == 0 {
        return RenderedLine::empty(line_index);
    }

    let Some(max_width) = effective_width else {
        return materialize_line(line_index, norm, FlexMode::Unbounded);
    };

    // Stage 2: Hide lowest-priority content widgets (highest numeric priority first,
    // tie-breaking right-to-left) while keeping at least one surviving content widget.
    while norm.content_count > 1 && norm.content_and_sep_width > max_width {
        let Some((victim_token_pos, _)) = norm
            .items
            .iter()
            .filter_map(|item| match item {
                NormalizedItem::Content(c) => Some((
                    c.token_pos,
                    (
                        c.instance.priority.unwrap_or(DEFAULT_WIDGET_PRIORITY),
                        c.widget_index,
                    ),
                )),
                NormalizedItem::Separator(_) | NormalizedItem::FlexSpacer => None,
            })
            .max_by_key(|&(_, key)| key)
        else {
            break;
        };

        tokens[victim_token_pos].active = false;
        let mut remaining_content = norm.content_count - 1;
        cascade_merge_target_hidden(&mut tokens, victim_token_pos, &mut remaining_content);

        norm = normalize_tokens(line_index, &tokens, config, separator_renderer);
        if norm.content_count == 0 {
            return RenderedLine::empty(line_index);
        }
    }

    // Stage 3: If still overflowing, strip padding if max_width <= padding.total() and
    // truncate widest surviving widget(s) on grapheme boundaries. Keep FlexSpacers collapsed
    // to 0 cells so grapheme-boundary rounding never re-inserts flex padding.
    if norm.content_and_sep_width > max_width {
        truncate_overflowing_line(&mut norm, max_width);
        return materialize_line(line_index, norm, FlexMode::Collapsed);
    }

    materialize_line(line_index, norm, FlexMode::Bounded(max_width))
}

fn evaluate_line_widgets<'a>(
    widgets: &'a [WidgetInstance],
    config: &Config,
    ctx: &RenderContext,
    registry: &WidgetRegistry,
    options: &RenderOptions,
) -> Vec<EvaluatedToken<'a>> {
    let mut tokens = Vec::with_capacity(widgets.len());
    let mut prev_hidden = false;
    let nerd_font = options.resolve_nerd_font(&config.globals);

    for (widget_index, instance) in widgets.iter().enumerate() {
        let eval = RenderEvalOptions {
            merge_target_hidden: prev_hidden,
            home_dir: options.home_dir.clone(),
            nerd_font,
        };
        let category = registry
            .get(&instance.widget_type)
            .map(|w| w.descriptor().category);
        let output = registry.render_widget(ctx, instance, &config.globals, eval);

        match output {
            WidgetOutput::Hidden => {
                if instance.widget_type != widget_ids::SEPARATOR {
                    prev_hidden = true;
                }
            }
            WidgetOutput::FlexSpacer => {
                prev_hidden = false;
                tokens.push(EvaluatedToken {
                    widget_index,
                    instance,
                    category,
                    kind: EvaluatedKind::FlexSpacer,
                    active: true,
                });
            }
            WidgetOutput::Visible(segment) => {
                if segment.is_empty() {
                    if !segment.is_separator && instance.widget_type != widget_ids::SEPARATOR {
                        prev_hidden = true;
                    }
                    continue;
                }
                if segment.is_separator {
                    tokens.push(EvaluatedToken {
                        widget_index,
                        instance,
                        category,
                        kind: EvaluatedKind::ExplicitSeparator(segment),
                        active: true,
                    });
                } else {
                    prev_hidden = false;
                    tokens.push(EvaluatedToken {
                        widget_index,
                        instance,
                        category,
                        kind: EvaluatedKind::Content(segment),
                        active: true,
                    });
                }
            }
        }
    }

    tokens
}

fn cascade_merge_target_hidden(
    tokens: &mut [EvaluatedToken<'_>],
    dropped_pos: usize,
    remaining_content: &mut usize,
) {
    for token in tokens.iter_mut().skip(dropped_pos + 1) {
        if !token.active {
            continue;
        }

        if token
            .instance
            .hide_when
            .contains(&HideCondition::MergeTargetHidden)
        {
            match token.kind {
                EvaluatedKind::Content(_) => {
                    if *remaining_content > 1 {
                        token.active = false;
                        *remaining_content -= 1;
                    } else {
                        break;
                    }
                }
                EvaluatedKind::ExplicitSeparator(_) | EvaluatedKind::FlexSpacer => {
                    token.active = false;
                }
            }
        } else if !token.is_separator() {
            break;
        }
    }
}

fn normalize_tokens<'a>(
    line_index: usize,
    tokens: &[EvaluatedToken<'a>],
    config: &'a Config,
    separator_renderer: &dyn SeparatorRenderer,
) -> NormalizedLine<'a> {
    let active_positions: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(pos, tok)| tok.active.then_some(pos))
        .collect();

    let has_content = active_positions.iter().any(|&pos| tokens[pos].is_content());
    if !has_content {
        return NormalizedLine {
            items: Vec::new(),
            content_count: 0,
            flex_count: 0,
            content_and_sep_width: 0,
        };
    }

    // Prune leading, trailing, duplicate, flex-adjacent, and merge-suppressed explicit separators.
    let mut kept_positions: Vec<usize> = Vec::with_capacity(active_positions.len());
    for (idx, &pos) in active_positions.iter().enumerate() {
        let tok = &tokens[pos];
        if !tok.is_separator() {
            kept_positions.push(pos);
            continue;
        }

        let valid_left = kept_positions
            .iter()
            .rev()
            .find_map(|&prev_pos| {
                let prev = &tokens[prev_pos];
                if prev.is_content() {
                    Some(true)
                } else if prev.is_flex() || prev.is_separator() {
                    Some(false)
                } else {
                    None
                }
            })
            .unwrap_or(false);

        if !valid_left {
            continue;
        }

        let valid_right = active_positions[idx + 1..]
            .iter()
            .find_map(|&next_pos| {
                let next = &tokens[next_pos];
                if next.is_content() {
                    Some(!suppresses_separator(effective_merge_mode(next.instance)))
                } else if next.is_flex() {
                    Some(false)
                } else {
                    None
                }
            })
            .unwrap_or(false);

        if valid_right {
            kept_positions.push(pos);
        }
    }

    // Prune trailing FlexSpacers (no surviving Content token after them) and collapse
    // consecutive FlexSpacers into a single FlexSpacer.
    let Some(last_content_slot) = kept_positions
        .iter()
        .rposition(|&pos| tokens[pos].is_content())
    else {
        return NormalizedLine {
            items: Vec::new(),
            content_count: 0,
            flex_count: 0,
            content_and_sep_width: 0,
        };
    };

    let mut collapsed_positions: Vec<usize> = Vec::with_capacity(last_content_slot + 1);
    for &pos in &kept_positions[..=last_content_slot] {
        if tokens[pos].is_flex()
            && collapsed_positions
                .last()
                .is_some_and(|&prev_pos| tokens[prev_pos].is_flex())
        {
            continue;
        }
        collapsed_positions.push(pos);
    }
    let kept_positions = collapsed_positions;

    // Resolve merge boundaries, padding, styles, and InheritedColors left-to-right across
    // surviving Content tokens.
    let content_slots: Vec<usize> = kept_positions
        .iter()
        .enumerate()
        .filter_map(|(slot_idx, &pos)| tokens[pos].is_content().then_some(slot_idx))
        .collect();

    let mut content_data: Vec<Option<NormalizedContent<'a>>> =
        (0..kept_positions.len()).map(|_| None).collect();
    let mut inherited = InheritedColors::default();

    for (c_idx, &slot_idx) in content_slots.iter().enumerate() {
        let pos = kept_positions[slot_idx];
        let tok = &tokens[pos];
        let EvaluatedKind::Content(ref segment) = tok.kind else {
            continue;
        };

        let merged_with_prev = slot_idx > 0
            && tokens[kept_positions[slot_idx - 1]].is_content()
            && suppresses_separator(effective_merge_mode(tok.instance));
        let left_merge = if merged_with_prev {
            effective_merge_mode(tok.instance)
        } else {
            MergeMode::Off
        };

        let next_merges_into_this = content_slots
            .get(c_idx + 1)
            .filter(|&&next_slot| next_slot == slot_idx + 1)
            .map(|&next_slot| effective_merge_mode(tokens[kept_positions[next_slot]].instance))
            .unwrap_or(MergeMode::Off);

        let padding = resolve_slot_padding(
            config.globals.default_padding,
            left_merge,
            next_merges_into_this,
        );
        let style_ctx =
            SpanStyleContext::new(&tok.instance.widget_type, tok.category, segment.severity);
        let base_style = resolve_widget_base_style_with_context(
            tok.instance,
            &config.globals,
            inherited,
            style_ctx,
        );

        let mut spans = Vec::with_capacity(segment.spans.len());
        let mut content_width = 0usize;
        for span in &segment.spans {
            if span.text.is_empty() {
                continue;
            }
            let style = resolve_span_style_with_context(
                span,
                tok.instance,
                &config.globals,
                inherited,
                style_ctx,
            );
            let width = display_width_plain(&span.text);
            content_width += width;
            spans.push(StyledContentSpan {
                text: span.text.clone(),
                style,
                hyperlink: span.hyperlink.clone(),
                width,
            });
        }

        inherited = inherited.advance(tok.instance, Some(segment), &config.globals);

        content_data[slot_idx] = Some(NormalizedContent {
            token_pos: pos,
            widget_index: tok.widget_index,
            instance: tok.instance,
            padding,
            base_style,
            spans,
            content_width,
            merged_with_prev,
            truncated: false,
        });
    }

    // Build ordered NormalizedItems and resolve inter-widget separators via SeparatorRenderer.
    let mut items: Vec<NormalizedItem<'a>> = Vec::with_capacity(kept_positions.len() * 2);
    let mut flex_count = 0usize;
    let mut content_and_sep_width = 0usize;
    let mut prev_content_meta: Option<(usize, &'a WidgetInstance, ResolvedStyle)> = None;
    let mut pending_explicit_sep: Option<usize> = None;

    for (slot_idx, &pos) in kept_positions.iter().enumerate() {
        let tok = &tokens[pos];
        if tok.is_flex() {
            items.push(NormalizedItem::FlexSpacer);
            flex_count += 1;
            prev_content_meta = None;
            pending_explicit_sep = None;
            continue;
        }

        if tok.is_separator() {
            pending_explicit_sep = Some(pos);
            continue;
        }

        let Some(content) = content_data[slot_idx].take() else {
            continue;
        };

        if let Some((left_widget_index, left_instance, left_style)) = prev_content_meta
            && !content.merged_with_prev
        {
            let (explicit_widget_index, explicit_instance, explicit_segment) =
                match pending_explicit_sep {
                    Some(sep_pos) => match &tokens[sep_pos].kind {
                        EvaluatedKind::ExplicitSeparator(seg) => (
                            Some(tokens[sep_pos].widget_index),
                            Some(tokens[sep_pos].instance),
                            Some(seg),
                        ),
                        _ => (None, None, None),
                    },
                    None => (None, None, None),
                };

            let slot_ctx = SeparatorSlotContext {
                line_index,
                globals: &config.globals,
                explicit_widget_index,
                explicit_instance,
                explicit_segment,
                left_widget_index,
                left_instance,
                left_style,
                right_widget_index: content.widget_index,
                right_instance: content.instance,
                right_style: content.base_style,
            };

            if let Some(resolved_sep) = separator_renderer.render_separator(&slot_ctx)
                && !resolved_sep.text.is_empty()
            {
                content_and_sep_width += display_width_plain(&resolved_sep.text);
                items.push(NormalizedItem::Separator(resolved_sep));
            }
        }

        pending_explicit_sep = None;
        prev_content_meta = Some((content.widget_index, content.instance, content.base_style));
        content_and_sep_width += content.padding.total() + content.content_width;
        items.push(NormalizedItem::Content(content));
    }

    NormalizedLine {
        items,
        content_count: content_slots.len(),
        flex_count,
        content_and_sep_width,
    }
}

fn truncate_overflowing_line(norm: &mut NormalizedLine<'_>, max_width: usize) {
    // Stage 3 deals with the remaining surviving widget(s) after flex collapse and priority
    // hiding. If more than one content widget ever reached this stage, shrink the widest one(s).
    let mut excess = norm.content_and_sep_width.saturating_sub(max_width);
    while excess > 0 {
        let Some(widest_idx) = norm
            .items
            .iter()
            .enumerate()
            .filter_map(|(idx, item)| match item {
                NormalizedItem::Content(c) if c.padding.total() + c.content_width > 0 => {
                    Some((idx, c.padding.total() + c.content_width))
                }
                _ => None,
            })
            .max_by_key(|&(idx, width)| (width, idx))
            .map(|(idx, _)| idx)
        else {
            break;
        };

        let NormalizedItem::Content(ref mut content) = norm.items[widest_idx] else {
            break;
        };

        let current_total = content.padding.total() + content.content_width;
        let target_total = current_total.saturating_sub(excess);
        let pad_total = content.padding.total();

        let content_budget = if target_total <= pad_total {
            content.padding = EffectivePadding::new(0, 0);
            target_total
        } else {
            target_total - pad_total
        };

        let new_content_width =
            truncate_content_spans(&mut content.spans, content.base_style, content_budget);
        content.content_width = new_content_width;
        content.truncated = true;

        let new_total = content.padding.total() + new_content_width;
        let reduced = current_total.saturating_sub(new_total);
        if reduced == 0 {
            break;
        }
        norm.content_and_sep_width = norm.content_and_sep_width.saturating_sub(reduced);
        excess = norm.content_and_sep_width.saturating_sub(max_width);
    }
}

fn truncate_content_spans(
    spans: &mut Vec<StyledContentSpan>,
    base_style: ResolvedStyle,
    max_width: usize,
) -> usize {
    let total_width: usize = spans.iter().map(|s| s.width).sum();
    if total_width <= max_width {
        return total_width;
    }

    if max_width == 0 {
        spans.clear();
        return 0;
    }

    let use_ellipsis = max_width >= 4;
    let prefix_budget = if use_ellipsis {
        max_width - 3
    } else {
        max_width
    };

    let fallback_style = spans.first().map_or(base_style, |s| s.style);
    let mut kept: Vec<StyledContentSpan> = Vec::with_capacity(spans.len() + 1);
    let mut used = 0usize;

    for span in spans.iter() {
        let mut out = String::new();
        let mut out_width = 0usize;
        let mut stopped = false;

        for g in span.text.graphemes(true) {
            let gw = grapheme_width(g);
            if used + gw > prefix_budget {
                stopped = true;
                break;
            }
            out.push_str(g);
            out_width += gw;
            used += gw;
        }

        if !out.is_empty() {
            kept.push(StyledContentSpan {
                text: out,
                style: span.style,
                hyperlink: span.hyperlink.clone(),
                width: out_width,
            });
        }

        if stopped {
            break;
        }
    }

    if use_ellipsis {
        if let Some(last) = kept.last_mut()
            && last.hyperlink.is_none()
        {
            last.text.push_str("...");
            last.width += 3;
        } else {
            let ellipsis_style = kept.last().map_or(fallback_style, |s| s.style);
            kept.push(StyledContentSpan {
                text: "...".to_owned(),
                style: ellipsis_style,
                hyperlink: None,
                width: 3,
            });
        }
        used += 3;
    }

    *spans = kept;
    used
}

fn materialize_line(
    line_index: usize,
    norm: NormalizedLine<'_>,
    flex_mode: FlexMode,
) -> RenderedLine {
    let (base_flex, flex_remainder) = match flex_mode {
        FlexMode::Unbounded => (1usize, 0usize),
        FlexMode::Bounded(max_width)
            if norm.flex_count > 0 && norm.content_and_sep_width <= max_width =>
        {
            let spare = max_width - norm.content_and_sep_width;
            (spare / norm.flex_count, spare % norm.flex_count)
        }
        FlexMode::Bounded(_) | FlexMode::Collapsed => (0usize, 0usize),
    };

    let mut styled_runs = Vec::with_capacity(norm.items.len() * 3);
    let mut widget_spans = Vec::with_capacity(norm.content_count);
    let mut flex_seen = 0usize;
    let mut seen_content = false;

    for item in norm.items {
        match item {
            NormalizedItem::FlexSpacer => {
                let width = match flex_mode {
                    // Trailing FlexSpacers were already pruned in normalize_tokens, so in unbounded
                    // mode a FlexSpacer separates visible content iff Content appeared before it.
                    FlexMode::Unbounded => usize::from(seen_content),
                    FlexMode::Bounded(_) => {
                        let w = base_flex + usize::from(flex_seen < flex_remainder);
                        flex_seen += 1;
                        w
                    }
                    FlexMode::Collapsed => 0,
                };
                if width > 0 {
                    styled_runs.push(StyledRun::from_style(
                        " ".repeat(width),
                        ResolvedStyle::NONE,
                        None,
                        None,
                    ));
                }
            }
            NormalizedItem::Separator(sep) => {
                if !sep.text.is_empty() {
                    styled_runs.push(StyledRun::from_style(sep.text, sep.style, None, None));
                }
            }
            NormalizedItem::Content(content) => {
                seen_content = true;
                if content.padding.left > 0 {
                    styled_runs.push(StyledRun::from_style(
                        " ".repeat(usize::from(content.padding.left)),
                        content.base_style,
                        None,
                        Some(content.widget_index),
                    ));
                }

                for span in content.spans {
                    if !span.text.is_empty() {
                        styled_runs.push(StyledRun::from_style(
                            span.text,
                            span.style,
                            span.hyperlink,
                            Some(content.widget_index),
                        ));
                    }
                }

                if content.padding.right > 0 {
                    styled_runs.push(StyledRun::from_style(
                        " ".repeat(usize::from(content.padding.right)),
                        content.base_style,
                        None,
                        Some(content.widget_index),
                    ));
                }

                widget_spans.push(WidgetHitSpan {
                    line_index,
                    widget_index: content.widget_index,
                    widget_id: content.instance.id.clone(),
                    widget_type: content.instance.widget_type.clone(),
                    start_col: 0,
                    end_col: 0,
                    truncated: content.truncated,
                    merged_with_prev: content.merged_with_prev,
                });
            }
        }
    }

    RenderedLine {
        line_index,
        ansi: String::new(),
        plain: String::new(),
        display_width: 0,
        styled_runs,
        widget_spans,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::config::{BasicColor, ColorSpec, LineConfig, PaddingSpec};
    use crate::ingest::{PayloadDecodeStatus, StdinPayload};
    use crate::render::width::strip_ansi;

    fn text_widget(text: &str) -> WidgetInstance {
        let mut inst = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        inst.options.insert("text".to_owned(), json!(text));
        inst
    }

    fn sep_widget(text: &str) -> WidgetInstance {
        let mut inst = WidgetInstance::new(widget_ids::SEPARATOR);
        inst.options.insert("text".to_owned(), json!(text));
        inst
    }

    #[test]
    fn evaluates_merge_target_hidden_chain_and_preserves_empty_lines() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::new(
            StdinPayload::default(),
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );

        let mut dep1 = text_widget("dep1");
        dep1.merge = Some(MergeMode::Merge);
        dep1.hide_when = vec![HideCondition::MergeTargetHidden];

        let mut dep2 = text_widget("dep2");
        dep2.merge = Some(MergeMode::MergeNoPadding);
        dep2.hide_when = vec![HideCondition::MergeTargetHidden];

        let mut hidden_line_widget = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        hidden_line_widget.hide_when = vec![HideCondition::Empty];

        let config = Config {
            lines: vec![
                LineConfig {
                    widgets: vec![
                        WidgetInstance::new(widget_ids::GIT_STATUS)
                            .with_hide_when(vec![HideCondition::NoVcs]),
                        dep1,
                        dep2,
                        text_widget("survivor"),
                    ],
                    ..LineConfig::default()
                },
                LineConfig {
                    widgets: vec![hidden_line_widget],
                    ..LineConfig::default()
                },
            ],
            ..Config::default()
        };

        let rendered = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
        assert_eq!(rendered.lines.len(), 2);

        assert_eq!(rendered.lines[0].plain, " survivor ");
        assert_eq!(rendered.lines[0].widget_spans.len(), 1);
        assert_eq!(rendered.lines[0].widget_spans[0].widget_index, 3);

        assert_eq!(rendered.lines[1].line_index, 1);
        assert_eq!(rendered.lines[1].plain, "");
        assert_eq!(rendered.lines[1].ansi, "");
        assert_eq!(rendered.lines[1].display_width, 0);
        assert!(rendered.lines[1].styled_runs.is_empty());
        assert!(rendered.lines[1].widget_spans.is_empty());
    }

    #[test]
    fn prunes_orphan_separators_and_applies_merge_padding_and_inherit_colors() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let mut left = text_widget("A");
        left.fg = Some(ColorSpec::Basic(BasicColor::BrightCyan));
        left.bg = Some(ColorSpec::Basic(BasicColor::Black));

        let mut merged = text_widget("B");
        merged.merge = Some(MergeMode::Merge);

        let mut merged_no_pad = text_widget("C");
        merged_no_pad.merge = Some(MergeMode::MergeNoPadding);

        let mut hidden_mid = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        hidden_mid.hide_when = vec![HideCondition::Empty];

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    sep_widget("::"),
                    left,
                    merged,
                    merged_no_pad,
                    sep_widget("::"),
                    hidden_mid,
                    sep_widget("!!"),
                    text_widget("D"),
                    sep_widget("::"),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    sep_widget("::"),
                    text_widget("E"),
                    sep_widget("::"),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.inherit_colors = true;
        config.globals.color_level = crate::config::ColorLevel::Truecolor;

        let rendered = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
        let line = &rendered.lines[0];
        // A(" A "), B(" B"), C("C "), explicit "::" (deduped from :: + !!), D(" D "), flex(" "), E(" E ")
        assert_eq!(line.plain, " A  BC :: D   E ");
        assert_eq!(line.widget_spans.len(), 5);
        assert!(!line.widget_spans[0].merged_with_prev);
        assert!(line.widget_spans[1].merged_with_prev);
        assert!(line.widget_spans[2].merged_with_prev);
        assert!(!line.widget_spans[3].merged_with_prev);
        assert!(!line.widget_spans[4].merged_with_prev);

        // Inherited colors flow from A into B and C
        let b_run = line
            .styled_runs
            .iter()
            .find(|r| r.text == "B")
            .expect("B run");
        assert_eq!(b_run.fg, Some(ColorSpec::Basic(BasicColor::BrightCyan)));
        assert_eq!(b_run.bg, Some(ColorSpec::Basic(BasicColor::Black)));
    }

    #[test]
    fn overflow_cascade_collapses_flex_drops_priority_rtl_and_truncates_last_widget() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let mut low_left = text_widget("LOW_L");
        low_left.priority = Some(200);
        let mut low_right = text_widget("LOW_R");
        low_right.priority = Some(200);
        let mid = text_widget("MID");
        let mut high = text_widget("HIGH_CORE_TITLE");
        high.priority = Some(1);

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    high,
                    low_left,
                    mid,
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    low_right,
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.default_padding = PaddingSpec::uniform(0);
        config.globals.default_separator = Some("|".to_owned());

        // Fit with spare flex width: 15 + 1 + 5 + 1 + 3 + flex + 5 = 30 -> at 36, flex gets 6 spaces
        let wide = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(36),
        );
        assert_eq!(wide.lines[0].display_width, 36);
        assert_eq!(wide.lines[0].plain, "HIGH_CORE_TITLE|LOW_L|MID      LOW_R");

        // At 26 cols: flex collapses (30 > 26), drops low_right (prio 200, rightmost), and the
        // now-trailing FlexSpacer is pruned -> HIGH_CORE_TITLE|LOW_L|MID = 25 <= 26 (no trailing space).
        let drop_rtl = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(26),
        );
        assert_eq!(drop_rtl.lines[0].plain, "HIGH_CORE_TITLE|LOW_L|MID");
        assert_eq!(drop_rtl.lines[0].display_width, 25);

        // At 19 cols: drops LOW_R (200), then LOW_L (200) -> HIGH_CORE_TITLE|MID = 19 <= 19
        let drop_both_low = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(19),
        );
        assert_eq!(drop_both_low.lines[0].plain, "HIGH_CORE_TITLE|MID");

        // At 10 cols: drops MID (default 128), truncates HIGH_CORE_TITLE to 10 cols with "..."
        let narrow = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(10),
        );
        assert_eq!(narrow.lines[0].plain, "HIGH_CO...");
        assert_eq!(narrow.lines[0].display_width, 10);
        assert!(narrow.lines[0].widget_spans[0].truncated);

        // Ultra-narrow 3 cols: hard-clip without "..."
        let ultra = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(3),
        );
        assert_eq!(ultra.lines[0].plain, "HIG");
        assert_eq!(ultra.lines[0].display_width, 3);
        assert!(ultra.lines[0].widget_spans[0].truncated);

        // Zero-width override: empty string, truncated = true, no panic
        let zero = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(0),
        );
        assert_eq!(zero.lines[0].plain, "");
        assert_eq!(zero.lines[0].display_width, 0);
        assert!(zero.lines[0].widget_spans[0].truncated);
        assert!(zero.hit_test(0, 0).is_none());
        assert_eq!(strip_ansi(&zero.lines[0].ansi), "");
    }

    #[test]
    fn prunes_trailing_collapses_consecutive_and_handles_leading_flex_spacers() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let mut hidden_a = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        hidden_a.hide_when = vec![HideCondition::Empty];
        let mut hidden_b = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        hidden_b.hide_when = vec![HideCondition::Empty];

        // 1) Trailing FlexSpacer pruned after initial hide (both bounded and unbounded).
        let mut trailing_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    text_widget("LEFT"),
                    sep_widget("::"),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    hidden_b.clone(),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        trailing_cfg.globals.default_padding = PaddingSpec::uniform(0);

        let trailing_unbounded =
            render_status_line(&trailing_cfg, &ctx, &registry, &RenderOptions::default());
        assert_eq!(trailing_unbounded.lines[0].plain, "LEFT");
        assert_eq!(trailing_unbounded.lines[0].display_width, 4);

        let trailing_bounded = render_status_line(
            &trailing_cfg,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(20),
        );
        assert_eq!(trailing_bounded.lines[0].plain, "LEFT");
        assert_eq!(trailing_bounded.lines[0].display_width, 4);

        // 2) Consecutive FlexSpacers collapse when middle widget hides ([A, Flex, hidden_B, Flex, C]).
        let mut consecutive_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    text_widget("A"),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    hidden_b,
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    text_widget("C"),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        consecutive_cfg.globals.default_padding = PaddingSpec::uniform(0);

        let consecutive_unbounded =
            render_status_line(&consecutive_cfg, &ctx, &registry, &RenderOptions::default());
        assert_eq!(consecutive_unbounded.lines[0].plain, "A C");
        assert_eq!(consecutive_unbounded.lines[0].display_width, 3);

        let consecutive_bounded = render_status_line(
            &consecutive_cfg,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(8),
        );
        assert_eq!(consecutive_bounded.lines[0].plain, "A      C");
        assert_eq!(consecutive_bounded.lines[0].display_width, 8);

        // 3) Leading FlexSpacer: no leading space when unbounded, right-aligns B when bounded.
        let mut leading_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    hidden_a,
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    text_widget("RIGHT"),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        leading_cfg.globals.default_padding = PaddingSpec::uniform(0);

        let leading_unbounded =
            render_status_line(&leading_cfg, &ctx, &registry, &RenderOptions::default());
        assert_eq!(leading_unbounded.lines[0].plain, "RIGHT");
        assert_eq!(leading_unbounded.lines[0].display_width, 5);

        let leading_bounded = render_status_line(
            &leading_cfg,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(12),
        );
        assert_eq!(leading_bounded.lines[0].plain, "       RIGHT");
        assert_eq!(leading_bounded.lines[0].display_width, 12);
        assert!(leading_bounded.hit_test(0, 6).is_none());
        assert_eq!(leading_bounded.hit_test(0, 7).unwrap().widget_index, 2);

        // 4) Bounded between-content FlexSpacer re-expands when a left-side low-priority widget drops.
        let mut core_l = text_widget("CORE_L");
        core_l.priority = Some(1);
        let mut low_l = text_widget("LOW_LEFT");
        low_l.priority = Some(200);
        let mut core_r = text_widget("CORE_R");
        core_r.priority = Some(1);

        let mut reexpand_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    core_l,
                    low_l,
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    core_r,
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        reexpand_cfg.globals.default_padding = PaddingSpec::uniform(0);
        reexpand_cfg.globals.default_separator = Some("|".to_owned());

        // Total without flex = 6 + 1 + 8 + 6 = 21. At width 18: LOW_LEFT drops,
        // leaving CORE_L (6) + flex + CORE_R (6) -> flex re-expands to 6 spaces.
        let reexpanded = render_status_line(
            &reexpand_cfg,
            &ctx,
            &registry,
            &RenderOptions::default().with_terminal_width(18),
        );
        assert_eq!(reexpanded.lines[0].plain, "CORE_L      CORE_R");
        assert_eq!(reexpanded.lines[0].display_width, 18);
    }
}
