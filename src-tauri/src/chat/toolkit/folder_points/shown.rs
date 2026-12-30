//! What going back would do and did, as the window shows it.

use std::path::Path;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::back::Done;
use super::place::Place;
use super::plan::{Doubt, Line, Plan};
use super::record::{Made, Record};
use super::state::seen;

/// A point to go back to, as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderPoint {
    pub n: u32,
    pub at: DateTime<Utc>,
    /// Which request of the chat it was made before, from 1; `None` before going back.
    pub request: Option<u32>,
    /// How many files, links and folders changed since, until the next point.
    pub paths: usize,
    /// What the earlier contents of those files take, each counted whole.
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
    /// Commands ran without a picture of the folder: what they did cannot be put back.
    pub unseen: bool,
}

/// All the points kept on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderPointsTotal {
    pub points: usize,
    #[cfg_attr(feature = "typescript", ts(type = "number"))]
    pub bytes: u64,
}

/// What going back would do.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderPlan {
    pub lines: Vec<FolderLine>,
    /// A copy that is needed is missing or cut short, so nothing can be put back.
    pub damaged: bool,
    /// Commands ran without a picture of the folder: what they did is not among the lines.
    pub unseen: bool,
    /// Folders that were too big to save.
    pub left_out: Vec<String>,
    /// Sockets, pipes and devices, which are never saved.
    pub not_files: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderLine {
    /// Names the path to the app again; a name that is not text looks strange in it.
    pub path: Place,
    pub change: FolderChange,
    /// The name that the file has now, or gets, when it was only renamed.
    pub other_name: Option<String>,
    /// Why it is not picked by itself.
    pub doubt: Option<FolderDoubt>,
    /// What is at the path now, to be given back with a pick.
    pub seen: String,
}

/// A path that the person picked, as it was in the plan they saw.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderPick {
    pub path: Place,
    pub seen: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderChange {
    /// Gets its earlier contents.
    Restored,
    /// Is there again.
    Returned,
    /// Was made since, and is removed.
    Removed,
    /// The file that is at `other_name` gets this name back.
    Renamed,
    /// The file that is here goes back to `other_name`.
    MovedAway,
    /// Its earlier contents were not kept.
    Lost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderDoubt {
    /// The person changed it since, or another program.
    Changed,
    /// Another chat changed it too.
    OtherChat { chat: String },
    /// The app closed before it was known what the request left.
    NotKnown,
}

/// What going back did.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct WentBack {
    pub paths: usize,
    /// What stayed as it was.
    pub not_done: Vec<String>,
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

impl From<&Record> for FolderPoint {
    fn from(record: &Record) -> Self {
        let found = record.changes.values().filter_map(|c| c.found.as_ref());
        let kept = found.filter(|state| state.is_kept());
        Self {
            n: record.n,
            at: record.head.at,
            request: match record.head.made {
                Made::Request { turn } => Some(turn),
                Made::Back { .. } => None,
            },
            paths: record.changes.len(),
            bytes: kept.map(|state| state.marks().size).sum(),
            unseen: record.covers.unseen,
        }
    }
}

impl From<Plan> for FolderPlan {
    fn from(plan: Plan) -> Self {
        let texts = |places: std::collections::BTreeSet<Place>| {
            places.iter().map(|place| text(&place.0)).collect()
        };
        Self {
            lines: plan.lines.into_iter().map(FolderLine::from).collect(),
            damaged: plan.damaged,
            unseen: plan.unseen,
            left_out: texts(plan.left_out),
            not_files: texts(plan.not_files),
        }
    }
}

impl From<Line> for FolderLine {
    fn from(line: Line) -> Self {
        let (change, other) = match (&line.from, &line.goes_to) {
            _ if line.lost => (FolderChange::Lost, None),
            (Some(from), _) => (FolderChange::Renamed, Some(from)),
            (None, Some(to)) if line.target.is_none() => (FolderChange::MovedAway, Some(to)),
            _ if line.target.is_none() => (FolderChange::Removed, None),
            _ if line.now.is_some() => (FolderChange::Restored, None),
            _ => (FolderChange::Returned, None),
        };
        Self {
            seen: seen(line.now.as_ref()),
            change,
            other_name: other.map(|place| text(&place.0)),
            doubt: line.doubt.map(|doubt| match doubt {
                Doubt::Changed => FolderDoubt::Changed,
                Doubt::OtherChat(chat) => FolderDoubt::OtherChat { chat },
                Doubt::NotKnown => FolderDoubt::NotKnown,
            }),
            path: line.place,
        }
    }
}

impl From<Done> for WentBack {
    fn from(done: Done) -> Self {
        Self {
            paths: done.paths,
            not_done: done
                .not_done
                .iter()
                .map(|(place, why)| format!("{}: {why}", text(&place.0)))
                .collect(),
        }
    }
}
