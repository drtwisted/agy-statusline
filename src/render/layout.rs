//! Multi-line widget evaluation, merge/orphan pruning, flex alignment, and width budgeting.

use unicode_segmentation::UnicodeSegmentation;

use crate::config::{
    BasicColor, CapJoinMode, CenterMode, ColorSpec, Config, GlobalConfig, HideCondition, MergeMode,
    WidgetInstance, widget_ids,
};
use crate::ingest::RenderContext;
use crate::render::caps::{
    CapSide, ResolvedCap, contains_solid_cap_glyph, resolve_cap_fg, resolve_cap_for_slot_on_side,
    resolve_cap_symbol, resolve_chained_boundary, sanitize_symbol,
};
use crate::render::pipeline::{
    NoopPostProcessor, RenderOptions, RenderPostProcessor, RenderedLine, RenderedStatusLine,
    ResolvedSeparator, SeparatorRenderer, SeparatorSlotContext, StandardSeparatorRenderer,
    StyledRun, WidgetHitSpan,
};
use crate::render::style::{
    EffectivePadding, InheritedColors, ResolvedStyle, SpanStyleContext, effective_merge_mode,
    is_capsule_mode_active, resolve_slot_padding, resolve_span_style_with_context,
    resolve_widget_base_style_with_context, suppresses_separator,
};
use crate::render::width::{display_width_plain, grapheme_width};
use crate::widgets::{
    RenderEvalOptions, RenderedSegment, WidgetCategory, WidgetOutput, WidgetRegistry,
};

const DEFAULT_WIDGET_PRIORITY: u8 = 128;
const UNBOUNDED_EDIT_FLEX_WIDTH: usize = 12;

const EDIT_GHOST_STYLE: ResolvedStyle = ResolvedStyle {
    fg: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
    bg: None,
    bold: false,
    dim: true,
};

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
    /// Edit-mode dimmed ghost chip for a `Hidden`/empty widget or explicit `separator`.
    EditGhost(String),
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
        matches!(
            self.kind,
            EvaluatedKind::Content(_) | EvaluatedKind::EditGhost(_)
        )
    }

    const fn is_real_content(&self) -> bool {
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
    raw_start_cap: Option<String>,
    start_cap_fg: Option<ColorSpec>,
    leading_cap: Option<ResolvedCap>,
    leading_cap_width: usize,
    raw_end_cap: Option<String>,
    end_cap_fg: Option<ColorSpec>,
    trailing_cap: Option<ResolvedCap>,
    trailing_cap_width: usize,
    chained_with_prev: bool,
    chained_boundary_raw: Option<String>,
    chained_right_bg: Option<ColorSpec>,
    chained_boundary: Option<ResolvedCap>,
    chained_boundary_width: usize,
    caps_stripped: bool,
    merged_with_prev: bool,
    truncated: bool,
    is_edit_ghost: bool,
}

impl NormalizedContent<'_> {
    const fn total_width(&self) -> usize {
        self.leading_cap_width
            + self.padding.total()
            + self.content_width
            + self.trailing_cap_width
            + self.chained_boundary_width
    }

    fn has_leading_space(&self) -> bool {
        self.leading_cap.is_none()
            && (self.padding.left > 0
                || self.spans.first().is_some_and(|s| s.text.starts_with(' ')))
    }

    fn has_trailing_space(&self) -> bool {
        self.trailing_cap.is_none()
            && self.chained_boundary.is_none()
            && (self.padding.right > 0 || self.spans.last().is_some_and(|s| s.text.ends_with(' ')))
    }
}

