//! Demand-driven collector planner and VCS eligibility gating.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::config::{Config, WidgetInstance, widget_ids};
use crate::ingest::payload::StdinPayload;

/// Active CLI rendering target inspected by [`DataDemand::from_config`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderTarget {
    /// Multi-line ANSI status line output (default `agy-statusline` mode).
    StatusLine,
    /// Single-line plain-text terminal window title (`--title` mode).
    Title,
}

/// Exact set of local and Git collectors required for a render pass.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DataDemand {
    /// Requires line-1 transcript start timestamp (`B1`, e.g., `session_clock`).
    pub transcript_start: bool,
    /// Requires core Git status (`C1`, e.g., `git_status`).
    pub git_core: bool,
    /// Requires Git diff line counts (`C1` `--shortstat` sub-query).
    pub git_diff_stats: bool,
    /// Requires Git worktree topology (`C2`, e.g., `git_worktree`).
    pub git_worktree: bool,
    /// Requires Git remote/fork metadata (`C3`, e.g., `git_remote`).
    pub git_remote: bool,
    /// Requires host system RAM metrics (`D5`, e.g., `memory`).
    pub memory: bool,
    /// Requires per-session rolling subagent batch/stale state tracking (`subagents`).
    pub subagents_tracker: bool,
    /// Custom v2 collector IDs requested for this render pass.
    pub custom_collectors: BTreeSet<String>,
}

impl DataDemand {
    /// Computes collector demand by inspecting only the widgets configured for `target`.
    ///
    /// Widgets on `config.lines` are ignored when `target` is [`RenderTarget::Title`], and
    /// `config.title.widgets` is ignored when `target` is [`RenderTarget::StatusLine`].
    #[must_use]
    pub fn from_config(config: &Config, target: RenderTarget) -> Self {
        let mut demand = Self::default();

        match target {
            RenderTarget::StatusLine => {
                for line in &config.lines {
                    for widget in &line.widgets {
                        demand.record_widget(widget);
                    }
                }
            }
            RenderTarget::Title => {
                for widget in &config.title.widgets {
                    demand.record_widget(widget);
                }
            }
        }

        demand
    }

    /// Merges another [`DataDemand`] into `self`, OR-combining flags and unioning custom IDs.
    pub fn merge(&mut self, other: &Self) {
        self.transcript_start |= other.transcript_start;
        self.git_core |= other.git_core;
        self.git_diff_stats |= other.git_diff_stats;
        self.git_worktree |= other.git_worktree;
        self.git_remote |= other.git_remote;
        self.memory |= other.memory;
        self.subagents_tracker |= other.subagents_tracker;
        self.custom_collectors
            .extend(other.custom_collectors.iter().cloned());
    }

    /// Returns `true` if any Git collector (`C1`–`C3`) or diff stats sub-query is demanded.
    #[must_use]
    pub const fn needs_any_git(&self) -> bool {
        self.git_core || self.git_diff_stats || self.git_worktree || self.git_remote
    }

    /// Returns `true` when no built-in or custom collectors are demanded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.transcript_start
            && !self.needs_any_git()
            && !self.memory
            && !self.subagents_tracker
            && self.custom_collectors.is_empty()
    }

    fn record_widget(&mut self, widget: &WidgetInstance) {
        match widget.widget_type.as_str() {
            widget_ids::SESSION_CLOCK => {
                self.transcript_start = true;
            }
            widget_ids::GIT_STATUS => {
                self.git_core = true;
                if !widget_disables_diff_stats(widget) {
                    self.git_diff_stats = true;
                }
                if widget_enables_hyperlink(widget) {
                    self.git_remote = true;
                }
            }
            widget_ids::GIT_BRANCH => {
                self.git_core = true;
                if widget_enables_hyperlink(widget) {
                    self.git_remote = true;
                }
            }
            widget_ids::GIT_CHANGES => {
                self.git_core = true;
                if !widget_disables_diff_stats(widget) {
                    self.git_diff_stats = true;
                }
            }
            widget_ids::GIT_WORKTREE => {
                self.git_worktree = true;
            }
            widget_ids::GIT_REMOTE => {
                self.git_remote = true;
            }
            widget_ids::MEMORY => {
                self.memory = true;
            }
            widget_ids::SUBAGENTS => {
                self.subagents_tracker = true;
            }
            _ => {}
        }
    }
}

