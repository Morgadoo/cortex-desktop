//! The Decisor's log (`chat/decisor-log.json`, sealed when encryption at rest is on): every
//! decision, any later confirmation or correction, and the calibration fitted from them
//! (report 05 §4.5 principle c). It stays on this computer and is never sent anywhere.
//!
//! The state a decision was about is kept only as a SHA-256, never as text: the log must not
//! become a second copy of the user's messages. The newest `LIMIT` decisions are kept.
//!
//! Not to be confused with a project's "registo de decisões" (VISAO-CANONICA), which records
//! what a chat decided; this records what the Decisor chose.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::calibration::{self, Calibration, Labelled};
use super::{Decision, State, Tier};
use crate::chat::error::ChatError;
use crate::support::settings_file::SettingsFile;

/// The format version this code writes.
const VERSION: u32 = 1;
/// Decisions kept; older ones are dropped.
const LIMIT: usize = 5_000;

const FILE: SettingsFile<DecisorLog> = SettingsFile::sealed("chat/decisor-log.json");

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct DecisorLog {
    pub v: u32,
    pub entries: Vec<Entry>,
    pub calibration: Calibration,
}

/// One decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Entry {
    pub id: String,
    pub at: DateTime<Utc>,
    pub question: String,
    pub options: Vec<String>,
    pub tier: Tier,
    /// The tier's probabilities before calibration: what a refit learns from.
    pub raw: Vec<f64>,
    pub probabilities: Vec<f64>,
    pub chosen: String,
    pub confident: bool,
    pub may_act: bool,
    pub reason: String,
    /// Hex SHA-256 of the state's text.
    pub state_sha256: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<Label>,
}

/// What the user said the right option was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Label {
    pub option: String,
    pub kind: LabelKind,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LabelKind {
    /// The user kept the Decisor's choice.
    Confirmed,
    /// The user picked another option.
    Corrected,
}

fn change<T>(
    config_dir: &Path,
    f: impl FnOnce(&mut DecisorLog) -> Result<T, ChatError>,
) -> Result<T, ChatError> {
    let _one_writer = cortex_store::file_lock::hold(&FILE.path(config_dir));
    let mut log = FILE.try_load(config_dir).map_err(ChatError::internal)?;
    let out = f(&mut log)?;
    log.v = VERSION;
    FILE.save(config_dir, &log).map_err(ChatError::internal)?;
    Ok(out)
}

/// The whole log; empty when there is none or it cannot be read.
pub(crate) fn load(config_dir: &Path) -> DecisorLog {
    FILE.load(config_dir)
}

/// The calibration the next decisions use.
pub(crate) fn calibration(config_dir: &Path) -> Calibration {
    load(config_dir).calibration
}

/// Adds a decision; returns its id. Failing to record never fails the decision: it is logged
/// in the app's log instead.
pub(crate) fn record(config_dir: &Path, state: &State, decision: &Decision) -> Option<String> {
    let entry = Entry {
        id: uuid::Uuid::new_v4().to_string(),
        at: Utc::now(),
        question: decision.question.clone(),
        options: decision.options.clone(),
        tier: decision.tier,
        raw: decision.raw.clone(),
        probabilities: decision.probabilities.clone(),
        chosen: decision.chosen_name().to_string(),
        confident: decision.confident,
        may_act: decision.may_act,
        reason: decision.reason.clone(),
        state_sha256: crate::chat::page_reads::sha256_hex(&state.text),
        label: None,
    };
    let id = entry.id.clone();
    let result = change(config_dir, |log| {
        log.entries.push(entry);
        let over = log.entries.len().saturating_sub(LIMIT);
        log.entries.drain(..over);
        Ok(())
    });
    match result {
        Ok(()) => Some(id),
        Err(e) => {
            ::log::warn!("could not add to the Decisor's log: {e}");
            None
        }
    }
}

/// Stores the user's verdict on decision `id`: `option` is the right one. Confirmed when it
/// is the one chosen, corrected otherwise.
pub(crate) fn label(config_dir: &Path, id: &str, option: &str) -> Result<LabelKind, ChatError> {
    change(config_dir, |log| {
        let entry = log
            .entries
            .iter_mut()
            .find(|e| e.id == id)
            .ok_or_else(|| ChatError::Invalid(format!("No decision `{id}` in the log.")))?;
        if !entry.options.iter().any(|o| o == option) {
            return Err(ChatError::Invalid(format!(
                "`{option}` is not an option of `{}`.",
                entry.question
            )));
        }
        let kind = if entry.chosen == option {
            LabelKind::Confirmed
        } else {
            LabelKind::Corrected
        };
        entry.label = Some(Label {
            option: option.to_string(),
            kind,
            at: Utc::now(),
        });
        Ok(kind)
    })
}

/// Fits the calibration again from every labelled decision and saves it for the next ones.
pub(crate) fn refit(config_dir: &Path) -> Result<Calibration, ChatError> {
    change(config_dir, |log| {
        let labelled: Vec<Labelled> = log
            .entries
            .iter()
            .filter_map(|e| {
                let label = e.label.as_ref()?;
                Some(Labelled {
                    tier: e.tier,
                    question: e.question.clone(),
                    options: e.options.clone(),
                    raw: e.raw.clone(),
                    label: e.options.iter().position(|o| *o == label.option)?,
                })
            })
            .collect();
        log.calibration = calibration::fit(&labelled);
        Ok(log.calibration.clone())
    })
}
