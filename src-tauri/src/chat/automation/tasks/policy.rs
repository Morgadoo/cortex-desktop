//! How a task's runs behave beyond their schedule (R6.19): what happens to a run missed while
//! the computer was off or asleep, what a run does when it needs approval, how long it waits for
//! an answer, and whether it keeps the computer awake. Every option has a default; the task
//! editor shows them only with advanced options on.

use serde::{Deserialize, Serialize};

/// How late a due run may be found before it counts as missed. The scheduler wakes every 30
/// seconds and first 5 seconds after launch, so anything later means the app was closed or the
/// computer asleep at the time.
pub(in crate::chat::automation) const MISSED_AFTER: chrono::Duration =
    chrono::Duration::minutes(15);

/// What a task does about a run its computer missed. Whatever it says, at most one run starts
/// however many times were missed: the next run is always computed from now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum MissedRuns {
    /// Run once, however long ago it was missed.
    Once,
    /// Do not run; wait for the next time.
    Skip,
    /// Run once if it was missed by less than `hours` (the default, 24).
    #[serde(rename_all = "camelCase")]
    Within { hours: u32 },
}

impl Default for MissedRuns {
    fn default() -> Self {
        Self::Within { hours: 24 }
    }
}

impl MissedRuns {
    /// Whether a run found `late` after its time still runs.
    pub(in crate::chat::automation) fn recovers(self, late: chrono::Duration) -> bool {
        late <= MISSED_AFTER
            || match self {
                Self::Once => true,
                Self::Skip => false,
                Self::Within { hours } => late < chrono::Duration::hours(i64::from(hours)),
            }
    }
}

/// What a run does when a call needs the person's approval.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum OnApproval {
    /// Pause, notify, and wait for an answer on the card (the default).
    #[default]
    Pause,
    /// Refuse the call and go on, as scheduled runs did before R6.19.
    Refuse,
}

/// A task's run options. Absent from an older `tasks.json`, they take their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub struct RunPolicy {
    pub missed: MissedRuns,
    pub on_approval: OnApproval,
    /// How long a paused run waits for an answer before it ends as timed out (1 to 168 hours).
    pub wait_hours: u32,
    /// Hold a sleep inhibitor while a run works (not while it is paused).
    pub keep_awake: bool,
}

impl Default for RunPolicy {
    fn default() -> Self {
        Self {
            missed: MissedRuns::default(),
            on_approval: OnApproval::default(),
            wait_hours: 24,
            keep_awake: false,
        }
    }
}

impl RunPolicy {
    /// How long a paused run waits, the stored hours kept within 1 hour and a week.
    pub(in crate::chat) fn wait(&self) -> std::time::Duration {
        std::time::Duration::from_secs(u64::from(self.wait_hours.clamp(1, 168)) * 3600)
    }
}
