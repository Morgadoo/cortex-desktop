//! The records of a task's pull request and merge, and what the PR dialogs show: kept with the
//! code task on disk and sent to the page as they are.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::super::{Check, CodeTask};

/// The forge whose CLI opened a task's PR.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Forge {
    Github,
    Gitlab,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PrState {
    Open,
    Draft,
    Merged,
    Closed,
}

/// A PR's checks taken together.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum CiState {
    /// No check reported (yet).
    None,
    Running,
    Passing,
    Failing,
}

/// A task's PR as the forge last reported it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskPr {
    pub forge: Forge,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub number: u64,
    pub url: String,
    pub title: String,
    pub state: PrState,
    pub checks: Vec<Check>,
    pub ci: CiState,
    /// The PR's head commit: merging the PR merges this and what is before it.
    pub head: Option<String>,
    pub checked_at: DateTime<Utc>,
}

/// How a task's branch got merged.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MergeVia {
    /// Its PR, merged from the app or on the forge.
    Forge,
    /// Into the default branch on this computer, from the app.
    Local,
    /// Found in the default branch, including legacy startup records.
    #[serde(alias = "outside")]
    Elsewhere,
}

/// That a task's branch is merged, and what is known merged: cleanup deletes nothing beyond it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Merged {
    pub at: DateTime<Utc>,
    pub via: MergeVia,
    /// A commit whose history holds all that was merged (a squash merge's is the PR's head).
    pub commit: String,
    /// The branch it went into.
    pub into: String,
    /// The commit on `into` that holds the merge, when the app made it on this computer.
    #[serde(default)]
    pub result: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum MergeMethod {
    /// A merge commit.
    Merge,
    Squash,
    Rebase,
}

/// Which way a task's PR can go.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum PrRoute {
    /// A forge CLI is installed that can open it.
    Forge,
    /// A remote but no CLI: push, then finish on the host's page.
    Browser,
    /// No remote: no PR, a local merge instead.
    Local,
}

/// What "Abrir PR" shows before anything is sent.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PrDraft {
    pub title: String,
    pub body: String,
    pub branch: String,
    /// The branch the PR goes into.
    pub base: String,
    pub route: PrRoute,
    /// `origin`'s address, without credentials.
    pub remote: Option<String>,
    /// Commits on the branch since its base.
    pub commits: u32,
    /// Files with uncommitted changes, which the PR leaves out.
    pub uncommitted: u32,
    /// Commits the remote does not have yet.
    pub unpushed: u32,
}

/// What opening a PR did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Opened {
    /// The task; its `pr` is set when a CLI opened the PR.
    pub task: CodeTask,
    /// Where to see it, or the host's page to finish it.
    pub url: Option<String>,
    /// Why no CLI opened it, when one was tried.
    pub note: Option<String>,
}

/// A failing check, for "Corrigir CI".
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FailedCheck {
    pub name: String,
    pub url: String,
    /// The end of its log, when the forge gives it.
    pub log: Option<String>,
}

/// The failing checks of a task's PR.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct CiFailures {
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub number: u64,
    pub url: String,
    pub checks: Vec<FailedCheck>,
}
