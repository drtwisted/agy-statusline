//! Git VCS widgets: `git_status`, `git_branch`, `git_changes`, `git_worktree`, and `git_remote` (`C1`–`C3`).

use crate::config::{GlobalConfig, HideCondition, WidgetInstance, widget_ids};
use crate::ingest::{DataDemand, GitCoreInfo, GitRemoteEndpoint, RenderContext};
use crate::widgets::catalog::{
    clean_non_empty, push_icon_prefix, push_label_prefix, take_graphemes,
};
use crate::widgets::contract::{
    OutputSpan, RenderEvalOptions, RenderedSegment, Severity, Widget, WidgetCapabilities,
    WidgetCategory, WidgetDescriptor, WidgetOutput, effective_raw,
};
use crate::widgets::format::sanitize_hyperlink_url;
use crate::widgets::hide::{HideSignals, should_hide};
use crate::widgets::options::{
    EnumVariant, ICON_OPTION, OptionBag, OptionDefault, OptionDescriptor, OptionKind,
};
use crate::widgets::registry::WidgetRegistry;

pub(crate) fn register(registry: &mut WidgetRegistry) {
    registry
        .register(GitStatusWidget)
        .expect("git_status ID must be unique");
    registry
        .register(GitBranchWidget)
        .expect("git_branch ID must be unique");
    registry
        .register(GitChangesWidget)
        .expect("git_changes ID must be unique");
    registry
        .register(GitWorktreeWidget)
        .expect("git_worktree ID must be unique");
    registry
        .register(GitRemoteWidget)
        .expect("git_remote ID must be unique");
}

static GIT_CORE_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static GIT_BRANCH_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static GIT_CHANGES_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::Zero,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::DefaultValue,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static GIT_WORKTREE_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::DefaultValue,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

static GIT_REMOTE_HIDE_CONDITIONS: &[HideCondition] = &[
    HideCondition::NoVcs,
    HideCondition::NoData,
    HideCondition::Empty,
    HideCondition::Idle,
    HideCondition::MergeTargetHidden,
];

fn diff_stats_enabled(instance: &WidgetInstance) -> bool {
    let bag = OptionBag::from_instance(instance);
    bag.get_bool("show_diff_stats", true) && bag.get_bool("diff_stats", true)
}

fn git_remote_web_url(ctx: &RenderContext) -> Option<String> {
    ctx.git
        .as_ref()
        .and_then(|git| git.remote.as_ref())
        .and_then(|remote| remote.origin.as_ref())
        .and_then(|origin| origin.web_url.as_deref())
        .and_then(|url| sanitize_hyperlink_url(url, true))
}

fn format_branch_label(core: &GitCoreInfo) -> String {
    if !core.detached
        && let Some(branch) = clean_non_empty(core.branch.as_deref())
    {
        return branch;
    }

    if let Some(short) = clean_non_empty(core.short_sha.as_deref()) {
        return format!("@{short}");
    }

    if let Some(full) = clean_non_empty(core.head_sha.as_deref()) {
        let short = take_graphemes(&full, 7);
        if !short.is_empty() {
            return format!("@{short}");
        }
    }

    if let Some(branch) = clean_non_empty(core.branch.as_deref()) {
        return branch;
    }

    "(unborn)".to_owned()
}

fn collect_change_counts(core: &GitCoreInfo, show_counts: bool, show_stash: bool) -> Vec<String> {
    let mut parts = Vec::new();
    if show_counts {
        if core.staged_count > 0 {
            parts.push(format!("+{}", core.staged_count));
        }
        if core.unstaged_count > 0 {
            parts.push(format!("~{}", core.unstaged_count));
        }
        if core.untracked_count > 0 {
            parts.push(format!("?{}", core.untracked_count));
        }
        if core.conflict_count > 0 {
            parts.push(format!("!{}", core.conflict_count));
        }
    }
    if show_stash && core.stash_count > 0 {
        parts.push(format!("^{}", core.stash_count));
    }
    parts
}