fn widget_disables_diff_stats(widget: &WidgetInstance) -> bool {
    widget
        .options
        .get("show_diff_stats")
        .and_then(Value::as_bool)
        == Some(false)
        || widget.options.get("diff_stats").and_then(Value::as_bool) == Some(false)
}

fn widget_enables_hyperlink(widget: &WidgetInstance) -> bool {
    widget.options.get("hyperlink").and_then(Value::as_bool) == Some(true)
}

/// Resolution of whether Git collectors are permitted for the current `stdin` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitEligibility {
    /// `stdin.vcs.type` explicitly declared `"git"`.
    ExplicitGit,
    /// `stdin.vcs.type` explicitly declared a non-Git VCS (e.g., `"jj"` or `"hg"`).
    ExplicitNonGit(String),
    /// `stdin.vcs` was absent/blank and ancestor probing found a `.git` file or directory.
    DetectedGitRoot(PathBuf),
    /// Neither `stdin.vcs` nor ancestor `.git` metadata indicated a Git repository.
    NotGit,
}

impl GitEligibility {
    /// Returns `true` when Git collectors are eligible to run.
    #[must_use]
    pub const fn is_git(&self) -> bool {
        matches!(self, Self::ExplicitGit | Self::DetectedGitRoot(_))
    }
}

