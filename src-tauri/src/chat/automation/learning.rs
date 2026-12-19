//! Learning on its own, both off until turned on in Settings → Knowledge:
//!
//! - **Knowledge review** (LobeHub's memory agent): once a week, a background run reviews what
//!   is remembered with the `sanitize-my-knowledge` skill and leaves its proposals in an unread
//!   chat. Nothing changes until the user answers there.
//! - **Skills from work** (OpenBot): after an agent finishes a turn that took several tool
//!   steps, a short reflection asks whether it followed a procedure worth reusing. If so, the
//!   procedure is saved as a skill, turned off, and the user is told, to review and turn on.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[cfg(feature = "self-improvement")]
mod enabled;
#[cfg(feature = "self-improvement")]
pub(crate) use enabled::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Learning {
    pub review_knowledge: bool,
    pub skills_from_work: bool,
    pub last_review: Option<DateTime<Utc>>,
    /// Run the user's eval suites once a day and say when a score drops. Off by default: every
    /// case costs model calls.
    pub nightly_evals: bool,
    pub last_evals: Option<DateTime<Utc>>,
}