fn format_ahead_behind(core: &GitCoreInfo) -> Option<String> {
    let mut parts = Vec::new();
    if core.ahead > 0 {
        parts.push(format!("↑{}", core.ahead));
    }
    if core.behind > 0 {
        parts.push(format!("↓{}", core.behind));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn format_diff_stats(core: &GitCoreInfo) -> Option<String> {
    let insertions = core.insertions.unwrap_or(0);
    let deletions = core.deletions.unwrap_or(0);
    let mut parts = Vec::new();
    if insertions > 0 {
        parts.push(format!("+{insertions}"));
    }
    if deletions > 0 {
        parts.push(format!("-{deletions}"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" "))
    }
}

fn git_core_severity(core: &GitCoreInfo) -> Severity {
    if core.conflict_count > 0 {
        Severity::Critical
    } else if core.is_dirty {
        Severity::Warning
    } else {
        Severity::Normal
    }
}

fn push_paren_detail(spans: &mut Vec<OutputSpan>, text: impl Into<String>) {
    spans.push(OutputSpan::normal(" "));
    spans.push(OutputSpan::paren("("));
    spans.push(OutputSpan::muted(text));
    spans.push(OutputSpan::paren(")"));
}

// ---------------------------------------------------------------------------
// git_status
// ---------------------------------------------------------------------------

static GIT_STATUS_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_ahead_behind",
        label: "Show Ahead/Behind",
        description: "Display upstream commit divergence (↑ahead ↓behind).",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_counts",
        label: "Show File Counts",
        description: "Display staged, unstaged, untracked, and conflict counts.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_diff_stats",
        label: "Show Diff Stats",
        description: "Display +insertions -deletions line diff counts.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_stash",
        label: "Show Stash Count",
        description: "Display ^N when Git stashes exist.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
    OptionDescriptor {
        key: "hyperlink",
        label: "Hyperlink",
        description: "Attach sanitized origin web_url as an OSC 8 hyperlink on the branch.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static GIT_STATUS_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::GIT_STATUS,
    display_name: "Git Status",
    description: "Displays branch/detached HEAD, dirty status, counts, ahead/behind, and diff stats.",
    category: WidgetCategory::GitVcs,
    keywords: &["git", "status", "branch", "dirty", "diff", "vcs"],
    options: GIT_STATUS_OPTIONS,
    supported_hide_conditions: GIT_CORE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_hyperlink: true,
        ..WidgetCapabilities::NONE
    },
};

/// Composite Git repository status widget (`C1`).
pub struct GitStatusWidget;

impl Widget for GitStatusWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &GIT_STATUS_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{e0a0}")
    }

    fn demand(&self, instance: &WidgetInstance) -> DataDemand {
        let bag = OptionBag::from_instance(instance);
        DataDemand {
            git_core: true,
            git_diff_stats: diff_stats_enabled(instance),
            git_remote: bag.get_bool("hyperlink", false),
            ..DataDemand::default()
        }
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let show_ahead_behind = bag.get_bool("show_ahead_behind", true);
        let show_counts = bag.get_bool("show_counts", true);
        let show_diff_stats = diff_stats_enabled(instance);
        let show_stash = bag.get_bool("show_stash", false);
        let hyperlink = bag.get_bool("hyperlink", false);

        let core_opt = ctx.git.as_ref().and_then(|git| git.core.as_ref());
        let mut signals = HideSignals::from_context(ctx);
        match core_opt {
            None => {
                signals.no_vcs = true;
                signals.no_data = true;
                signals.is_empty = true;
            }
            Some(core) => {
                let has_diff = show_diff_stats
                    && (core.insertions.unwrap_or(0) > 0 || core.deletions.unwrap_or(0) > 0);
                signals.is_zero = !core.is_dirty
                    && core.ahead == 0
                    && core.behind == 0
                    && !has_diff
                    && (!show_stash || core.stash_count == 0);
            }
        }

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(core) = core_opt else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        let mut branch_span = OutputSpan::value(format_branch_label(core));
        if hyperlink && let Some(url) = git_remote_web_url(ctx) {
            branch_span = branch_span.with_http_hyperlink(&url);
        }
        spans.push(branch_span);

        if core.is_dirty {
            spans.push(OutputSpan::label("*"));
        }

        let counts = collect_change_counts(core, show_counts, show_stash);
        if !counts.is_empty() {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::label(counts.join(" ")));
        }

        if show_ahead_behind && let Some(ab) = format_ahead_behind(core) {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::muted(ab));
        }

        if show_diff_stats && let Some(diff) = format_diff_stats(core) {
            push_paren_detail(&mut spans, diff);
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(git_core_severity(core)))
    }
}