/// Determines whether Git collectors are eligible to run for `payload`.
///
/// Precedence:
/// 1. `stdin.vcs.type == "git"` (case-insensitive, trimmed) -> [`GitEligibility::ExplicitGit`].
/// 2. Any other non-blank `stdin.vcs.type` -> [`GitEligibility::ExplicitNonGit`], unconditionally
///    suppressing Git collection even if `.git` exists on disk.
/// 3. When `vcs` is absent or blank, walks [`Path::ancestors`] from
///    [`StdinPayload::effective_cwd`] checking for a `.git` directory or linked-worktree file
///    without spawning subprocesses.
#[must_use]
pub fn check_git_eligibility(payload: &StdinPayload) -> GitEligibility {
    if let Some(raw_type) = payload.vcs.as_ref().and_then(|vcs| vcs.vcs_type.as_deref()) {
        let trimmed = raw_type.trim();
        if !trimmed.is_empty() {
            if trimmed.eq_ignore_ascii_case("git") {
                return GitEligibility::ExplicitGit;
            }
            return GitEligibility::ExplicitNonGit(trimmed.to_owned());
        }
    }

    let Some(cwd) = payload.effective_cwd() else {
        return GitEligibility::NotGit;
    };

    for ancestor in Path::new(cwd).ancestors() {
        if ancestor.join(".git").exists() {
            return GitEligibility::DetectedGitRoot(ancestor.to_path_buf());
        }
    }

    GitEligibility::NotGit
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use serde_json::json;

    use super::*;
    use crate::config::{LineConfig, TitleConfig};
    use crate::ingest::payload::VcsPayload;

    fn unique_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "agy-ingest-demand-{label}-{}-{nanos}",
            std::process::id()
        ))
    }

    fn widget(widget_type: &str) -> WidgetInstance {
        WidgetInstance::new(widget_type)
    }

    #[test]
    fn demand_isolates_status_line_and_title_targets() {
        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![
                    widget(widget_ids::SESSION_CLOCK),
                    widget(widget_ids::GIT_STATUS),
                    widget(widget_ids::GIT_WORKTREE),
                    widget(widget_ids::GIT_REMOTE),
                    widget(widget_ids::MEMORY),
                    widget(widget_ids::SUBAGENTS),
                ],
                ..LineConfig::default()
            }],
            title: TitleConfig {
                widgets: vec![widget(widget_ids::SESSION_INFO), widget(widget_ids::MODEL)],
                ..TitleConfig::default()
            },
            ..Config::default()
        };

        let status_demand = DataDemand::from_config(&config, RenderTarget::StatusLine);
        assert!(status_demand.transcript_start);
        assert!(status_demand.git_core);
        assert!(status_demand.git_diff_stats);
        assert!(status_demand.git_worktree);
        assert!(status_demand.git_remote);
        assert!(status_demand.memory);
        assert!(status_demand.subagents_tracker);
        assert!(status_demand.needs_any_git());
        assert!(!status_demand.is_empty());

        let title_demand = DataDemand::from_config(&config, RenderTarget::Title);
        assert_eq!(title_demand, DataDemand::default());
        assert!(!title_demand.needs_any_git());
        assert!(title_demand.is_empty());

        let subagents_only = DataDemand {
            subagents_tracker: true,
            ..DataDemand::default()
        };
        assert!(!subagents_only.is_empty());
    }

    #[test]
    fn git_status_diff_stats_respects_show_diff_stats_and_diff_stats_opt_outs() {
        for option_key in ["show_diff_stats", "diff_stats"] {
            let mut git_status = widget(widget_ids::GIT_STATUS);
            git_status
                .options
                .insert(option_key.to_owned(), json!(false));

            let config = Config {
                lines: vec![LineConfig {
                    widgets: vec![git_status],
                    ..LineConfig::default()
                }],
                ..Config::default()
            };

            let demand = DataDemand::from_config(&config, RenderTarget::StatusLine);
            assert!(demand.git_core);
            assert!(
                !demand.git_diff_stats,
                "expected {option_key}=false to suppress git_diff_stats"
            );
            assert!(demand.needs_any_git());
        }

        // Another widget on the same target requesting diff stats re-enables git_diff_stats.
        let mut opted_out = widget(widget_ids::GIT_STATUS);
        opted_out
            .options
            .insert("show_diff_stats".to_owned(), json!(false));
        let default_git_status = widget(widget_ids::GIT_STATUS);
        let config = Config {
            lines: vec![LineConfig {
                widgets: vec![opted_out, default_git_status],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let demand = DataDemand::from_config(&config, RenderTarget::StatusLine);
        assert!(demand.git_core);
        assert!(demand.git_diff_stats);
    }

    #[test]
    fn merge_combines_flags_and_unions_custom_collectors_deterministically() {
        let mut base = DataDemand {
            git_core: true,
            custom_collectors: BTreeSet::from(["b_collector".to_owned()]),
            ..DataDemand::default()
        };
        let extra = DataDemand {
            memory: true,
            git_remote: true,
            subagents_tracker: true,
            custom_collectors: BTreeSet::from(["a_collector".to_owned(), "b_collector".to_owned()]),
            ..DataDemand::default()
        };

        base.merge(&extra);
        assert!(base.git_core);
        assert!(base.git_remote);
        assert!(base.memory);
        assert!(base.subagents_tracker);
        assert!(!base.transcript_start);
        assert_eq!(
            base.custom_collectors.into_iter().collect::<Vec<_>>(),
            vec!["a_collector".to_owned(), "b_collector".to_owned()]
        );
    }

    #[test]
    fn explicit_vcs_beats_filesystem_probe() {
        let root = unique_temp_dir("explicit-non-git");
        fs::create_dir_all(root.join(".git")).unwrap();

        let jj_payload = StdinPayload {
            cwd: Some(root.to_string_lossy().into_owned()),
            vcs: Some(VcsPayload {
                vcs_type: Some("jj".to_owned()),
                ..VcsPayload::default()
            }),
            ..StdinPayload::default()
        };
        let jj_eligibility = check_git_eligibility(&jj_payload);
        assert_eq!(
            jj_eligibility,
            GitEligibility::ExplicitNonGit("jj".to_owned())
        );
        assert!(!jj_eligibility.is_git());

        let git_payload = StdinPayload {
            cwd: Some("/nonexistent/path/for/explicit/git".to_owned()),
            vcs: Some(VcsPayload {
                vcs_type: Some(" GIT ".to_owned()),
                ..VcsPayload::default()
            }),
            ..StdinPayload::default()
        };
        let git_eligibility = check_git_eligibility(&git_payload);
        assert_eq!(git_eligibility, GitEligibility::ExplicitGit);
        assert!(git_eligibility.is_git());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn omitted_vcs_probes_ancestors_for_git_dir_and_worktree_file() {
        let dir_repo = unique_temp_dir("dir-repo");
        let nested = dir_repo.join("crates/app/src");
        fs::create_dir_all(dir_repo.join(".git")).unwrap();
        fs::create_dir_all(&nested).unwrap();

        let payload_dir = StdinPayload {
            cwd: Some(nested.to_string_lossy().into_owned()),
            ..StdinPayload::default()
        };
        let dir_result = check_git_eligibility(&payload_dir);
        assert_eq!(
            dir_result,
            GitEligibility::DetectedGitRoot(dir_repo.clone())
        );
        assert!(dir_result.is_git());

        let worktree_repo = unique_temp_dir("worktree-repo");
        let worktree_nested = worktree_repo.join("sub");
        fs::create_dir_all(&worktree_nested).unwrap();
        fs::write(
            worktree_repo.join(".git"),
            "gitdir: /tmp/main/.git/worktrees/wt\n",
        )
        .unwrap();

        let payload_wt = StdinPayload {
            cwd: Some(worktree_nested.to_string_lossy().into_owned()),
            ..StdinPayload::default()
        };
        let wt_result = check_git_eligibility(&payload_wt);
        assert_eq!(
            wt_result,
            GitEligibility::DetectedGitRoot(worktree_repo.clone())
        );
        assert!(wt_result.is_git());

        let plain_dir = unique_temp_dir("plain-dir");
        fs::create_dir_all(&plain_dir).unwrap();
        let payload_plain = StdinPayload {
            cwd: Some(plain_dir.to_string_lossy().into_owned()),
            ..StdinPayload::default()
        };
        let plain_result = check_git_eligibility(&payload_plain);
        assert_eq!(plain_result, GitEligibility::NotGit);
        assert!(!plain_result.is_git());

        let _ = fs::remove_dir_all(&dir_repo);
        let _ = fs::remove_dir_all(&worktree_repo);
        let _ = fs::remove_dir_all(&plain_dir);
    }

    #[test]
    fn git_branch_git_changes_and_hyperlink_demand_rules() {
        let branch_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![widget(widget_ids::GIT_BRANCH)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let branch_demand = DataDemand::from_config(&branch_cfg, RenderTarget::StatusLine);
        assert!(branch_demand.git_core);
        assert!(!branch_demand.git_diff_stats);
        assert!(!branch_demand.git_remote);

        let mut branch_link = widget(widget_ids::GIT_BRANCH);
        branch_link
            .options
            .insert("hyperlink".to_owned(), json!(true));
        let branch_link_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![branch_link],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let branch_link_demand =
            DataDemand::from_config(&branch_link_cfg, RenderTarget::StatusLine);
        assert!(branch_link_demand.git_core);
        assert!(branch_link_demand.git_remote);

        let mut status_link = widget(widget_ids::GIT_STATUS);
        status_link
            .options
            .insert("hyperlink".to_owned(), json!(true));
        let status_link_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![status_link],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let status_link_demand =
            DataDemand::from_config(&status_link_cfg, RenderTarget::StatusLine);
        assert!(status_link_demand.git_core);
        assert!(status_link_demand.git_diff_stats);
        assert!(status_link_demand.git_remote);

        let changes_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![widget(widget_ids::GIT_CHANGES)],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let changes_demand = DataDemand::from_config(&changes_cfg, RenderTarget::StatusLine);
        assert!(changes_demand.git_core);
        assert!(changes_demand.git_diff_stats);
        assert!(!changes_demand.git_remote);

        let mut changes_no_diff = widget(widget_ids::GIT_CHANGES);
        changes_no_diff
            .options
            .insert("show_diff_stats".to_owned(), json!(false));
        let changes_no_diff_cfg = Config {
            lines: vec![LineConfig {
                widgets: vec![changes_no_diff],
                ..LineConfig::default()
            }],
            ..Config::default()
        };
        let changes_no_diff_demand =
            DataDemand::from_config(&changes_no_diff_cfg, RenderTarget::StatusLine);
        assert!(changes_no_diff_demand.git_core);
        assert!(!changes_no_diff_demand.git_diff_stats);
    }
}
