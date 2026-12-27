//! Per-session rolling subagent batch and stale count state machine.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ingest::payload::{StdinPayload, SubagentPayload};

/// Disk cache collector identifier for per-session rolling subagent tracking.
pub const COLLECTOR_ID_SUBAGENTS_TRACKER: &str = "subagents_tracker";

/// Point-in-time rolling subagent counts attached to [`crate::ingest::RenderContext`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SubagentsTrackerSnapshot {
    /// Number of currently active subagents in the latest payload.
    pub active: usize,
    /// High-water total of subagents in the active batch (`0` when no subagents are active).
    pub total: usize,
    /// Cumulative count of completed subagents folded from finished batches in this session.
    pub stale: usize,
}

/// Persistent per-session state stored in `DiskCache` for rolling subagent tracking.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SubagentsTrackerState {
    /// High-water count for the currently open batch (`0` between batches).
    pub batch_total: usize,
    /// Normalized non-blank IDs observed during the currently open batch.
    pub batch_ids: BTreeSet<String>,
    /// Normalized non-blank IDs already folded into `stale` across completed batches.
    pub archived_ids: BTreeSet<String>,
    /// Cumulative count of archived subagents from completed batches.
    pub stale: usize,
}

/// Returns `true` when `sub` is actively running (state is missing/blank or not a terminal state).
///
/// Terminal states are `IDLE`, `DONE`, `COMPLETED`, `STOPPED`, and `FINISHED` (case-insensitive,
/// after stripping ASCII control characters and trimming whitespace).
#[must_use]
pub fn is_subagent_active(sub: &SubagentPayload) -> bool {
    clean_non_blank(sub.state.as_deref()).is_none_or(|state| {
        !matches!(
            state.to_ascii_uppercase().as_str(),
            "IDLE" | "DONE" | "COMPLETED" | "STOPPED" | "FINISHED"
        )
    })
}

/// Resolves the disk cache scope key for subagent tracking (`conversation_id`, then `session_id`).
#[must_use]
pub fn resolve_subagents_scope_key(payload: &StdinPayload) -> Option<&str> {
    non_blank_trimmed(payload.conversation_id.as_deref())
        .or_else(|| non_blank_trimmed(payload.session_id.as_deref()))
}

/// Computes single-payload stateless counts when no session/conversation scope key is present.
#[must_use]
pub fn stateless_subagents_snapshot(payload: &[SubagentPayload]) -> SubagentsTrackerSnapshot {
    let active = payload.iter().filter(|sub| is_subagent_active(sub)).count();
    SubagentsTrackerSnapshot {
        active,
        total: payload.len(),
        stale: 0,
    }
}

/// Advances the rolling subagent tracker state from `prev` and the latest `payload` slice.
///
/// - While `active > 0`, unique batch IDs and payload counts raise `batch_total` without
///   re-counting previously archived inactive entries that linger in `payload`.
/// - When `active == 0`, any open `batch_total` folds into `stale`, `batch_ids` move into
///   `archived_ids`, and `batch_total` resets to `0`.
/// - Repeated `active == 0` ticks with empty payloads or already-archived IDs are idempotent.
#[must_use]
pub fn advance_subagents_tracker(
    prev: Option<SubagentsTrackerState>,
    payload: &[SubagentPayload],
) -> (SubagentsTrackerState, SubagentsTrackerSnapshot) {
    let is_first_observation = prev.is_none();
    let mut state = prev.unwrap_or_default();

    let active = payload.iter().filter(|sub| is_subagent_active(sub)).count();

    if active > 0 {
        let mut batch_payload_count = 0_usize;

        for sub in payload {
            let sub_active = is_subagent_active(sub);
            let norm_id = clean_non_blank(sub.id.as_deref());

            if !sub_active
                && let Some(ref id) = norm_id
                && state.archived_ids.contains(id)
            {
                // Lingering terminal entry from an already-folded batch must not inflate this batch.
                continue;
            }

            if let Some(id) = norm_id {
                state.archived_ids.remove(&id);
                state.batch_ids.insert(id);
            }
            batch_payload_count += 1;
        }

        state.batch_total = state
            .batch_total
            .max(state.batch_ids.len())
            .max(batch_payload_count);

        let snapshot = SubagentsTrackerSnapshot {
            active,
            total: state.batch_total,
            stale: state.stale,
        };
        return (state, snapshot);
    }

    if state.batch_total > 0 {
        for sub in payload {
            if let Some(id) = clean_non_blank(sub.id.as_deref())
                && !state.archived_ids.contains(&id)
            {
                state.batch_ids.insert(id);
            }
        }

        let folded_total = state.batch_total.max(state.batch_ids.len());
        state.stale = state.stale.saturating_add(folded_total);
        state
            .archived_ids
            .extend(std::mem::take(&mut state.batch_ids));
        state.batch_total = 0;
    } else {
        let mut unseen_completed = 0_usize;
        for sub in payload {
            match clean_non_blank(sub.id.as_deref()) {
                Some(id) => {
                    if state.archived_ids.insert(id) {
                        unseen_completed += 1;
                    }
                }
                None if is_first_observation => {
                    unseen_completed += 1;
                }
                None => {}
            }
        }
        state.stale = state.stale.saturating_add(unseen_completed);
    }

    let snapshot = SubagentsTrackerSnapshot {
        active: 0,
        total: 0,
        stale: state.stale,
    };
    (state, snapshot)
}