// ---------------------------------------------------------------------------
// git_branch
// ---------------------------------------------------------------------------

static GIT_BRANCH_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_ahead_behind",
        label: "Show Ahead/Behind",
        description: "Display upstream commit divergence (↑ahead ↓behind).",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_dirty_mark",
        label: "Show Dirty Mark",
        description: "Append '*' when the working tree has uncommitted changes.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "hyperlink",
        label: "Hyperlink",
        description: "Attach sanitized origin web_url as an OSC 8 hyperlink on the branch.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static GIT_BRANCH_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::GIT_BRANCH,
    display_name: "Git Branch",
    description: "Displays the active Git branch or detached HEAD short SHA.",
    category: WidgetCategory::GitVcs,
    keywords: &["git", "branch", "head", "sha", "detached", "vcs"],
    options: GIT_BRANCH_OPTIONS,
    supported_hide_conditions: GIT_BRANCH_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_hyperlink: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone Git branch widget (`C1`).
pub struct GitBranchWidget;

impl Widget for GitBranchWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &GIT_BRANCH_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{e0a0}")
    }

    fn demand(&self, instance: &WidgetInstance) -> DataDemand {
        let bag = OptionBag::from_instance(instance);
        DataDemand {
            git_core: true,
            git_remote: bag.get_bool("hyperlink", false),
            ..DataDemand::default()
        }
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let show_ahead_behind = bag.get_bool("show_ahead_behind", true);
        let show_dirty_mark = bag.get_bool("show_dirty_mark", true);
        let hyperlink = bag.get_bool("hyperlink", false);

        let core_opt = ctx.git.as_ref().and_then(|git| git.core.as_ref());
        let mut signals = HideSignals::from_context(ctx);
        if core_opt.is_none() {
            signals.no_vcs = true;
            signals.no_data = true;
            signals.is_empty = true;
        }

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(core) = core_opt else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        let mut branch_span = OutputSpan::value(format_branch_label(core));
        if hyperlink && let Some(url) = git_remote_web_url(ctx) {
            branch_span = branch_span.with_http_hyperlink(&url);
        }
        spans.push(branch_span);

        if show_dirty_mark && core.is_dirty {
            spans.push(OutputSpan::label("*"));
        }

        if show_ahead_behind && let Some(ab) = format_ahead_behind(core) {
            spans.push(OutputSpan::normal(" "));
            spans.push(OutputSpan::muted(ab));
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(git_core_severity(core)))
    }
}

// ---------------------------------------------------------------------------
// git_changes
// ---------------------------------------------------------------------------

static GIT_CHANGES_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_counts",
        label: "Show File Counts",
        description: "Display staged, unstaged, untracked, and conflict counts.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_diff_stats",
        label: "Show Diff Stats",
        description: "Display +insertions -deletions line diff counts.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "show_stash",
        label: "Show Stash Count",
        description: "Display ^N when Git stashes exist.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
];

