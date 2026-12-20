//! Learning on its own, off until turned on in Settings → Knowledge:
//! - **Nightly evaluations**: run the user's suites and report score drops.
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

pub(in crate::chat) fn settings(
    dir: &std::path::Path,
    change: Option<Learning>,
) -> Result<Learning, crate::chat::error::ChatError> {
    #[cfg(not(feature = "self-improvement"))]
    {
        let _ = change;
        let ui_text = crate::chat::ui_language::shown_text(dir);
        let message = ui_text("This build does not include self-improvement.");
        Err(crate::chat::error::ChatError::Invalid(message))
    }
    #[cfg(feature = "self-improvement")]
    {
        let mut current = load(dir);
        if let Some(next) = change {
            // Only the scheduler owns the timestamps. The window may have been open all night.
            current.review_knowledge = next.review_knowledge;
            current.skills_from_work = next.skills_from_work;
            current.nightly_evals = next.nightly_evals;
            save(dir, &current)?;
        }
        Ok(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_learning_settings_survive_a_switch_change() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let file =
            crate::support::settings_file::SettingsFile::<Learning>::sealed("chat/learning.json");
        let saved = Learning {
            review_knowledge: true,
            skills_from_work: true,
            nightly_evals: true,
            last_review: Some(Utc::now()),
            last_evals: Some(Utc::now()),
        };
        file.save(d, &saved).unwrap();
        let read = settings(d, None);
        let write = settings(d, Some(Learning::default()));
        if cfg!(feature = "self-improvement") {
            assert_eq!(read.unwrap(), saved);
            let expected = Learning {
                last_review: saved.last_review,
                last_evals: saved.last_evals,
                ..Learning::default()
            };
            assert_eq!(write.unwrap(), expected);
            assert_eq!(file.load(d), expected);
        } else {
            assert!(read.is_err() && write.is_err());
            assert_eq!(file.load(d), saved);
        }
    }
}