fn clean_non_blank(raw: Option<&str>) -> Option<String> {
    let text = raw?;
    let cleaned: String = text.chars().filter(|ch| !ch.is_ascii_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn non_blank_trimmed(raw: Option<&str>) -> Option<&str> {
    raw.map(str::trim).filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(id: Option<&str>, state: Option<&str>) -> SubagentPayload {
        SubagentPayload {
            id: id.map(str::to_owned),
            role: None,
            state: state.map(str::to_owned),
            ..SubagentPayload::default()
        }
    }

    #[test]
    fn is_subagent_active_recognizes_terminal_and_active_states() {
        for terminal in [
            "IDLE",
            "idle",
            "DONE",
            "done",
            "COMPLETED",
            "completed",
            "STOPPED",
            "stopped",
            "FINISHED",
            "finished",
            "  Done\x1b ",
        ] {
            assert!(
                !is_subagent_active(&sub(Some("s1"), Some(terminal))),
                "expected {terminal:?} to be inactive"
            );
        }

        for active in ["WORKING", "RUNNING", "THINKING", "TOOL_USE", ""] {
            assert!(
                is_subagent_active(&sub(Some("s1"), Some(active))),
                "expected {active:?} to be active"
            );
        }
        assert!(is_subagent_active(&sub(Some("s1"), None)));
    }

    #[test]
    fn multi_batch_transition_folds_totals_and_ignores_lingering_archived_entries() {
        let (state, snap) = advance_subagents_tracker(
            None,
            &[
                sub(Some("sub-1"), Some("WORKING")),
                sub(Some("sub-2"), Some("RUNNING")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 2,
                total: 2,
                stale: 0,
            }
        );

        let (state, snap) =
            advance_subagents_tracker(Some(state), &[sub(Some("sub-1"), Some("WORKING"))]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 1,
                total: 2,
                stale: 0,
            }
        );

        let (state, snap) = advance_subagents_tracker(
            Some(state),
            &[
                sub(Some("sub-1"), Some("WORKING")),
                sub(Some("sub-3"), Some("TOOL_USE")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 2,
                total: 3,
                stale: 0,
            }
        );

        // Zero active folds batch_total (3) into stale.
        let (state, snap) = advance_subagents_tracker(Some(state), &[]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 3,
            }
        );

        // Repeated zero-active ticks with empty or lingering DONE entries from archived batch stay idempotent.
        let (state, snap) = advance_subagents_tracker(
            Some(state),
            &[
                sub(Some("sub-1"), Some("DONE")),
                sub(Some("sub-2"), Some("IDLE")),
                sub(Some("sub-3"), Some("FINISHED")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 3,
            }
        );

        // New batch starts with sub-4 while lingering DONE sub-1..sub-3 remain in payload.
        let (state, snap) = advance_subagents_tracker(
            Some(state),
            &[
                sub(Some("sub-1"), Some("DONE")),
                sub(Some("sub-4"), Some("WORKING")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 1,
                total: 1,
                stale: 3,
            }
        );

        let (state, snap) =
            advance_subagents_tracker(Some(state), &[sub(Some("sub-4"), Some("COMPLETED"))]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 4,
            }
        );
        assert_eq!(state.batch_total, 0);
        assert!(state.batch_ids.is_empty());
    }

    #[test]
    fn idless_high_water_fallback_and_initial_zero_active_observations_are_idempotent() {
        // ID-less active batch tracks high-water payload count and folds once at zero active.
        let (state, snap) = advance_subagents_tracker(
            None,
            &[
                sub(None, Some("WORKING")),
                sub(None, Some("WORKING")),
                sub(None, Some("DONE")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 2,
                total: 3,
                stale: 0,
            }
        );

        let (state, snap) = advance_subagents_tracker(Some(state), &[sub(None, Some("WORKING"))]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 1,
                total: 3,
                stale: 0,
            }
        );

        let (state, snap) = advance_subagents_tracker(Some(state), &[sub(None, Some("DONE"))]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 3,
            }
        );

        // Repeated zero-active tick with lingering ID-less DONE does not double-count.
        let (_, snap) = advance_subagents_tracker(Some(state), &[sub(None, Some("DONE"))]);
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 3,
            }
        );

        // Brand-new session starting directly with 2 already-DONE entries counts them once.
        let (state, snap) = advance_subagents_tracker(
            None,
            &[
                sub(Some("old-1"), Some("DONE")),
                sub(Some("old-2"), Some("IDLE")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 2,
            }
        );

        let (_, snap) = advance_subagents_tracker(
            Some(state),
            &[
                sub(Some("old-1"), Some("DONE")),
                sub(Some("old-2"), Some("IDLE")),
            ],
        );
        assert_eq!(
            snap,
            SubagentsTrackerSnapshot {
                active: 0,
                total: 0,
                stale: 2,
            }
        );
    }

    #[test]
    fn scope_key_and_state_serialization_round_trip() {
        let payload = StdinPayload {
            conversation_id: Some("  ".to_owned()),
            session_id: Some(" sess-42 ".to_owned()),
            ..StdinPayload::default()
        };
        assert_eq!(resolve_subagents_scope_key(&payload), Some("sess-42"));

        let conv_payload = StdinPayload {
            conversation_id: Some(" conv-99 ".to_owned()),
            session_id: Some("sess-42".to_owned()),
            ..StdinPayload::default()
        };
        assert_eq!(resolve_subagents_scope_key(&conv_payload), Some("conv-99"));

        let state = SubagentsTrackerState {
            batch_total: 2,
            batch_ids: BTreeSet::from(["a".to_owned(), "b".to_owned()]),
            archived_ids: BTreeSet::from(["z".to_owned()]),
            stale: 1,
        };
        let decoded: SubagentsTrackerState =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert_eq!(decoded, state);
    }
}