static GIT_CHANGES_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::GIT_CHANGES,
    display_name: "Git Changes",
    description: "Displays working-tree dirty file counts and line diff statistics.",
    category: WidgetCategory::GitVcs,
    keywords: &["git", "changes", "diff", "staged", "unstaged", "dirty"],
    options: GIT_CHANGES_OPTIONS,
    supported_hide_conditions: GIT_CHANGES_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Standalone Git working-tree changes and diff-stats widget (`C1`).
pub struct GitChangesWidget;

impl Widget for GitChangesWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &GIT_CHANGES_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f440}")
    }

    fn demand(&self, instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            git_core: true,
            git_diff_stats: diff_stats_enabled(instance),
            ..DataDemand::default()
        }
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let show_counts = bag.get_bool("show_counts", true);
        let show_diff_stats = diff_stats_enabled(instance);
        let show_stash = bag.get_bool("show_stash", false);

        let core_opt = ctx.git.as_ref().and_then(|git| git.core.as_ref());
        let mut signals = HideSignals::from_context(ctx);
        match core_opt {
            None => {
                signals.no_vcs = true;
                signals.no_data = true;
                signals.is_empty = true;
            }
            Some(core) => {
                let ins = core.insertions.unwrap_or(0);
                let del = core.deletions.unwrap_or(0);
                let clean = !core.is_dirty
                    && ins == 0
                    && del == 0
                    && (!show_stash || core.stash_count == 0);
                signals.is_zero = clean;
                signals.is_default_value = clean;
                signals.is_empty = clean;
            }
        }

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(core) = core_opt else {
            return WidgetOutput::Hidden;
        };

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        if signals.is_zero {
            spans.push(OutputSpan::muted("clean"));
            return WidgetOutput::Visible(
                RenderedSegment::new(spans).with_severity(Severity::Normal),
            );
        }

        let counts = collect_change_counts(core, show_counts, show_stash);
        let diff = if show_diff_stats {
            format_diff_stats(core)
        } else {
            None
        };

        match (counts.is_empty(), diff) {
            (false, Some(diff_text)) => {
                spans.push(OutputSpan::value(counts.join(" ")));
                push_paren_detail(&mut spans, diff_text);
            }
            (false, None) => {
                spans.push(OutputSpan::value(counts.join(" ")));
            }
            (true, Some(diff_text)) => {
                spans.push(OutputSpan::value(diff_text));
            }
            (true, None) => {
                spans.push(OutputSpan::value("*"));
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(git_core_severity(core)))
    }
}

// ---------------------------------------------------------------------------
// git_worktree
// ---------------------------------------------------------------------------

static GIT_WORKTREE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "show_count",
        label: "Show Worktree Count",
        description: "Append total attached worktree count in parentheses.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "only_linked",
        label: "Only Linked Worktrees",
        description: "Hide automatically when inside the primary/main worktree.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static GIT_WORKTREE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::GIT_WORKTREE,
    display_name: "Git Worktree",
    description: "Displays active linked Git worktree name and total worktree count.",
    category: WidgetCategory::GitVcs,
    keywords: &["git", "worktree", "linked", "tree", "vcs"],
    options: GIT_WORKTREE_OPTIONS,
    supported_hide_conditions: GIT_WORKTREE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        ..WidgetCapabilities::NONE
    },
};

/// Git worktree topology widget (`C2`).
pub struct GitWorktreeWidget;