enum NormalizedItem<'a> {
    Content(Box<NormalizedContent<'a>>),
    Separator(ResolvedSeparator),
    FlexSpacer {
        widget_index: usize,
        instance: &'a WidgetInstance,
    },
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
    let nerd_font = options.resolve_nerd_font(&config.globals);
    let edit_mode = options.edit_mode;
    let mut tokens = evaluate_line_widgets(widgets, config, ctx, registry, options);
    let mut norm = normalize_tokens(
        line_index,
        &tokens,
        config,
        nerd_font,
        edit_mode,
        separator_renderer,
    );

    if norm.content_count == 0 && !(edit_mode && norm.flex_count > 0) {
        return RenderedLine::empty(line_index);
    }

    let Some(max_width) = effective_width else {
        return materialize_line(
            line_index,
            norm,
            FlexMode::Unbounded,
            None,
            &config.globals,
            nerd_font,
            edit_mode,
        );
    };

    // Stage 2: Hide lowest-priority content widgets (dropping edit-only ghost chips before
    // real visible widgets, then highest numeric priority first, tie-breaking right-to-left)
    // while keeping at least one surviving content widget.
    while norm.content_count > 1 && norm.content_and_sep_width > max_width {
        let Some((victim_token_pos, victim_is_ghost)) = norm
            .items
            .iter()
            .filter_map(|item| match item {
                NormalizedItem::Content(c) => Some((
                    c.token_pos,
                    c.is_edit_ghost,
                    (
                        c.is_edit_ghost,
                        c.instance.priority.unwrap_or(DEFAULT_WIDGET_PRIORITY),
                        c.widget_index,
                    ),
                )),
                NormalizedItem::Separator(_) | NormalizedItem::FlexSpacer { .. } => None,
            })
            .max_by_key(|&(_, _, key)| key)
            .map(|(pos, is_ghost, _)| (pos, is_ghost))
        else {
            break;
        };

        tokens[victim_token_pos].active = false;
        let mut remaining_content = norm.content_count - 1;
        if !victim_is_ghost {
            cascade_merge_target_hidden(&mut tokens, victim_token_pos, &mut remaining_content);
        }

        norm = normalize_tokens(
            line_index,
            &tokens,
            config,
            nerd_font,
            edit_mode,
            separator_renderer,
        );
        if norm.content_count == 0 && !(edit_mode && norm.flex_count > 0) {
            return RenderedLine::empty(line_index);
        }
    }

    // Stage 3: If still overflowing, strip caps & padding if target_total <= chrome_total and
    // truncate widest surviving widget(s) on grapheme boundaries. Keep FlexSpacers collapsed
    // to 0 cells so grapheme-boundary rounding never re-inserts flex padding.
    if norm.content_and_sep_width > max_width {
        truncate_overflowing_line(&mut norm, max_width);
        return materialize_line(
            line_index,
            norm,
            FlexMode::Collapsed,
            Some(max_width),
            &config.globals,
            nerd_font,
            edit_mode,
        );
    }

    materialize_line(
        line_index,
        norm,
        FlexMode::Bounded(max_width),
        Some(max_width),
        &config.globals,
        nerd_font,
        edit_mode,
    )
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
    let edit_mode = options.edit_mode;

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
                if edit_mode {
                    tokens.push(EvaluatedToken {
                        widget_index,
                        instance,
                        category,
                        kind: EvaluatedKind::EditGhost(format_edit_ghost_label(
                            &instance.widget_type,
                        )),
                        active: true,
                    });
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
                if segment.is_separator || instance.widget_type == widget_ids::SEPARATOR {
                    if edit_mode {
                        tokens.push(EvaluatedToken {
                            widget_index,
                            instance,
                            category,
                            kind: EvaluatedKind::EditGhost(format_edit_ghost_label(
                                widget_ids::SEPARATOR,
                            )),
                            active: true,
                        });
                    } else if !segment.is_empty() {
                        tokens.push(EvaluatedToken {
                            widget_index,
                            instance,
                            category,
                            kind: EvaluatedKind::ExplicitSeparator(segment),
                            active: true,
                        });
                    }
                    continue;
                }
                if segment.is_empty() {
                    prev_hidden = true;
                    if edit_mode {
                        tokens.push(EvaluatedToken {
                            widget_index,
                            instance,
                            category,
                            kind: EvaluatedKind::EditGhost(format_edit_ghost_label(
                                &instance.widget_type,
                            )),
                            active: true,
                        });
                    }
                    continue;
                }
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

    tokens
}

fn format_edit_ghost_label(widget_type: &str) -> String {
    let short = match widget_type {
        widget_ids::AGENT_STATE => "state",
        widget_ids::TOOL_CONFIRMATION => "confirm",
        widget_ids::MODEL => "model",
        widget_ids::CONTEXT_WINDOW => "ctx",
        widget_ids::CONTEXT_BAR => "ctx_bar",
        widget_ids::TOKENS => "tokens",
        widget_ids::QUOTA => "quota",
        widget_ids::COST => "cost",
        widget_ids::ACTIVITY => "activity",
        widget_ids::MODES => "modes",
        widget_ids::SESSION_INFO => "session",
        widget_ids::CWD => "cwd",
        widget_ids::TERMINAL_WIDTH => "width",
        widget_ids::SESSION_CLOCK => "clock",
        widget_ids::GIT_STATUS => "git",
        widget_ids::GIT_WORKTREE => "worktree",
        widget_ids::GIT_REMOTE => "remote",
        widget_ids::CUSTOM_TEXT => "text",
        widget_ids::SEPARATOR => "sep",
        widget_ids::FLEX_SPACER => "flex",
        widget_ids::LINK => "link",
        widget_ids::MEMORY => "mem",
        widget_ids::SUBAGENTS => "subagents",
        widget_ids::TASKS => "tasks",
        widget_ids::CYCLE_MODE => "cycle",
        widget_ids::SANDBOX => "sandbox",
        widget_ids::VIM_MODE => "vim",
        widget_ids::CONVERSATION_TITLE => "title",
        widget_ids::ACCOUNT => "account",
        widget_ids::CLI_VERSION => "version",
        widget_ids::GIT_BRANCH => "branch",
        widget_ids::GIT_CHANGES => "changes",
        widget_ids::CUSTOM_SYMBOL => "symbol",
        other => {
            let clean: String = sanitize_symbol(other)
                .chars()
                .filter(|&c| !('\u{e000}'..='\u{f8ff}').contains(&c))
                .take(10)
                .collect();
            let trimmed = clean.trim();
            return if trimmed.is_empty() {
                "\u{25cc} widget".to_owned()
            } else {
                format!("\u{25cc} {trimmed}")
            };
        }
    };
    format!("\u{25cc} {short}")
}

fn format_flex_guide(width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if width >= 12 {
        let dashes = width - 8; // 1 ('⇠') + 6 (" flex ") + 1 ('⇢')
        let left = dashes / 2;
        let right = dashes - left;
        format!(
            "\u{21e0}{} flex {}\u{21e2}",
            "\u{2500}".repeat(left),
            "\u{2500}".repeat(right)
        )
    } else if width >= 5 {
        let dashes = width - 3; // 1 ('⇠') + 1 ('↔') + 1 ('⇢')
        let left = dashes / 2;
        let right = dashes - left;
        format!(
            "\u{21e0}{}\u{2194}{}\u{21e2}",
            "\u{2500}".repeat(left),
            "\u{2500}".repeat(right)
        )
    } else {
        let spaces = width - 1;
        let left = spaces / 2;
        let right = spaces - left;
        format!("{}\u{2194}{}", " ".repeat(left), " ".repeat(right))
    }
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
                EvaluatedKind::Content(_) | EvaluatedKind::EditGhost(_) => {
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
    nerd_font: bool,
    edit_mode: bool,
    separator_renderer: &dyn SeparatorRenderer,
) -> NormalizedLine<'a> {
    let active_positions: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter_map(|(pos, tok)| tok.active.then_some(pos))
        .collect();

    let has_content = active_positions.iter().any(|&pos| tokens[pos].is_content());
    let has_edit_flex = edit_mode && active_positions.iter().any(|&pos| tokens[pos].is_flex());
    if !has_content && !has_edit_flex {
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

    // In In-Use mode, prune trailing FlexSpacers (no surviving Content token after them) and
    // collapse consecutive FlexSpacers into a single FlexSpacer. In Edit mode, preserve every
    // FlexSpacer so all configured flex guides remain visible and clickable.
    let kept_positions = if edit_mode {
        kept_positions
    } else {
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
        collapsed_positions
    };

    // Resolve merge boundaries, padding, styles, and InheritedColors left-to-right across
    // surviving Content tokens (and edit-mode ghost chips without affecting inherited colors).
    let content_slots: Vec<usize> = kept_positions
        .iter()
        .enumerate()
        .filter_map(|(slot_idx, &pos)| tokens[pos].is_content().then_some(slot_idx))
        .collect();

    // Pass 1: Group contiguous merged real-content slots into capsules, group adjacent capsules
    // into chained runs when `cap_join == CapJoinMode::Chained`, and detect per-capsule solid
    // caps so merged widgets share surface/alt activation and separators receive line-level
    // capsule-mode isolation.
    #[derive(Clone, Copy)]
    struct SlotCapsuleMeta {
        capsule_active: bool,
        alt_surface: bool,
        chained_with_prev: bool,
        chained_with_next: bool,
    }

    #[derive(Clone, Copy)]
    struct CapsuleRange {
        start_c_idx: usize,
        end_c_idx: usize,
        chained_with_next: bool,
    }

    let mut slot_meta: Vec<SlotCapsuleMeta> = vec![
        SlotCapsuleMeta {
            capsule_active: false,
            alt_surface: false,
            chained_with_prev: false,
            chained_with_next: false,
        };
        content_slots.len()
    ];
    let mut capsules: Vec<CapsuleRange> = Vec::new();
    let mut any_capsule_has_solid_cap = false;
    let is_chained_mode = config.globals.cap_join == CapJoinMode::Chained;

    let mut c_idx = 0usize;
    while c_idx < content_slots.len() {
        let start_slot = content_slots[c_idx];
        if !tokens[kept_positions[start_slot]].is_real_content() {
            c_idx += 1;
            continue;
        }

        let start_c_idx = c_idx;
        let mut end_c_idx = c_idx;
        while end_c_idx + 1 < content_slots.len() {
            let next_slot = content_slots[end_c_idx + 1];
            let prev_slot = content_slots[end_c_idx];
            if next_slot == prev_slot + 1
                && tokens[kept_positions[next_slot]].is_real_content()
                && suppresses_separator(effective_merge_mode(
                    tokens[kept_positions[next_slot]].instance,
                ))
            {
                end_c_idx += 1;
            } else {
                break;
            }
        }

        let first_inst = tokens[kept_positions[content_slots[start_c_idx]]].instance;
        let last_inst = tokens[kept_positions[content_slots[end_c_idx]]].instance;
        let raw_start = resolve_cap_symbol(first_inst, &config.globals, CapSide::Start);
        let raw_end = resolve_cap_symbol(last_inst, &config.globals, CapSide::End);
        let has_solid_cap = raw_start.as_deref().is_some_and(contains_solid_cap_glyph)
            || raw_end.as_deref().is_some_and(contains_solid_cap_glyph);
        if has_solid_cap {
            any_capsule_has_solid_cap = true;
        }
        let capsule_active = is_capsule_mode_active(&config.globals, has_solid_cap);

        let chained_with_prev = is_chained_mode
            && capsules.last().is_some_and(|prev| {
                content_slots[start_c_idx] == content_slots[prev.end_c_idx] + 1
            });
        if chained_with_prev && let Some(prev) = capsules.last_mut() {
            prev.chained_with_next = true;
            slot_meta[prev.end_c_idx].chained_with_next = true;
        }

        capsules.push(CapsuleRange {
            start_c_idx,
            end_c_idx,
            chained_with_next: false,
        });

        for meta in &mut slot_meta[start_c_idx..=end_c_idx] {
            meta.capsule_active = capsule_active;
        }
        slot_meta[start_c_idx].chained_with_prev = chained_with_prev;

        c_idx = end_c_idx + 1;
    }

    if is_chained_mode {
        let mut run_pos = 0usize;
        for cap in &capsules {
            if !slot_meta[cap.start_c_idx].chained_with_prev {
                run_pos = 0;
            }
            let alt_surface = run_pos % 2 == 1;
            for meta in &mut slot_meta[cap.start_c_idx..=cap.end_c_idx] {
                meta.alt_surface = alt_surface;
            }
            run_pos += 1;
        }
    }

    let line_capsule_mode = is_capsule_mode_active(&config.globals, any_capsule_has_solid_cap);

    let mut content_data: Vec<Option<NormalizedContent<'a>>> =
        (0..kept_positions.len()).map(|_| None).collect();
    let mut inherited = InheritedColors::default();

    for (c_idx, &slot_idx) in content_slots.iter().enumerate() {
        let pos = kept_positions[slot_idx];
        let tok = &tokens[pos];
        if let EvaluatedKind::EditGhost(ref label) = tok.kind {
            let width = display_width_plain(label);
            content_data[slot_idx] = Some(NormalizedContent {
                token_pos: pos,
                widget_index: tok.widget_index,
                instance: tok.instance,
                padding: EffectivePadding::new(0, 0),
                base_style: EDIT_GHOST_STYLE,
                spans: vec![StyledContentSpan {
                    text: label.clone(),
                    style: EDIT_GHOST_STYLE,
                    hyperlink: None,
                    width,
                }],
                content_width: width,
                raw_start_cap: None,
                start_cap_fg: None,
                leading_cap: None,
                leading_cap_width: 0,
                raw_end_cap: None,
                end_cap_fg: None,
                trailing_cap: None,
                trailing_cap_width: 0,
                chained_with_prev: false,
                chained_boundary_raw: None,
                chained_right_bg: None,
                chained_boundary: None,
                chained_boundary_width: 0,
                caps_stripped: false,
                merged_with_prev: false,
                truncated: false,
                is_edit_ghost: true,
            });
            continue;
        }
        let EvaluatedKind::Content(ref segment) = tok.kind else {
            continue;
        };

        let merged_with_prev = slot_idx > 0
            && tokens[kept_positions[slot_idx - 1]].is_real_content()
            && suppresses_separator(effective_merge_mode(tok.instance));
        let left_merge = if merged_with_prev {
            effective_merge_mode(tok.instance)
        } else {
            MergeMode::Off
        };

        let next_merges_into_this = content_slots
            .get(c_idx + 1)
            .filter(|&&next_slot| {
                next_slot == slot_idx + 1 && tokens[kept_positions[next_slot]].is_real_content()
            })
            .map(|&next_slot| effective_merge_mode(tokens[kept_positions[next_slot]].instance))
            .unwrap_or(MergeMode::Off);

        let padding = resolve_slot_padding(
            config.globals.default_padding,
            left_merge,
            next_merges_into_this,
        );
        let capsule_meta = slot_meta[c_idx];
        let style_ctx =
            SpanStyleContext::new(&tok.instance.widget_type, tok.category, segment.severity)
                .with_capsule_surface(capsule_meta.capsule_active, capsule_meta.alt_surface);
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

        let merged_with_next = suppresses_separator(next_merges_into_this);
        let (raw_start_cap, start_cap_fg, leading_cap, leading_cap_width) = if !merged_with_prev {
            let raw = resolve_cap_symbol(tok.instance, &config.globals, CapSide::Start);
            let fg = resolve_cap_fg(tok.instance, &config.globals, CapSide::Start);
            if capsule_meta.chained_with_prev {
                (raw, fg, None, 0)
            } else {
                let resolved = raw.as_deref().and_then(|sym| {
                    resolve_cap_for_slot_on_side(
                        sym,
                        CapSide::Start,
                        fg,
                        &config.globals,
                        base_style,
                        false,
                        nerd_font,
                    )
                });
                let width = resolved
                    .as_ref()
                    .map_or(0, |cap| display_width_plain(&cap.text));
                (raw, fg, resolved, width)
            }
        } else {
            (None, None, None, 0)
        };

        let (raw_end_cap, end_cap_fg, trailing_cap, trailing_cap_width) = if !merged_with_next {
            let raw = resolve_cap_symbol(tok.instance, &config.globals, CapSide::End);
            let fg = resolve_cap_fg(tok.instance, &config.globals, CapSide::End);
            if capsule_meta.chained_with_next {
                (raw, fg, None, 0)
            } else {
                let resolved = raw.as_deref().and_then(|sym| {
                    resolve_cap_for_slot_on_side(
                        sym,
                        CapSide::End,
                        fg,
                        &config.globals,
                        base_style,
                        false,
                        nerd_font,
                    )
                });
                let width = resolved
                    .as_ref()
                    .map_or(0, |cap| display_width_plain(&cap.text));
                (raw, fg, resolved, width)
            }
        } else {
            (None, None, None, 0)
        };

        content_data[slot_idx] = Some(NormalizedContent {
            token_pos: pos,
            widget_index: tok.widget_index,
            instance: tok.instance,
            padding,
            base_style,
            spans,
            content_width,
            raw_start_cap,
            start_cap_fg,
            leading_cap,
            leading_cap_width,
            raw_end_cap,
            end_cap_fg,
            trailing_cap,
            trailing_cap_width,
            chained_with_prev: capsule_meta.chained_with_prev,
            chained_boundary_raw: None,
            chained_right_bg: None,
            chained_boundary: None,
            chained_boundary_width: 0,
            caps_stripped: false,
            merged_with_prev,
            truncated: false,
            is_edit_ghost: false,
        });
    }

    // Pass 3: Resolve owned chained boundary transitions on the trailing widget of each non-final
    // capsule in a chained run now that every capsule's resolved base_style.bg is known.
    if is_chained_mode {
        for pair in capsules.windows(2) {
            let left_cap = pair[0];
            let right_cap = pair[1];
            if !left_cap.chained_with_next {
                continue;
            }
            let left_slot = content_slots[left_cap.end_c_idx];
            let right_slot = content_slots[right_cap.start_c_idx];
            let Some((right_bg, right_raw_start)) = content_data[right_slot]
                .as_ref()
                .map(|c| (c.base_style.bg, c.raw_start_cap.clone()))
            else {
                continue;
            };
            let Some(left_content) = content_data[left_slot].as_mut() else {
                continue;
            };
            let raw_boundary = left_content
                .raw_end_cap
                .clone()
                .or(right_raw_start)
                .unwrap_or_else(|| "\u{e0b0}".to_owned());
            let resolved = resolve_chained_boundary(
                &raw_boundary,
                left_content.base_style,
                right_bg,
                &config.globals,
                false,
                nerd_font,
            );
            left_content.chained_boundary_width = resolved
                .as_ref()
                .map_or(0, |cap| display_width_plain(&cap.text));
            left_content.chained_boundary = resolved;
            left_content.chained_boundary_raw = Some(raw_boundary);
            left_content.chained_right_bg = right_bg;
        }
    }

    // Build ordered NormalizedItems and resolve inter-widget separators via SeparatorRenderer.
    let mut items: Vec<NormalizedItem<'a>> = Vec::with_capacity(kept_positions.len() * 2);
    let mut flex_count = 0usize;
    let mut content_and_sep_width = 0usize;
    let mut prev_content_meta: Option<(usize, &'a WidgetInstance, ResolvedStyle, bool, bool)> =
        None;
    let mut pending_explicit_sep: Option<usize> = None;

    for (slot_idx, &pos) in kept_positions.iter().enumerate() {
        let tok = &tokens[pos];
        if tok.is_flex() {
            items.push(NormalizedItem::FlexSpacer {
                widget_index: tok.widget_index,
                instance: tok.instance,
            });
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

        if let Some((
            left_widget_index,
            left_instance,
            left_style,
            left_is_ghost,
            left_trailing_space,
        )) = prev_content_meta
        {
            if left_is_ghost || content.is_edit_ghost {
                if !left_trailing_space && !content.has_leading_space() {
                    content_and_sep_width += 1;
                    items.push(NormalizedItem::Separator(ResolvedSeparator::new(
                        " ",
                        ResolvedStyle::NONE,
                    )));
                }
            } else if !content.merged_with_prev && !content.chained_with_prev {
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
                    nerd_font,
                    capsule_mode: line_capsule_mode,
                };

                if let Some(resolved_sep) = separator_renderer.render_separator(&slot_ctx)
                    && !resolved_sep.text.is_empty()
                {
                    content_and_sep_width += display_width_plain(&resolved_sep.text);
                    items.push(NormalizedItem::Separator(resolved_sep));
                }
            }
        }

        pending_explicit_sep = None;
        prev_content_meta = Some((
            content.widget_index,
            content.instance,
            content.base_style,
            content.is_edit_ghost,
            content.has_trailing_space(),
        ));
        content_and_sep_width += content.total_width();
        items.push(NormalizedItem::Content(Box::new(content)));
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
                NormalizedItem::Content(c) if c.total_width() > 0 => Some((idx, c.total_width())),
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

        let current_total = content.total_width();
        let target_total = current_total.saturating_sub(excess);
        let chrome_total = content.padding.total()
            + content.leading_cap_width
            + content.trailing_cap_width
            + content.chained_boundary_width;

        let content_budget = if target_total <= chrome_total {
            content.padding = EffectivePadding::new(0, 0);
            content.leading_cap = None;
            content.leading_cap_width = 0;
            content.trailing_cap = None;
            content.trailing_cap_width = 0;
            content.chained_boundary = None;
            content.chained_boundary_width = 0;
            content.caps_stripped = true;
            target_total
        } else {
            target_total - chrome_total
        };

        let new_content_width =
            truncate_content_spans(&mut content.spans, content.base_style, content_budget);
        content.content_width = new_content_width;
        content.truncated = true;

        let new_total = content.total_width();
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

#[allow(clippy::too_many_arguments)]
fn apply_center_mode_caps(
    items: &mut [NormalizedItem<'_>],
    flex_mode: FlexMode,
    base_flex: usize,
    flex_remainder: usize,
    midpoint_width: Option<usize>,
    globals: &GlobalConfig,
    nerd_font: bool,
    edit_mode: bool,
) {
    if globals.center_mode == CenterMode::Off {
        return;
    }

    let last_flex_item_idx = items
        .iter()
        .rposition(|item| matches!(item, NormalizedItem::FlexSpacer { .. }));

    let mut capsules: Vec<(usize, usize, usize, usize)> = Vec::new();
    let mut cursor_col = 0usize;
    let mut flex_seen = 0usize;
    let mut seen_content = false;
    let mut active_capsule: Option<(usize, usize, usize)> = None;

    for (idx, item) in items.iter().enumerate() {
        match item {
            NormalizedItem::FlexSpacer { .. } => {
                if let Some((first_idx, last_idx, start_col)) = active_capsule.take() {
                    capsules.push((first_idx, last_idx, start_col, cursor_col));
                }
                let width = match flex_mode {
                    FlexMode::Unbounded => {
                        if edit_mode {
                            UNBOUNDED_EDIT_FLEX_WIDTH
                        } else {
                            usize::from(seen_content)
                        }
                    }
                    FlexMode::Bounded(_) => {
                        let w = base_flex + usize::from(flex_seen < flex_remainder);
                        flex_seen += 1;
                        w
                    }
                    FlexMode::Collapsed => 0,
                };
                cursor_col += width;
            }
            NormalizedItem::Separator(sep) => {
                if let Some((first_idx, last_idx, start_col)) = active_capsule.take() {
                    capsules.push((first_idx, last_idx, start_col, cursor_col));
                }
                cursor_col += display_width_plain(&sep.text);
            }
            NormalizedItem::Content(content) => {
                let width = content.total_width();
                if content.is_edit_ghost {
                    if let Some((first_idx, last_idx, start_col)) = active_capsule.take() {
                        capsules.push((first_idx, last_idx, start_col, cursor_col));
                    }
                    cursor_col += width;
                    continue;
                }
                seen_content = true;
                let continues_unit = content.merged_with_prev
                    || (globals.cap_join == CapJoinMode::Chained && content.chained_with_prev);
                if continues_unit {
                    if let Some((_, last_idx, _)) = active_capsule.as_mut() {
                        *last_idx = idx;
                    } else {
                        active_capsule = Some((idx, idx, cursor_col));
                    }
                } else {
                    if let Some((first_idx, last_idx, start_col)) = active_capsule.take() {
                        capsules.push((first_idx, last_idx, start_col, cursor_col));
                    }
                    active_capsule = Some((idx, idx, cursor_col));
                }
                cursor_col += width;
            }
        }
    }
    if let Some((first_idx, last_idx, start_col)) = active_capsule.take() {
        capsules.push((first_idx, last_idx, start_col, cursor_col));
    }

    let mirror_glyphs = globals.center_mode == CenterMode::Mirror;

    for (first_idx, last_idx, start_col, end_col) in capsules {
        let capsule_width = end_col.saturating_sub(start_col);
        let is_right = match midpoint_width {
            Some(max_width) => start_col + capsule_width / 2 >= max_width / 2,
            None => last_flex_item_idx.is_some_and(|fi| first_idx > fi),
        };
        if !is_right {
            continue;
        }

        let (first_start_cap, first_start_fg, first_base_style, first_stripped) =
            match &items[first_idx] {
                NormalizedItem::Content(c) => (
                    c.raw_start_cap.clone(),
                    c.start_cap_fg,
                    c.base_style,
                    c.caps_stripped,
                ),
                _ => continue,
            };
        let (last_end_cap, last_end_fg, last_base_style, last_stripped) = match &items[last_idx] {
            NormalizedItem::Content(c) => (
                c.raw_end_cap.clone(),
                c.end_cap_fg,
                c.base_style,
                c.caps_stripped,
            ),
            _ => continue,
        };

        if first_stripped || last_stripped {
            continue;
        }

        let swapped_leading = last_end_cap.as_deref().and_then(|sym| {
            resolve_cap_for_slot_on_side(
                sym,
                CapSide::Start,
                last_end_fg,
                globals,
                first_base_style,
                mirror_glyphs,
                nerd_font,
            )
        });
        let swapped_trailing = first_start_cap.as_deref().and_then(|sym| {
            resolve_cap_for_slot_on_side(
                sym,
                CapSide::End,
                first_start_fg,
                globals,
                last_base_style,
                mirror_glyphs,
                nerd_font,
            )
        });

        if let NormalizedItem::Content(first) = &mut items[first_idx] {
            first.leading_cap_width = swapped_leading
                .as_ref()
                .map_or(0, |c| display_width_plain(&c.text));
            first.leading_cap = swapped_leading;
        }
        if let NormalizedItem::Content(last) = &mut items[last_idx] {
            last.trailing_cap_width = swapped_trailing
                .as_ref()
                .map_or(0, |c| display_width_plain(&c.text));
            last.trailing_cap = swapped_trailing;
        }

        if globals.cap_join == CapJoinMode::Chained {
            for item in &mut items[first_idx..=last_idx] {
                if let NormalizedItem::Content(content) = item
                    && !content.caps_stripped
                    && let Some(ref raw_boundary) = content.chained_boundary_raw
                {
                    let resolved = resolve_chained_boundary(
                        raw_boundary,
                        content.base_style,
                        content.chained_right_bg,
                        globals,
                        mirror_glyphs,
                        nerd_font,
                    );
                    content.chained_boundary_width = resolved
                        .as_ref()
                        .map_or(0, |cap| display_width_plain(&cap.text));
                    content.chained_boundary = resolved;
                }
            }
        }
    }
}

fn materialize_line(
    line_index: usize,
    mut norm: NormalizedLine<'_>,
    flex_mode: FlexMode,
    midpoint_width: Option<usize>,
    globals: &GlobalConfig,
    nerd_font: bool,
    edit_mode: bool,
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

    apply_center_mode_caps(
        &mut norm.items,
        flex_mode,
        base_flex,
        flex_remainder,
        midpoint_width,
        globals,
        nerd_font,
        edit_mode,
    );

    let mut styled_runs = Vec::with_capacity(norm.items.len() * 5);
    let mut widget_spans = Vec::with_capacity(norm.content_count + norm.flex_count);
    let mut flex_seen = 0usize;
    let mut seen_content = false;

    for item in norm.items {
        match item {
            NormalizedItem::FlexSpacer {
                widget_index,
                instance,
            } => {
                let width = match flex_mode {
                    // Trailing FlexSpacers were already pruned in normalize_tokens for In-Use
                    // mode; in Edit mode an unbounded flex spacer renders a 12-col guide.
                    FlexMode::Unbounded => {
                        if edit_mode {
                            UNBOUNDED_EDIT_FLEX_WIDTH
                        } else {
                            usize::from(seen_content)
                        }
                    }
                    FlexMode::Bounded(_) => {
                        let w = base_flex + usize::from(flex_seen < flex_remainder);
                        flex_seen += 1;
                        w
                    }
                    FlexMode::Collapsed => 0,
                };
                if width > 0 {
                    if edit_mode {
                        styled_runs.push(StyledRun::from_style(
                            format_flex_guide(width),
                            EDIT_GHOST_STYLE,
                            None,
                            Some(widget_index),
                        ));
                        widget_spans.push(WidgetHitSpan {
                            line_index,
                            widget_index,
                            widget_id: instance.id.clone(),
                            widget_type: instance.widget_type.clone(),
                            start_col: 0,
                            end_col: 0,
                            truncated: false,
                            merged_with_prev: false,
                        });
                    } else {
                        styled_runs.push(StyledRun::from_style(
                            " ".repeat(width),
                            ResolvedStyle::NONE,
                            None,
                            None,
                        ));
                    }
                }
            }
            NormalizedItem::Separator(sep) => {
                if !sep.text.is_empty() {
                    styled_runs.push(StyledRun::from_style(sep.text, sep.style, None, None));
                }
            }
            NormalizedItem::Content(content) => {
                let content = *content;
                seen_content = true;
                if let Some(cap) = content.leading_cap
                    && !cap.text.is_empty()
                {
                    styled_runs.push(StyledRun::from_style(
                        cap.text,
                        cap.style,
                        None,
                        Some(content.widget_index),
                    ));
                }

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

                if let Some(cap) = content.trailing_cap
                    && !cap.text.is_empty()
                {
                    styled_runs.push(StyledRun::from_style(
                        cap.text,
                        cap.style,
                        None,
                        Some(content.widget_index),
                    ));
                }

                if let Some(boundary) = content.chained_boundary
                    && !boundary.text.is_empty()
                {
                    styled_runs.push(StyledRun::from_style(
                        boundary.text,
                        boundary.style,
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

    #[test]
    fn caps_inheritance_suppression_override_pill_blend_and_hit_test() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let bar_bg = ColorSpec::Rgb {
            r: 0x1e,
            g: 0x1e,
            b: 0x2e,
        };
        let pill_a_bg = ColorSpec::Rgb {
            r: 0x31,
            g: 0x32,
            b: 0x44,
        };
        let override_fg = ColorSpec::Basic(BasicColor::Yellow);

        let mut a = text_widget("A");
        a.bg = Some(pill_a_bg);

        let b = text_widget("B").with_start_cap("").with_end_cap("");

        let mut c = text_widget("C")
            .with_start_cap("[")
            .with_end_cap("]")
            .with_start_cap_fg(override_fg);
        c.bg = Some(pill_a_bg);

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![a, b, c],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.default_padding = PaddingSpec::uniform(0);
        config.globals.default_separator = Some(" ".to_owned());
        config.globals.start_cap = Some("\u{e0b6}".to_owned());
        config.globals.end_cap = Some("\u{e0b4}".to_owned());
        config.globals.use_theme_bg = true;
        config.globals.palette = Some(crate::config::ThemePalette {
            bg: Some(bar_bg),
            ..crate::config::ThemePalette::default()
        });

        let rendered = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default().with_nerd_font(true),
        );
        let line = &rendered.lines[0];
        // A: \u{e0b6}A\u{e0b4} (0..3), sep " " (3..4), B: B (4..5), sep " " (5..6), C: [C] (6..9)
        assert_eq!(line.plain, "\u{e0b6}A\u{e0b4} B [C]");
        assert_eq!(line.display_width, 9);

        // Auto pill-blend on A's leading cap: fg = pill_a_bg, bg = bar_bg
        let a_lead = &line.styled_runs[0];
        assert_eq!(a_lead.text, "\u{e0b6}");
        assert_eq!(a_lead.fg, Some(pill_a_bg));
        assert_eq!(a_lead.bg, Some(bar_bg));
        assert_eq!(a_lead.widget_index, Some(0));

        // Explicit start_cap_fg override on C
        let c_lead = line
            .styled_runs
            .iter()
            .find(|r| r.text == "[")
            .expect("C leading cap");
        assert_eq!(c_lead.fg, Some(override_fg));
        assert_eq!(c_lead.bg, Some(bar_bg));
        assert_eq!(c_lead.widget_index, Some(2));

        // hit_test covers leading and trailing cap columns
        assert_eq!(line.hit_test(0).unwrap().widget_index, 0);
        assert_eq!(line.hit_test(1).unwrap().widget_index, 0);
        assert_eq!(line.hit_test(2).unwrap().widget_index, 0);
        assert!(line.hit_test(3).is_none());
        assert_eq!(line.hit_test(4).unwrap().widget_index, 1);
        assert!(line.hit_test(5).is_none());
        assert_eq!(line.hit_test(6).unwrap().widget_index, 2);
        assert_eq!(line.hit_test(7).unwrap().widget_index, 2);
        assert_eq!(line.hit_test(8).unwrap().widget_index, 2);
    }

    #[test]
    fn merged_widgets_form_single_outer_capsule_for_merge_and_merge_no_padding() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let a = text_widget("A");
        let mut b = text_widget("B").with_start_cap("!").with_end_cap("!");
        b.merge = Some(MergeMode::Merge);
        let mut c = text_widget("C");
        c.merge = Some(MergeMode::MergeNoPadding);

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![a, b, c],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.default_padding = PaddingSpec::uniform(1);
        config.globals.start_cap = Some("(".to_owned());
        config.globals.end_cap = Some(")".to_owned());

        let rendered = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
        let line = &rendered.lines[0];
        // A: "( A ", B: " B", C: "C )" -> "( A  BC )"
        assert_eq!(line.plain, "( A  BC )");
        assert_eq!(line.hit_test(0).unwrap().widget_index, 0);
        assert_eq!(line.hit_test(8).unwrap().widget_index, 2);
        assert_eq!(line.widget_spans[0].start_col, 0);
        assert_eq!(line.widget_spans[0].end_col, 4);
        assert_eq!(line.widget_spans[1].start_col, 4);
        assert_eq!(line.widget_spans[1].end_col, 6);
        assert_eq!(line.widget_spans[2].start_col, 6);
        assert_eq!(line.widget_spans[2].end_col, 9);
    }

    #[test]
    fn trailing_widget_separator_override_and_suppression() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let a = text_widget("A").with_separator("");
        let b = text_widget("B").with_separator(" :: ");
        let c = text_widget("C");
        let d = text_widget("D");

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![a, b, c, d],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.default_padding = PaddingSpec::uniform(0);
        config.globals.default_separator = Some(" | ".to_owned());

        let rendered = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
        assert_eq!(rendered.lines[0].plain, "AB :: C | D");

        // Explicit separator widget supersedes A's Some("") suppression
        config.lines[0].widgets.insert(1, sep_widget(" // "));
        let with_explicit = render_status_line(&config, &ctx, &registry, &RenderOptions::default());
        assert_eq!(with_explicit.lines[0].plain, "A // B :: C | D");
    }

    #[test]
    fn center_mode_literal_vs_mirror_across_even_odd_and_unbounded_widths() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let make_cfg = |mode: CenterMode, with_flex: bool| {
            let mut widgets = vec![text_widget("LEFT")];
            if with_flex {
                widgets.push(WidgetInstance::new(widget_ids::FLEX_SPACER));
            }
            widgets.push(text_widget("RGT"));
            let mut cfg = Config {
                lines: vec![LineConfig {
                    widgets,
                    ..LineConfig::default()
                }],
                ..Config::default()
            };
            cfg.globals.default_padding = PaddingSpec::uniform(0);
            cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
            cfg.globals.end_cap = Some("\u{e0b0}".to_owned());
            cfg.globals.center_mode = mode;
            cfg
        };

        // Bounded even (20) and odd (21) widths
        for width in [20usize, 21usize] {
            let opts = RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(width);

            let off = render_status_line(&make_cfg(CenterMode::Off, true), &ctx, &registry, &opts);
            let lit =
                render_status_line(&make_cfg(CenterMode::Literal, true), &ctx, &registry, &opts);
            let mir =
                render_status_line(&make_cfg(CenterMode::Mirror, true), &ctx, &registry, &opts);

            let flex_spaces = " ".repeat(width - (6 + 5));
            assert_eq!(
                off.lines[0].plain,
                format!("\u{e0b6}LEFT\u{e0b0}{flex_spaces}\u{e0b6}RGT\u{e0b0}")
            );
            assert_eq!(
                lit.lines[0].plain,
                format!("\u{e0b6}LEFT\u{e0b0}{flex_spaces}\u{e0b0}RGT\u{e0b6}")
            );
            assert_eq!(
                mir.lines[0].plain,
                format!("\u{e0b6}LEFT\u{e0b0}{flex_spaces}\u{e0b2}RGT\u{e0b4}")
            );
            assert_eq!(off.lines[0].display_width, width);
            assert_eq!(lit.lines[0].display_width, width);
            assert_eq!(mir.lines[0].display_width, width);
        }

        // Unbounded with flex_spacer: left stays S..E, right swaps
        let nf_unbounded = RenderOptions::default().with_nerd_font(true);
        let unbounded_lit = render_status_line(
            &make_cfg(CenterMode::Literal, true),
            &ctx,
            &registry,
            &nf_unbounded,
        );
        assert_eq!(
            unbounded_lit.lines[0].plain,
            "\u{e0b6}LEFT\u{e0b0} \u{e0b0}RGT\u{e0b6}"
        );

        let unbounded_mir = render_status_line(
            &make_cfg(CenterMode::Mirror, true),
            &ctx,
            &registry,
            &nf_unbounded,
        );
        assert_eq!(
            unbounded_mir.lines[0].plain,
            "\u{e0b6}LEFT\u{e0b0} \u{e0b2}RGT\u{e0b4}"
        );

        // Unbounded without flex_spacer: all stay Left (S..E)
        let unbounded_no_flex = render_status_line(
            &make_cfg(CenterMode::Mirror, false),
            &ctx,
            &registry,
            &nf_unbounded,
        );
        assert_eq!(
            unbounded_no_flex.lines[0].plain,
            "\u{e0b6}LEFT\u{e0b0} | \u{e0b6}RGT\u{e0b0}"
        );
    }

    #[test]
    fn caps_width_budgeting_stage2_drop_stage3_truncation_and_nerd_font_off_parity() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let mut core = text_widget("CORE_TITLE");
        core.priority = Some(1);
        core.bg = Some(ColorSpec::Basic(BasicColor::Blue));

        let mut low = text_widget("LOW");
        low.priority = Some(200);
        low.bg = Some(ColorSpec::Basic(BasicColor::Green));

        let mut config = Config {
            lines: vec![LineConfig {
                widgets: vec![core, WidgetInstance::new(widget_ids::FLEX_SPACER), low],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        config.globals.default_padding = PaddingSpec::uniform(1);
        config.globals.start_cap = Some("\u{e0b6}".to_owned());
        config.globals.end_cap = Some("\u{e0b4}".to_owned());

        // Core width = 1 + 1 + 10 + 1 + 1 = 14; Low width = 1 + 1 + 3 + 1 + 1 = 7; total = 21
        // At 24 cols: flex gets 3 spaces (cap widths deducted from flex)
        let nf_on_24 = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(24),
        );
        assert_eq!(nf_on_24.lines[0].display_width, 24);
        assert_eq!(
            nf_on_24.lines[0].plain,
            "\u{e0b6} CORE_TITLE \u{e0b4}   \u{e0b6} LOW \u{e0b4}"
        );

        // Nerd Font Off parity: solid PUA caps with distinct bg become 1-cell space with widget.bg
        // preserving exact 24-col width and zero BMP PUA codepoints
        let nf_off_24 = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(false)
                .with_terminal_width(24),
        );
        assert_eq!(nf_off_24.lines[0].display_width, 24);
        assert!(
            !nf_off_24.lines[0]
                .plain
                .chars()
                .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}'))
        );
        assert!(
            !nf_off_24.lines[0]
                .ansi
                .chars()
                .any(|c| matches!(c, '\u{e000}'..='\u{f8ff}'))
        );

        // Stage 2 drops LOW at 18 cols (21 > 18), leaving CORE_TITLE with its caps (14 <= 18)
        let stage2 = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(18),
        );
        assert_eq!(stage2.lines[0].plain, "\u{e0b6} CORE_TITLE \u{e0b4}");
        assert_eq!(stage2.lines[0].display_width, 14);

        // Stage 3 keeps caps when target_total > chrome_total (4): at 10 cols -> 6 content cols ("COR...")
        let stage3_keep_caps = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(10),
        );
        assert_eq!(stage3_keep_caps.lines[0].plain, "\u{e0b6} COR... \u{e0b4}");
        assert_eq!(stage3_keep_caps.lines[0].display_width, 10);
        assert!(stage3_keep_caps.lines[0].widget_spans[0].truncated);

        // Stage 3 strips caps & padding when max_width <= chrome_total (4)
        for ultra_w in [4usize, 3, 2, 1, 0] {
            let ultra = render_status_line(
                &config,
                &ctx,
                &registry,
                &RenderOptions::default()
                    .with_nerd_font(true)
                    .with_terminal_width(ultra_w),
            );
            assert!(
                ultra.lines[0].display_width <= ultra_w,
                "width {ultra_w} overflowed: {:?}",
                ultra.lines[0].plain
            );
            assert!(ultra.lines[0].widget_spans[0].truncated);
        }
    }

    fn has_bmp_pua(s: &str) -> bool {
        s.chars().any(|c| matches!(c, '\u{e000}'..='\u{f8ff}'))
    }

    #[test]
    fn edit_mode_flex_guide_tiers_match_exact_width_and_contain_zero_pua() {
        for w in 0..=80 {
            let guide = format_flex_guide(w);
            assert_eq!(
                display_width_plain(&guide),
                w,
                "flex guide width mismatch for {w}: {guide:?}"
            );
            assert!(
                !has_bmp_pua(&guide),
                "unexpected PUA in flex guide: {guide:?}"
            );
        }
        assert_eq!(format_flex_guide(0), "");
        assert_eq!(format_flex_guide(1), "↔");
        assert_eq!(format_flex_guide(4), " ↔  ");
        assert_eq!(format_flex_guide(5), "⇠─↔─⇢");
        assert_eq!(format_flex_guide(11), "⇠────↔────⇢");
        assert_eq!(format_flex_guide(12), "⇠── flex ──⇢");
        assert_eq!(format_flex_guide(16), "⇠──── flex ────⇢");
    }

    #[test]
    fn edit_mode_renders_clickable_flex_guides_ghost_chips_and_separator_chips() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        let mut hidden_git = WidgetInstance::new(widget_ids::GIT_STATUS);
        hidden_git.hide_when = vec![HideCondition::NoVcs];

        let mut hidden_sep = sep_widget(" \u{e0b1} ");
        hidden_sep.hide_when = vec![HideCondition::NoVcs];

        let mut empty_text = WidgetInstance::new(widget_ids::CUSTOM_TEXT);
        empty_text.options.insert("text".to_owned(), json!(""));

        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    sep_widget(" \u{e0b1} "), // 0: orphaned leading explicit separator
                    text_widget("LEFT"),      // 1: visible widget
                    hidden_git,               // 2: hidden widget
                    hidden_sep,               // 3: hidden explicit separator
                    WidgetInstance::new(widget_ids::FLEX_SPACER), // 4: expanding flex spacer
                    empty_text,               // 5: empty visible custom_text
                    text_widget("RIGHT"),     // 6: visible widget
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };

        // In-Use mode (edit_mode: false): omits orphaned sep, hidden widgets, empty widget, and flex hit spans.
        let in_use = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(80)
                .with_edit_mode(false),
        );
        let in_use_line = &in_use.lines[0];
        assert!(!in_use_line.plain.contains('\u{25cc}'));
        assert!(!in_use_line.plain.contains("flex"));
        assert!(!in_use_line.plain.contains('\u{2194}'));
        assert_eq!(
            in_use_line
                .widget_spans
                .iter()
                .map(|s| s.widget_index)
                .collect::<Vec<_>>(),
            vec![1, 6]
        );

        // Edit mode (edit_mode: true) at wide width 80: emits all 7 items with genuine WidgetHitSpans.
        let edit_wide = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(80)
                .with_edit_mode(true),
        );
        let line = &edit_wide.lines[0];
        assert_eq!(line.display_width, 80);
        assert!(
            line.plain.contains("\u{25cc} sep"),
            "plain: {:?}",
            line.plain
        );
        assert!(
            line.plain.contains("\u{25cc} git"),
            "plain: {:?}",
            line.plain
        );
        assert!(
            line.plain.contains("\u{25cc} text"),
            "plain: {:?}",
            line.plain
        );
        assert!(line.plain.contains("flex"), "plain: {:?}", line.plain);
        assert!(line.plain.contains('\u{21e0}') && line.plain.contains('\u{21e2}'));
        assert!(!has_bmp_pua(&line.plain));
        assert_eq!(
            line.widget_spans
                .iter()
                .map(|s| s.widget_index)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5, 6]
        );
        for span in &line.widget_spans {
            assert!(span.width() > 0, "zero-width span: {span:?}");
            assert_eq!(
                line.hit_test(span.start_col).map(|h| h.widget_index),
                Some(span.widget_index)
            );
        }

        // Verify dimmed BrightBlack styling on ghost chips and flex guide runs.
        for idx in [0usize, 2, 3, 4, 5] {
            let run = line
                .styled_runs
                .iter()
                .find(|r| r.widget_index == Some(idx))
                .expect("ghost or flex run");
            assert_eq!(run.fg, Some(ColorSpec::Basic(BasicColor::BrightBlack)));
            assert_eq!(run.bg, None);
            assert!(run.dim);
        }

        // Check medium (5..12) and compact (1..5) flex tiers in bounded Edit mode.
        let simple_flex_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    text_widget("AAAA"), // width 6 (" AAAA ")
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    text_widget("BBBB"), // width 6 (" BBBB ")
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let med_flex = render_status_line(
            &simple_flex_cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(18) // spare = 6 -> "⇠─↔──⇢"
                .with_edit_mode(true),
        );
        assert_eq!(med_flex.lines[0].display_width, 18);
        assert!(med_flex.lines[0].plain.contains("\u{21e0}\u{2500}\u{2194}"));
        assert_eq!(
            med_flex.lines[0].hit_test(6).map(|s| s.widget_index),
            Some(1)
        );

        let tight_flex = render_status_line(
            &simple_flex_cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(13) // spare = 1 -> "↔"
                .with_edit_mode(true),
        );
        assert_eq!(tight_flex.lines[0].display_width, 13);
        assert!(tight_flex.lines[0].plain.contains('\u{2194}'));
        assert_eq!(
            tight_flex.lines[0].hit_test(6).map(|s| s.widget_index),
            Some(1)
        );
    }

    #[test]
    fn edit_mode_preserves_merge_target_hidden_cascade_center_mode_and_ghost_only_lines() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        // 1) merge_target_hidden still cascades in Edit mode: both target and dependent render as ghosts.
        let mut dep = text_widget("DEP_VISIBLE_ONLY_IF_TARGET_SHOWN");
        dep.merge = Some(MergeMode::Merge);
        dep.hide_when = vec![HideCondition::MergeTargetHidden];

        let cascade_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    dep,
                    text_widget("LIVE"),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let cascaded = render_status_line(
            &cascade_cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(80)
                .with_edit_mode(true),
        );
        assert!(
            !cascaded.lines[0]
                .plain
                .contains("DEP_VISIBLE_ONLY_IF_TARGET_SHOWN"),
            "dependent widget must remain hidden via merge_target_hidden cascade: {:?}",
            cascaded.lines[0].plain
        );
        assert!(cascaded.lines[0].plain.contains("\u{25cc} git"));
        assert!(cascaded.lines[0].plain.contains("\u{25cc} text"));
        assert!(cascaded.lines[0].plain.contains("LIVE"));

        // 2) center_mode Mirror skips is_edit_ghost items and still mirrors real right-side caps cleanly.
        let mut left = text_widget("L");
        left.bg = Some(ColorSpec::Basic(BasicColor::Blue));
        let mut right = text_widget("R");
        right.bg = Some(ColorSpec::Basic(BasicColor::Green));
        let mut center_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    left,
                    WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    right,
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        center_cfg.globals.default_padding = PaddingSpec::uniform(0);
        center_cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        center_cfg.globals.end_cap = Some("\u{e0b0}".to_owned());
        center_cfg.globals.center_mode = CenterMode::Mirror;

        let center_edit = render_status_line(
            &center_cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(40)
                .with_edit_mode(true),
        );
        let plain = &center_edit.lines[0].plain;
        assert_eq!(center_edit.lines[0].display_width, 40);
        assert!(plain.starts_with("\u{e0b6}L\u{e0b0}"), "plain: {plain:?}");
        assert!(plain.contains("\u{25cc} git"), "plain: {plain:?}");
        assert!(plain.ends_with("\u{e0b2}R\u{e0b4}"), "plain: {plain:?}");
        // Ghost chip itself has no caps (zero PUA in its run).
        let ghost_run = center_edit.lines[0]
            .styled_runs
            .iter()
            .find(|r| r.widget_index == Some(1))
            .expect("ghost run");
        assert!(!has_bmp_pua(&ghost_run.text));

        // 3) Lines with ONLY hidden widgets or ONLY flex spacers still render in Edit mode, empty in In-Use.
        let ghost_and_flex_only = Config {
            lines: vec![
                LineConfig {
                    widgets: vec![
                        WidgetInstance::new(widget_ids::GIT_STATUS)
                            .with_hide_when(vec![HideCondition::NoVcs]),
                    ],
                    ..LineConfig::default()
                },
                LineConfig {
                    widgets: vec![
                        WidgetInstance::new(widget_ids::FLEX_SPACER),
                        WidgetInstance::new(widget_ids::FLEX_SPACER),
                    ],
                    ..LineConfig::default()
                },
            ],
            ..Config::default()
        };
        let in_use_empty = render_status_line(
            &ghost_and_flex_only,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(30)
                .with_edit_mode(false),
        );
        assert_eq!(in_use_empty.lines[0].plain, "");
        assert_eq!(in_use_empty.lines[1].plain, "");

        let edit_only = render_status_line(
            &ghost_and_flex_only,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(30)
                .with_edit_mode(true),
        );
        assert_eq!(edit_only.lines[0].plain, "\u{25cc} git");
        assert_eq!(edit_only.lines[0].widget_spans.len(), 1);
        assert_eq!(edit_only.lines[1].display_width, 30);
        // Both consecutive FlexSpacers are preserved in Edit mode with distinct hit spans!
        assert_eq!(edit_only.lines[1].widget_spans.len(), 2);
        assert_eq!(edit_only.lines[1].widget_spans[0].widget_index, 0);
        assert_eq!(edit_only.lines[1].widget_spans[1].widget_index, 1);
    }

    #[test]
    fn edit_mode_overflow_drops_ghosts_before_visible_widgets_and_enforces_max_width() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();

        // Give ghost higher priority (smaller numeric value = 1) than visible widgets (200)
        // to prove Stage 2 STILL drops edit-only ghosts BEFORE real visible widgets!
        let mut high_prio_ghost = WidgetInstance::new(widget_ids::GIT_WORKTREE);
        high_prio_ghost.priority = Some(1);
        high_prio_ghost.hide_when = vec![HideCondition::NoVcs];

        let mut visible_a = text_widget("ALPHA_WIDGET"); // width 14
        visible_a.priority = Some(200);
        let mut visible_b = text_widget("BETA_WIDGET"); // width 13
        visible_b.priority = Some(200);

        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    visible_a,
                    high_prio_ghost,
                    sep_widget("|"),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    visible_b,
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };

        // At 30 cols: ALPHA (14) + BETA (13) = 27 <= 30, while adding ghosts (10 + 5) = 42 > 30.
        // Stage 2 drops BOTH ghosts first so BOTH visible widgets survive with a 3-col flex guide!
        let at_30 = render_status_line(
            &config,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_terminal_width(30)
                .with_edit_mode(true),
        );
        assert!(at_30.lines[0].display_width <= 30);
        assert!(at_30.lines[0].plain.contains("ALPHA_WIDGET"));
        assert!(at_30.lines[0].plain.contains("BETA_WIDGET"));
        assert!(!at_30.lines[0].plain.contains("\u{25cc} worktree"));
        assert!(!at_30.lines[0].plain.contains("\u{25cc} sep"));

        // Sweep narrow widths including 40, 20, 10, 4, 1, 0: display_width <= max_width strictly!
        for w in [40usize, 30, 20, 12, 10, 4, 1, 0] {
            let rendered = render_status_line(
                &config,
                &ctx,
                &registry,
                &RenderOptions::default()
                    .with_terminal_width(w)
                    .with_edit_mode(true),
            );
            assert!(
                rendered.lines[0].display_width <= w,
                "edit_mode overflowed max_width {w}: width={} plain={:?}",
                rendered.lines[0].display_width,
                rendered.lines[0].plain
            );
            assert!(!has_bmp_pua(&rendered.lines[0].plain));
        }
    }

    fn test_surface_palette() -> crate::config::ThemePalette {
        crate::config::ThemePalette {
            fg: Some(ColorSpec::Basic(BasicColor::White)),
            bg: Some(ColorSpec::Rgb {
                r: 0x1e,
                g: 0x1e,
                b: 0x2e,
            }),
            surface: Some(ColorSpec::Rgb {
                r: 0x31,
                g: 0x32,
                b: 0x44,
            }),
            surface_alt: Some(ColorSpec::Rgb {
                r: 0x45,
                g: 0x47,
                b: 0x5a,
            }),
            muted: Some(ColorSpec::Basic(BasicColor::BrightBlack)),
            separator: Some(ColorSpec::Basic(BasicColor::Cyan)),
            ..crate::config::ThemePalette::default()
        }
    }

    #[test]
    fn capsule_fill_modes_solid_pills_outline_caps_and_separator_isolation() {
        use crate::config::CapsuleFillMode;
        use crate::render::style::DEFAULT_CAPSULE_SURFACE_BG;

        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();
        let palette = test_surface_palette();
        let bar_bg = palette.bg.unwrap();
        let surface = palette.surface.unwrap();

        // 1) Solid pills under Auto + use_theme_bg=false: fills with palette.surface, separators stay bg=None
        let mut cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![text_widget("A"), text_widget("B")],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        cfg.globals.default_padding = PaddingSpec::uniform(0);
        cfg.globals.default_separator = Some(" ".to_owned());
        cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        cfg.globals.end_cap = Some("\u{e0b4}".to_owned());
        cfg.globals.palette = Some(palette.clone());
        cfg.globals.use_theme_bg = false;
        cfg.globals.capsule_fill = CapsuleFillMode::Auto;

        let opts_nf = RenderOptions::default().with_nerd_font(true);
        let transparent_pills = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        let line = &transparent_pills.lines[0];
        assert_eq!(line.plain, "\u{e0b6}A\u{e0b4} \u{e0b6}B\u{e0b4}");
        let a_run = line.styled_runs.iter().find(|r| r.text == "A").unwrap();
        assert_eq!(a_run.bg, Some(surface));
        let sep_run = line.styled_runs.iter().find(|r| r.text == " ").unwrap();
        assert_eq!(sep_run.bg, None);
        assert_eq!(line.styled_runs[0].fg, Some(surface));
        assert_eq!(line.styled_runs[0].bg, None);

        // 2) Same solid pills with use_theme_bg=true and globals.bg override: body uses globals.bg,
        //    separators & cap canvas stay strictly on palette.bg (no bleed!)
        let override_bg = ColorSpec::Basic(BasicColor::Blue);
        cfg.globals.use_theme_bg = true;
        cfg.globals.bg = Some(override_bg);
        let themed_pills = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        let t_line = &themed_pills.lines[0];
        assert_eq!(
            t_line
                .styled_runs
                .iter()
                .find(|r| r.text == "A")
                .unwrap()
                .bg,
            Some(override_bg)
        );
        assert_eq!(
            t_line
                .styled_runs
                .iter()
                .find(|r| r.text == " ")
                .unwrap()
                .bg,
            Some(bar_bg)
        );
        assert_eq!(t_line.styled_runs[0].fg, Some(override_bg));
        assert_eq!(t_line.styled_runs[0].bg, Some(bar_bg));

        // 3) No palette fallback uses DEFAULT_CAPSULE_SURFACE_BG (Ansi256(237))
        cfg.globals.palette = None;
        cfg.globals.bg = None;
        cfg.globals.use_theme_bg = false;
        let fallback_pills = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        assert_eq!(
            fallback_pills.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == "A")
                .unwrap()
                .bg,
            Some(DEFAULT_CAPSULE_SURFACE_BG)
        );
        assert_eq!(
            fallback_pills.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == " ")
                .unwrap()
                .bg,
            None
        );

        // 4) Solid pills with capsule_fill: Off stay transparent
        cfg.globals.capsule_fill = CapsuleFillMode::Off;
        let off_pills = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        assert_eq!(
            off_pills.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == "A")
                .unwrap()
                .bg,
            None
        );

        // 5) Outline caps "(" / ")" stay transparent under Auto, fill under On
        cfg.globals.palette = Some(palette);
        cfg.globals.start_cap = Some("(".to_owned());
        cfg.globals.end_cap = Some(")".to_owned());
        cfg.globals.capsule_fill = CapsuleFillMode::Auto;
        let outline_auto = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        assert_eq!(
            outline_auto.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == "A")
                .unwrap()
                .bg,
            None
        );

        cfg.globals.capsule_fill = CapsuleFillMode::On;
        let outline_on = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        assert_eq!(
            outline_on.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == "A")
                .unwrap()
                .bg,
            Some(surface)
        );
        assert_eq!(
            outline_on.lines[0]
                .styled_runs
                .iter()
                .find(|r| r.text == " ")
                .unwrap()
                .bg,
            None
        );

        // 6) Legacy non-capped layout (high-contrast pattern: globals.bg = Black) keeps separator bg = Black
        let mut legacy = Config {
            lines: vec![LineConfig {
                widgets: vec![text_widget("A"), text_widget("B")],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        legacy.globals.default_padding = PaddingSpec::uniform(0);
        legacy.globals.default_separator = Some("|".to_owned());
        legacy.globals.bg = Some(ColorSpec::Basic(BasicColor::Black));
        let legacy_rendered = render_status_line(&legacy, &ctx, &registry, &opts_nf);
        assert!(
            legacy_rendered.lines[0]
                .styled_runs
                .iter()
                .all(|r| r.bg == Some(ColorSpec::Basic(BasicColor::Black)))
        );
    }

    #[test]
    fn single_symbol_cutout_ribbons_and_parallelograms_with_center_mode() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();
        let palette = test_surface_palette();
        let bar_bg = palette.bg.unwrap();
        let surface = palette.surface.unwrap();

        for (glyph, mirrored) in [("\u{e0b0}", "\u{e0b2}"), ("\u{e0b8}", "\u{e0ba}")] {
            let make_cfg = |mode: CenterMode| {
                let mut cfg = Config {
                    lines: vec![LineConfig {
                        widgets: vec![
                            text_widget("LEFT"),
                            WidgetInstance::new(widget_ids::FLEX_SPACER),
                            text_widget("RGT"),
                        ],
                        ..LineConfig::default()
                    }],
                    ..Config::default()
                };
                cfg.globals.default_padding = PaddingSpec::uniform(0);
                cfg.globals.start_cap = Some(glyph.to_owned());
                cfg.globals.end_cap = Some(glyph.to_owned());
                cfg.globals.palette = Some(palette.clone());
                cfg.globals.use_theme_bg = true;
                cfg.globals.center_mode = mode;
                cfg
            };

            let opts = RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(24);

            // Off & Literal: left and right both have inward cutout leading cap and outward trailing cap
            for mode in [CenterMode::Off, CenterMode::Literal] {
                let rendered = render_status_line(&make_cfg(mode), &ctx, &registry, &opts);
                let line = &rendered.lines[0];
                assert_eq!(line.display_width, 24);
                let left_runs: Vec<_> = line
                    .styled_runs
                    .iter()
                    .filter(|r| r.widget_index == Some(0))
                    .collect();
                assert_eq!(left_runs[0].text, glyph);
                assert_eq!(left_runs[0].fg, Some(bar_bg));
                assert_eq!(left_runs[0].bg, Some(surface));
                assert_eq!(left_runs[2].text, glyph);
                assert_eq!(left_runs[2].fg, Some(surface));
                assert_eq!(left_runs[2].bg, Some(bar_bg));

                let right_runs: Vec<_> = line
                    .styled_runs
                    .iter()
                    .filter(|r| r.widget_index == Some(2))
                    .collect();
                assert_eq!(right_runs[0].text, glyph);
                assert_eq!(right_runs[0].fg, Some(bar_bg));
                assert_eq!(right_runs[0].bg, Some(surface));
                assert_eq!(right_runs[2].text, glyph);
                assert_eq!(right_runs[2].fg, Some(surface));
                assert_eq!(right_runs[2].bg, Some(bar_bg));
            }

            // Mirror: right half reflects glyph -> leading becomes outward, trailing becomes inward cutout!
            let mirrored_res =
                render_status_line(&make_cfg(CenterMode::Mirror), &ctx, &registry, &opts);
            let m_line = &mirrored_res.lines[0];
            assert_eq!(m_line.display_width, 24);
            let right_runs: Vec<_> = m_line
                .styled_runs
                .iter()
                .filter(|r| r.widget_index == Some(2))
                .collect();
            assert_eq!(right_runs[0].text, mirrored);
            assert_eq!(right_runs[0].fg, Some(surface));
            assert_eq!(right_runs[0].bg, Some(bar_bg));
            assert_eq!(right_runs[2].text, mirrored);
            assert_eq!(right_runs[2].fg, Some(bar_bg));
            assert_eq!(right_runs[2].bg, Some(surface));
        }
    }

    #[test]
    fn chained_powerline_alternating_surfaces_equal_bg_merge_and_breakers() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();
        let palette = test_surface_palette();
        let bar_bg = palette.bg.unwrap();
        let surface = palette.surface.unwrap();
        let surface_alt = palette.surface_alt.unwrap();
        let sep_fg = palette.separator.unwrap();

        // 1) Alternating surface -> surface_alt -> surface with outer caps and owned boundaries
        let mut cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![text_widget("A"), text_widget("B"), text_widget("C")],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        cfg.globals.default_padding = PaddingSpec::uniform(0);
        cfg.globals.default_separator = Some(" | ".to_owned());
        cfg.globals.cap_join = CapJoinMode::Chained;
        cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        cfg.globals.end_cap = Some("\u{e0b0}".to_owned());
        cfg.globals.palette = Some(palette.clone());
        cfg.globals.use_theme_bg = true;

        let opts_nf = RenderOptions::default().with_nerd_font(true);
        let chained = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        let line = &chained.lines[0];
        assert_eq!(line.plain, "\u{e0b6}A\u{e0b0}B\u{e0b0}C\u{e0b0}");
        assert_eq!(line.display_width, 7);

        // Verify alternating backgrounds and boundary transition colors + left ownership
        let run_a = line.styled_runs.iter().find(|r| r.text == "A").unwrap();
        let run_b = line.styled_runs.iter().find(|r| r.text == "B").unwrap();
        let run_c = line.styled_runs.iter().find(|r| r.text == "C").unwrap();
        assert_eq!(run_a.bg, Some(surface));
        assert_eq!(run_b.bg, Some(surface_alt));
        assert_eq!(run_c.bg, Some(surface));

        let bnd_ab = &line.styled_runs[2];
        assert_eq!(bnd_ab.text, "\u{e0b0}");
        assert_eq!(bnd_ab.fg, Some(surface));
        assert_eq!(bnd_ab.bg, Some(surface_alt));
        assert_eq!(bnd_ab.widget_index, Some(0));

        let bnd_bc = &line.styled_runs[4];
        assert_eq!(bnd_bc.text, "\u{e0b0}");
        assert_eq!(bnd_bc.fg, Some(surface_alt));
        assert_eq!(bnd_bc.bg, Some(surface));
        assert_eq!(bnd_bc.widget_index, Some(1));

        let outer_end = &line.styled_runs[6];
        assert_eq!(outer_end.text, "\u{e0b0}");
        assert_eq!(outer_end.fg, Some(surface));
        assert_eq!(outer_end.bg, Some(bar_bg));
        assert_eq!(outer_end.widget_index, Some(2));

        // Hit spans are strictly contiguous and monotonic: [0,3), [3,5), [5,7)
        assert_eq!(
            line.widget_spans
                .iter()
                .map(|s| (s.widget_index, s.start_col, s.end_col))
                .collect::<Vec<_>>(),
            vec![(0, 0, 3), (1, 3, 5), (2, 5, 7)]
        );

        // 2) Equal-bg neighbors emit thin divider on left.bg; MergeMode pair shares one surface
        let mut pinned_a = text_widget("P1");
        pinned_a.bg = Some(ColorSpec::Basic(BasicColor::Blue));
        let mut pinned_b = text_widget("P2");
        pinned_b.bg = Some(ColorSpec::Basic(BasicColor::Blue));
        let m1 = text_widget("M1");
        let mut m2 = text_widget("M2");
        m2.merge = Some(MergeMode::MergeNoPadding);
        let tail = text_widget("T");

        cfg.lines[0].widgets = vec![pinned_a, pinned_b, sep_widget("::"), m1, m2, tail];
        let mixed = render_status_line(&cfg, &ctx, &registry, &opts_nf);
        let m_line = &mixed.lines[0];
        // Run 1: P1 (Blue) \u{e0b1} P2 (Blue) \u{e0b0}
        // Explicit sep: "::" (bg = bar_bg)
        // Run 2 (restarts at surface!): [M1+M2] (surface) \u{e0b0} T (surface_alt) \u{e0b0}
        assert_eq!(
            m_line.plain,
            "\u{e0b6}P1\u{e0b1}P2\u{e0b0}::\u{e0b6}M1M2\u{e0b0}T\u{e0b0}"
        );
        let thin = m_line
            .styled_runs
            .iter()
            .find(|r| r.text == "\u{e0b1}")
            .expect("thin divider");
        assert_eq!(thin.fg, Some(sep_fg));
        assert_eq!(thin.bg, Some(ColorSpec::Basic(BasicColor::Blue)));
        assert_eq!(thin.widget_index, Some(0));

        let m1_run = m_line.styled_runs.iter().find(|r| r.text == "M1").unwrap();
        let m2_run = m_line.styled_runs.iter().find(|r| r.text == "M2").unwrap();
        let t_run = m_line.styled_runs.iter().find(|r| r.text == "T").unwrap();
        assert_eq!(m1_run.bg, Some(surface));
        assert_eq!(m2_run.bg, Some(surface));
        assert_eq!(t_run.bg, Some(surface_alt));

        // Explicit separator stays isolated on outer_bar_bg
        let exp_sep = m_line.styled_runs.iter().find(|r| r.text == "::").unwrap();
        assert_eq!(exp_sep.bg, Some(bar_bg));
        assert_eq!(exp_sep.widget_index, None);
    }

    #[test]
    fn chained_powerline_center_mode_mirror_truncation_and_nerd_font_off_parity() {
        let registry = WidgetRegistry::with_builtins();
        let ctx = RenderContext::default();
        let palette = test_surface_palette();
        let bar_bg = palette.bg.unwrap();
        let surface = palette.surface.unwrap();
        let surface_alt = palette.surface_alt.unwrap();

        let mut cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    text_widget("L1"),
                    text_widget("L2"),
                    WidgetInstance::new(widget_ids::FLEX_SPACER),
                    text_widget("R1"),
                    text_widget("R2"),
                ],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        cfg.globals.default_padding = PaddingSpec::uniform(0);
        cfg.globals.cap_join = CapJoinMode::Chained;
        cfg.globals.start_cap = Some("\u{e0b6}".to_owned());
        cfg.globals.end_cap = Some("\u{e0b0}".to_owned());
        cfg.globals.palette = Some(palette);
        cfg.globals.use_theme_bg = true;
        cfg.globals.center_mode = CenterMode::Mirror;

        // 1) Bounded Mirror: left run points right (U+E0B0), right run reflects left (U+E0B2) with inverted colors!
        let mir_24 = render_status_line(
            &cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(true)
                .with_terminal_width(24),
        );
        let line = &mir_24.lines[0];
        assert_eq!(line.display_width, 24);
        assert_eq!(
            line.plain,
            "\u{e0b6}L1\u{e0b0}L2\u{e0b0}          \u{e0b2}R1\u{e0b2}R2\u{e0b4}"
        );
        let right_lead = line
            .styled_runs
            .iter()
            .find(|r| r.widget_index == Some(3) && r.text == "\u{e0b2}")
            .expect("R1 mirrored outer leading cap");
        assert_eq!(right_lead.fg, Some(surface));
        assert_eq!(right_lead.bg, Some(bar_bg));

        // Internal R1->R2 boundary: mirrored U+E0B2 with fg = R2.bg (surface_alt), bg = R1.bg (surface)
        let r1_runs: Vec<_> = line
            .styled_runs
            .iter()
            .filter(|r| r.widget_index == Some(3))
            .collect();
        let right_bnd = r1_runs.last().unwrap();
        assert_eq!(right_bnd.text, "\u{e0b2}");
        assert_eq!(right_bnd.fg, Some(surface_alt));
        assert_eq!(right_bnd.bg, Some(surface));

        let right_trail = line
            .styled_runs
            .iter()
            .find(|r| r.widget_index == Some(4) && r.text == "\u{e0b4}")
            .expect("R2 mirrored outer trailing cap");
        assert_eq!(right_trail.fg, Some(surface_alt));
        assert_eq!(right_trail.bg, Some(bar_bg));

        // 2) Nerd Font Off parity: zero BMP PUA in plain & ansi, distinct-bg transitions drop to clean blocks
        let nf_off = render_status_line(
            &cfg,
            &ctx,
            &registry,
            &RenderOptions::default()
                .with_nerd_font(false)
                .with_terminal_width(24),
        );
        assert_eq!(nf_off.lines[0].display_width, 24);
        assert!(!has_bmp_pua(&nf_off.lines[0].plain));
        assert!(!has_bmp_pua(&nf_off.lines[0].ansi));
        assert!(nf_off.lines[0].plain.contains("L1L2"));
        assert!(nf_off.lines[0].plain.contains("R1R2"));

        // 3) Stage 2/3 truncation sweep across narrow widths: always display_width <= max_width
        for w in 0..=20 {
            let narrow = render_status_line(
                &cfg,
                &ctx,
                &registry,
                &RenderOptions::default()
                    .with_nerd_font(true)
                    .with_terminal_width(w),
            );
            assert!(
                narrow.lines[0].display_width <= w,
                "chained line overflowed width {w}: {} {:?}",
                narrow.lines[0].display_width,
                narrow.lines[0].plain
            );
            let mut prev_end = 0usize;
            for span in &narrow.lines[0].widget_spans {
                assert!(span.start_col >= prev_end);
                assert!(span.end_col <= narrow.lines[0].display_width);
                prev_end = span.end_col;
            }
        }
    }
}
