//! Centralized `E7` conditional hiding evaluation across all seven `HideCondition` variants.

use crate::config::HideCondition;
use crate::ingest::{GitEligibility, RenderContext, check_git_eligibility};
use crate::widgets::contract::RenderEvalOptions;

/// Runtime signals supplied by a widget and [`RenderContext`] for `E7` hide evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct HideSignals {
    /// Widget metric equals zero (`HideCondition::Zero`).
    pub is_zero: bool,
    /// Workspace is not inside a Git/VCS repository (`HideCondition::NoVcs`).
    pub no_vcs: bool,
    /// Backing telemetry/collector data is unavailable (`HideCondition::NoData`).
    pub no_data: bool,
    /// Rendered primary value is empty (`HideCondition::Empty`).
    pub is_empty: bool,
    /// Value matches its nominal/default state (`HideCondition::DefaultValue`).
    pub is_default_value: bool,
    /// Agent is currently idle (`HideCondition::Idle`).
    pub is_idle: bool,
}

impl HideSignals {
    /// Derives shared `no_vcs` and `is_idle` signals from `ctx`.
    #[must_use]
    pub fn from_context(ctx: &RenderContext) -> Self {
        let eligibility = check_git_eligibility(&ctx.payload);
        let has_git_snapshot = ctx.git.as_ref().is_some_and(|git| {
            git.core.is_some() || git.worktree.is_some() || git.remote.is_some()
        });

        let no_vcs = match eligibility {
            GitEligibility::ExplicitNonGit(_) => true,
            GitEligibility::ExplicitGit | GitEligibility::DetectedGitRoot(_) => false,
            GitEligibility::NotGit => !has_git_snapshot,
        };

        let is_idle = ctx
            .payload
            .agent_state
            .as_deref()
            .is_some_and(|state| state.trim().eq_ignore_ascii_case("IDLE"))
            && ctx.payload.tool_confirmation_pending != Some(true);

        Self {
            no_vcs,
            is_idle,
            ..Self::default()
        }
    }
}

/// Evaluates all configured `E7` [`HideCondition`] entries against `signals` and `eval`.
///
/// Returns `true` if any condition in `conditions` is satisfied.
#[must_use]
pub fn should_hide(
    conditions: &[HideCondition],
    signals: HideSignals,
    eval: RenderEvalOptions,
) -> bool {
    conditions.iter().any(|condition| match condition {
        HideCondition::Zero => signals.is_zero,
        HideCondition::NoVcs => signals.no_vcs,
        HideCondition::NoData => signals.no_data,
        HideCondition::Empty => signals.is_empty,
        HideCondition::DefaultValue => signals.is_default_value,
        HideCondition::Idle => signals.is_idle,
        HideCondition::MergeTargetHidden => eval.merge_target_hidden,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::{GitCoreInfo, GitInfo, PayloadDecodeStatus, StdinPayload, VcsPayload};

    #[test]
    fn should_hide_evaluates_every_hide_condition_variant() {
        let cases = [
            (
                HideCondition::Zero,
                HideSignals {
                    is_zero: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::NoVcs,
                HideSignals {
                    no_vcs: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::NoData,
                HideSignals {
                    no_data: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::Empty,
                HideSignals {
                    is_empty: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::DefaultValue,
                HideSignals {
                    is_default_value: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::Idle,
                HideSignals {
                    is_idle: true,
                    ..HideSignals::default()
                },
                RenderEvalOptions::default(),
            ),
            (
                HideCondition::MergeTargetHidden,
                HideSignals::default(),
                RenderEvalOptions {
                    merge_target_hidden: true,
                    ..RenderEvalOptions::default()
                },
            ),
        ];

        for (matching_cond, signals, eval) in cases {
            assert!(
                should_hide(&[matching_cond], signals, eval),
                "expected {matching_cond:?} to hide"
            );
            assert!(
                !should_hide(
                    &[matching_cond],
                    HideSignals::default(),
                    RenderEvalOptions::default()
                ),
                "expected {matching_cond:?} not to hide when signals are clear"
            );
        }

        // Combined conditions hide if any single condition matches.
        assert!(should_hide(
            &[HideCondition::NoData, HideCondition::Zero],
            HideSignals {
                is_zero: true,
                ..HideSignals::default()
            },
            RenderEvalOptions::default()
        ));
        assert!(!should_hide(
            &[],
            HideSignals {
                is_zero: true,
                no_vcs: true,
                no_data: true,
                is_empty: true,
                is_default_value: true,
                is_idle: true,
            },
            RenderEvalOptions {
                merge_target_hidden: true,
                ..RenderEvalOptions::default()
            }
        ));
    }

    #[test]
    fn hide_signals_from_context_respects_vcs_and_idle_states() {
        let mut ctx = RenderContext::new(
            StdinPayload {
                agent_state: Some("IDLE".to_owned()),
                vcs: Some(VcsPayload {
                    vcs_type: Some("jj".to_owned()),
                    ..VcsPayload::default()
                }),
                ..StdinPayload::default()
            },
            PayloadDecodeStatus::Valid,
            1_700_000_000_000,
        );
        let signals = HideSignals::from_context(&ctx);
        assert!(signals.no_vcs);
        assert!(signals.is_idle);

        // Synthetic Git snapshot clears no_vcs when vcs is omitted.
        ctx.payload.vcs = None;
        ctx.payload.tool_confirmation_pending = Some(true);
        ctx.git = Some(GitInfo {
            core: Some(GitCoreInfo::default()),
            ..GitInfo::default()
        });
        let updated = HideSignals::from_context(&ctx);
        assert!(!updated.no_vcs);
        assert!(!updated.is_idle);
    }
}