impl Widget for GitWorktreeWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &GIT_WORKTREE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f126}")
    }

    fn default_label(&self, _instance: &WidgetInstance) -> &'static str {
        "wt"
    }

    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            git_worktree: true,
            ..DataDemand::default()
        }
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let show_count = bag.get_bool("show_count", true);
        let only_linked = bag.get_bool("only_linked", true);

        let wt_opt = ctx.git.as_ref().and_then(|git| git.worktree.as_ref());
        let mut signals = HideSignals::from_context(ctx);
        if ctx.git.is_none() {
            signals.no_vcs = true;
        }
        match wt_opt {
            None => {
                signals.no_data = true;
                signals.is_empty = true;
            }
            Some(wt) => {
                signals.is_default_value = !wt.is_linked_worktree;
                signals.is_empty = only_linked && !wt.is_linked_worktree;
            }
        }

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(wt) = wt_opt else {
            return WidgetOutput::Hidden;
        };
        if only_linked && !wt.is_linked_worktree {
            return WidgetOutput::Hidden;
        }

        let name = clean_non_empty(wt.worktree_name.as_deref()).unwrap_or_else(|| {
            if wt.is_linked_worktree {
                "worktree".to_owned()
            } else {
                "main".to_owned()
            }
        });

        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);
        spans.push(OutputSpan::value(name));

        if show_count && wt.worktree_count > 0 {
            push_paren_detail(&mut spans, wt.worktree_count.to_string());
        }

        let severity = if wt.is_linked_worktree {
            Severity::Info
        } else {
            Severity::Normal
        };
        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(severity))
    }
}

// ---------------------------------------------------------------------------
// git_remote
// ---------------------------------------------------------------------------

static GIT_REMOTE_TARGETS: &[EnumVariant] = &[
    EnumVariant {
        value: "origin",
        label: "Origin",
        description: "Show the origin remote endpoint.",
    },
    EnumVariant {
        value: "upstream",
        label: "Upstream",
        description: "Show the upstream remote endpoint when configured.",
    },
    EnumVariant {
        value: "auto",
        label: "Auto",
        description: "Prefer origin and fall back to upstream if origin is absent.",
    },
];

static GIT_REMOTE_OPTIONS: &[OptionDescriptor] = &[
    ICON_OPTION,
    OptionDescriptor {
        key: "target",
        label: "Remote Target",
        description: "Select which Git remote endpoint to display.",
        kind: OptionKind::Enum {
            variants: GIT_REMOTE_TARGETS,
        },
        default: OptionDefault::Text("origin"),
    },
    OptionDescriptor {
        key: "show_host",
        label: "Show Host",
        description: "Prefix the owner/repo slug with the parsed Git host.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(false),
    },
    OptionDescriptor {
        key: "show_fork",
        label: "Show Fork Indicator",
        description: "Display fork/upstream badge when origin differs from upstream.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
    OptionDescriptor {
        key: "hyperlink",
        label: "Hyperlink",
        description: "Attach sanitized web_url as an OSC 8 hyperlink.",
        kind: OptionKind::Bool,
        default: OptionDefault::Bool(true),
    },
];

static GIT_REMOTE_DESCRIPTOR: WidgetDescriptor = WidgetDescriptor {
    id: widget_ids::GIT_REMOTE,
    display_name: "Git Remote",
    description: "Displays repository owner/repo, fork status, and browseable OSC 8 link.",
    category: WidgetCategory::GitVcs,
    keywords: &["git", "remote", "origin", "upstream", "fork", "link", "vcs"],
    options: GIT_REMOTE_OPTIONS,
    supported_hide_conditions: GIT_REMOTE_HIDE_CONDITIONS,
    capabilities: WidgetCapabilities {
        supports_raw: true,
        supports_label: true,
        supports_dim_parens: true,
        supports_hyperlink: true,
        ..WidgetCapabilities::NONE
    },
};

/// Git remote and fork widget (`C3`).
pub struct GitRemoteWidget;

impl Widget for GitRemoteWidget {
    fn descriptor(&self) -> &'static WidgetDescriptor {
        &GIT_REMOTE_DESCRIPTOR
    }

    fn default_nerd_icon(&self, _instance: &WidgetInstance) -> Option<&'static str> {
        Some("\u{f0c2}")
    }

    fn demand(&self, _instance: &WidgetInstance) -> DataDemand {
        DataDemand {
            git_remote: true,
            ..DataDemand::default()
        }
    }

    fn render(
        &self,
        ctx: &RenderContext,
        instance: &WidgetInstance,
        globals: &GlobalConfig,
        eval: RenderEvalOptions,
    ) -> WidgetOutput {
        let bag = OptionBag::from_instance(instance);
        let raw_mode = effective_raw(instance, globals);
        let target = bag.get_enum("target", &["origin", "upstream", "auto"], "origin");
        let show_host = bag.get_bool("show_host", false);
        let show_fork = bag.get_bool("show_fork", true);
        let hyperlink = bag.get_bool("hyperlink", true);

        let remote_opt = ctx.git.as_ref().and_then(|git| git.remote.as_ref());
        let endpoint = match (remote_opt, target) {
            (Some(remote), "upstream") => remote.upstream.as_ref(),
            (Some(remote), "auto") => remote.origin.as_ref().or(remote.upstream.as_ref()),
            (Some(remote), _) => remote.origin.as_ref(),
            (None, _) => None,
        };

        let mut signals = HideSignals::from_context(ctx);
        if ctx.git.is_none() || remote_opt.is_none() {
            signals.no_vcs = true;
        }
        if endpoint.is_none() {
            signals.no_data = true;
            signals.is_empty = true;
        }

        if should_hide(&instance.hide_when, signals, eval.clone()) {
            return WidgetOutput::Hidden;
        }
        let Some(remote) = remote_opt else {
            return WidgetOutput::Hidden;
        };
        let Some(ep) = endpoint else {
            return WidgetOutput::Hidden;
        };

        let slug = format_endpoint_label(ep, show_host);
        let mut spans = Vec::new();
        push_icon_prefix(self, &mut spans, instance, raw_mode, &eval);
        push_label_prefix(self, &mut spans, instance, globals);

        let mut slug_span = OutputSpan::value(slug);
        if hyperlink
            && let Some(raw_url) = ep.web_url.as_deref()
            && let Some(url) = sanitize_hyperlink_url(raw_url, true)
        {
            slug_span = slug_span.with_http_hyperlink(&url);
        }
        spans.push(slug_span);

        if show_fork && remote.is_fork {
            if ep.name != "upstream"
                && let Some(upstream) = remote.upstream.as_ref()
                && let Some(up_slug) = format_endpoint_slug(upstream)
            {
                push_paren_detail(&mut spans, format!("fork: {up_slug}"));
            } else {
                push_paren_detail(&mut spans, "fork");
            }
        }

        WidgetOutput::Visible(RenderedSegment::new(spans).with_severity(Severity::Normal))
    }
}

fn format_endpoint_slug(ep: &GitRemoteEndpoint) -> Option<String> {
    let owner = clean_non_empty(ep.owner.as_deref());
    let repo = clean_non_empty(ep.repo.as_deref());
    match (owner, repo) {
        (Some(o), Some(r)) => Some(format!("{o}/{r}")),
        (None, Some(r)) => Some(r),
        (Some(o), None) => Some(o),
        (None, None) => None,
    }
}

fn format_endpoint_label(ep: &GitRemoteEndpoint, show_host: bool) -> String {
    let base = format_endpoint_slug(ep)
        .or_else(|| clean_non_empty(Some(ep.raw_url.as_str())))
        .unwrap_or_else(|| ep.name.clone());

    if show_host
        && let Some(host) = clean_non_empty(ep.host.as_deref())
        && !base.contains("://")
        && !base.starts_with(&format!("{host}/"))
    {
        return format!("{host}/{base}");
    }
    base
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ingest::{GitInfo, GitRemoteInfo, GitWorktreeInfo};
    use crate::widgets::{MockScenario, SpanRole};

    #[test]
    fn c1_widgets_demand_and_render_dirty_detached_and_no_vcs() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        let status_default = WidgetInstance::new(widget_ids::GIT_STATUS);
        let status_demand = GitStatusWidget.demand(&status_default);
        assert!(status_demand.git_core);
        assert!(status_demand.git_diff_stats);
        assert!(!status_demand.git_remote);

        let mut status_opts = status_default.clone();
        status_opts
            .options
            .insert("show_diff_stats".to_owned(), json!(false));
        status_opts
            .options
            .insert("hyperlink".to_owned(), json!(true));
        let status_opts_demand = GitStatusWidget.demand(&status_opts);
        assert!(status_opts_demand.git_core);
        assert!(!status_opts_demand.git_diff_stats);
        assert!(status_opts_demand.git_remote);

        let status_out = GitStatusWidget.render(
            &working,
            &status_default,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(
            status_out.plain_text(),
            "feat/wave-5-widgets* +2 ~3 ?1 ↑2 ↓1 (+148 -29)"
        );
        assert_eq!(status_out.as_segment().unwrap().severity, Severity::Warning);
        assert!(
            status_out
                .as_segment()
                .unwrap()
                .spans
                .iter()
                .all(|s| s.hyperlink.is_none())
        );

        let status_linked = GitStatusWidget.render(
            &working,
            &status_opts,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(
            status_linked.plain_text(),
            "feat/wave-5-widgets* +2 ~3 ?1 ↑2 ↓1"
        );
        assert_eq!(
            status_linked.as_segment().unwrap().spans[0]
                .hyperlink
                .as_deref(),
            Some("https://github.com/shyguy/agy-statusline")
        );

        // Detached HEAD & conflict severity
        let mut detached_ctx = working.clone();
        let core = detached_ctx.git.as_mut().unwrap().core.as_mut().unwrap();
        core.detached = true;
        core.branch = None;
        core.conflict_count = 1;
        let detached_out = GitBranchWidget.render(
            &detached_ctx,
            &WidgetInstance::new(widget_ids::GIT_BRANCH),
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(detached_out.plain_text(), "@abcdef0* ↑2 ↓1");
        assert_eq!(
            detached_out.as_segment().unwrap().severity,
            Severity::Critical
        );

        // NoVcs hides cleanly when git is None
        let no_git = RenderContext::default();
        assert!(
            GitStatusWidget
                .render(
                    &no_git,
                    &WidgetInstance::new(widget_ids::GIT_STATUS)
                        .with_hide_when(vec![HideCondition::NoVcs]),
                    &globals,
                    RenderEvalOptions::default(),
                )
                .is_hidden()
        );
        assert!(
            GitChangesWidget
                .render(
                    &MockScenario::Idle.build_context(),
                    &WidgetInstance::new(widget_ids::GIT_CHANGES)
                        .with_hide_when(vec![HideCondition::Zero]),
                    &globals,
                    RenderEvalOptions::default(),
                )
                .is_hidden()
        );
        assert_eq!(
            GitChangesWidget
                .render(
                    &MockScenario::Idle.build_context(),
                    &WidgetInstance::new(widget_ids::GIT_CHANGES),
                    &globals,
                    RenderEvalOptions::default(),
                )
                .plain_text(),
            "clean"
        );
    }

    #[test]
    fn c2_and_c3_worktree_and_remote_render_links_and_forks() {
        let globals = GlobalConfig::default();
        let idle = MockScenario::Idle.build_context();
        let working = MockScenario::Working.build_context();

        let wt_default = WidgetInstance::new(widget_ids::GIT_WORKTREE);
        assert!(GitWorktreeWidget.demand(&wt_default).git_worktree);
        assert!(
            GitWorktreeWidget
                .render(&idle, &wt_default, &globals, RenderEvalOptions::default())
                .is_hidden()
        );

        let mut wt_all = wt_default.clone();
        wt_all
            .options
            .insert("only_linked".to_owned(), json!(false));
        assert_eq!(
            GitWorktreeWidget
                .render(&idle, &wt_all, &globals, RenderEvalOptions::default())
                .plain_text(),
            "wt agy-statusline (1)"
        );

        let wt_working = GitWorktreeWidget.render(
            &working,
            &wt_default,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(wt_working.plain_text(), "wt wt-wave5 (2)");
        assert_eq!(wt_working.as_segment().unwrap().severity, Severity::Info);

        let remote_inst = WidgetInstance::new(widget_ids::GIT_REMOTE);
        assert!(GitRemoteWidget.demand(&remote_inst).git_remote);
        let remote_out = GitRemoteWidget.render(
            &working,
            &remote_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(
            remote_out.plain_text(),
            "shyguy/agy-statusline (fork: drtwisted/agy-statusline)"
        );
        let spans = &remote_out.as_segment().unwrap().spans;
        assert_eq!(
            spans[0].hyperlink.as_deref(),
            Some("https://github.com/shyguy/agy-statusline")
        );
        assert!(spans.iter().any(|s| s.role == SpanRole::Paren));

        // Reject non-http remote web_url
        let unsafe_ctx = RenderContext {
            git: Some(GitInfo {
                core: None,
                worktree: Some(GitWorktreeInfo::default()),
                remote: Some(GitRemoteInfo {
                    origin: Some(GitRemoteEndpoint {
                        name: "origin".to_owned(),
                        raw_url: "git@example.com:a/b.git".to_owned(),
                        host: Some("example.com".to_owned()),
                        owner: Some("a".to_owned()),
                        repo: Some("b".to_owned()),
                        web_url: Some("javascript:alert(1)\x1b[31m".to_owned()),
                    }),
                    upstream: None,
                    is_fork: false,
                }),
            }),
            ..RenderContext::default()
        };
        let unsafe_out = GitRemoteWidget.render(
            &unsafe_ctx,
            &remote_inst,
            &globals,
            RenderEvalOptions::default(),
        );
        assert_eq!(unsafe_out.plain_text(), "a/b");
        assert!(
            unsafe_out
                .as_segment()
                .unwrap()
                .spans
                .iter()
                .all(|s| s.hyperlink.is_none())
        );
    }

    #[test]
    fn git_widgets_configurable_labels_and_worktree_default() {
        let globals = GlobalConfig::default();
        let working = MockScenario::Working.build_context();

        for (widget, id, label, expected) in [
            (
                &GitStatusWidget as &dyn Widget,
                widget_ids::GIT_STATUS,
                "git",
                "git feat/wave-5-widgets* +2 ~3 ?1 ↑2 ↓1 (+148 -29)",
            ),
            (
                &GitBranchWidget as &dyn Widget,
                widget_ids::GIT_BRANCH,
                "br",
                "br feat/wave-5-widgets* ↑2 ↓1",
            ),
            (
                &GitChangesWidget as &dyn Widget,
                widget_ids::GIT_CHANGES,
                "chg",
                "chg +2 ~3 ?1 (+148 -29)",
            ),
            (
                &GitWorktreeWidget as &dyn Widget,
                widget_ids::GIT_WORKTREE,
                "tree",
                "tree wt-wave5 (2)",
            ),
            (
                &GitRemoteWidget as &dyn Widget,
                widget_ids::GIT_REMOTE,
                "rem",
                "rem shyguy/agy-statusline (fork: drtwisted/agy-statusline)",
            ),
        ] {
            assert!(widget.descriptor().capabilities.supports_label);
            let inst = WidgetInstance::new(id).with_label(label);
            assert_eq!(
                widget
                    .render(&working, &inst, &globals, RenderEvalOptions::default())
                    .plain_text(),
                expected
            );
            let mut raw_inst = inst.clone();
            raw_inst.raw = Some(true);
            assert!(
                !widget
                    .render(&working, &raw_inst, &globals, RenderEvalOptions::default())
                    .plain_text()
                    .starts_with(label)
            );
        }

        let wt_inst = WidgetInstance::new(widget_ids::GIT_WORKTREE);
        assert_eq!(GitWorktreeWidget.default_label(&wt_inst), "wt");
        assert_eq!(
            GitWorktreeWidget
                .render(
                    &working,
                    &wt_inst.with_label(""),
                    &globals,
                    RenderEvalOptions::default()
                )
                .plain_text(),
            "wt-wave5 (2)"
        );
    }
}
