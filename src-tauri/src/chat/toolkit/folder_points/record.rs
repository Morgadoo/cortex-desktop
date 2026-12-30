//! What one request changed: for each path, what it found and what it left.
//!
//! A record is written in steps while the request runs, each one a file of its own, so that a
//! step costs what it adds and one that was cut short takes nothing from the ones before it. When
//! the request ends they become one.

use std::collections::btree_map::{BTreeMap, Entry};
use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::moments::moment;
use super::objects::{publish, Existing};
use super::place::Place;
use super::state::{alike, State};
use crate::chat::at_rest;

/// What a path was; `None` where nothing was there.
pub(super) type States = BTreeMap<Place, Option<State>>;

/// Why a record exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub(super) enum Made {
    /// A request of the person's: which one of its chat's, from 1.
    Request { turn: u32 },
    /// The person went back to before a record.
    Back { before: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Head {
    pub at: DateTime<Utc>,
    pub chat: String,
    pub made: Made,
}

/// How much of the folder a record knows about.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Covers {
    /// A picture of the whole folder was taken before the first command.
    pub whole: bool,
    /// A command ran without one, so what it changed is not known.
    pub unseen: bool,
    /// Folders the picture left out.
    pub left_out: Vec<Place>,
    /// Sockets, pipes and devices.
    pub not_files: Vec<Place>,
}

/// One file of a record.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Step {
    #[serde(skip_serializing_if = "Option::is_none")]
    head: Option<Head>,
    #[serde(skip_serializing_if = "Option::is_none")]
    covers: Option<Covers>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    found: States,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    left: States,
    #[serde(skip_serializing_if = "Option::is_none")]
    ended: Option<DateTime<Utc>>,
}

/// What happened to one path.
#[derive(Debug, Clone)]
pub(super) struct Change {
    pub found: Option<State>,
    pub left: After,
}

/// What a request left at a path.
#[derive(Debug, Clone)]
pub(super) enum After {
    /// Not written down: the app closed before, or the request still runs.
    Unknown,
    Is(Option<State>),
}

/// The record of one request, with where its next step goes.
#[derive(Debug)]
pub(super) struct Record {
    pub n: u32,
    pub head: Head,
    pub covers: Covers,
    pub ended: Option<DateTime<Utc>>,
    pub changes: BTreeMap<Place, Change>,
    dir: PathBuf,
    steps: u32,
}

impl Record {
    /// A new one, in the folder `points`.
    pub(super) fn begin(points: &Path, n: u32, head: Head) -> io::Result<Self> {
        let mut record = Self {
            n,
            head: head.clone(),
            covers: Covers::default(),
            ended: None,
            changes: BTreeMap::new(),
            dir: points.join(n.to_string()),
            steps: 0,
        };
        record.write(&Step {
            head: Some(head),
            ..Step::default()
        })?;
        Ok(record)
    }

    /// Reads the record in `dir`; `None` where a crash left nothing of its first step.
    pub(super) fn load(dir: &Path) -> io::Result<Option<Self>> {
        let number = |path: &Path| path.file_stem()?.to_str()?.parse::<u32>().ok();
        let Some(n) = number(dir) else {
            return Ok(None);
        };
        let mut files = Vec::new();
        for file in std::fs::read_dir(dir)? {
            let path = file?.path();
            if path.extension().is_some_and(|ext| ext == "json") {
                files.extend(number(&path).map(|step| (step, path)));
            }
        }
        files.sort_unstable();
        let mut record: Option<Self> = None;
        for (number, path) in files {
            let step: Step = serde_json::from_slice(&at_rest::read(&path)?)?;
            if let (None, Some(head)) = (&record, &step.head) {
                record = Some(Self {
                    n,
                    head: head.clone(),
                    covers: Covers::default(),
                    ended: None,
                    changes: BTreeMap::new(),
                    dir: dir.to_path_buf(),
                    steps: 0,
                });
            }
            let Some(record) = &mut record else {
                return Ok(None);
            };
            record.add(step);
            record.steps = number + 1;
            // Whole since its end: a later step is one that a crash left there.
            if record.ended.is_some() {
                break;
            }
        }
        if let Some(record) = record.as_mut().filter(|record| record.ended.is_some()) {
            record.drop_unchanged();
        }
        Ok(record)
    }

    fn add(&mut self, step: Step) {
        for (place, found) in step.found {
            match self.changes.entry(place) {
                Entry::Vacant(new) => {
                    let left = After::Unknown;
                    new.insert(Change { found, left });
                }
                // What it found stays, with the copy that a file it had only moved got since.
                Entry::Occupied(mut known) => {
                    let known = &mut known.get_mut().found;
                    *known = match (known.take(), &found) {
                        (Some(then), Some(found)) => Some(then.with_copy_of(found)),
                        (then, _) => then,
                    };
                }
            }
        }
        for (place, left) in step.left {
            if let Some(change) = self.changes.get_mut(&place) {
                change.left = After::Is(left);
            }
        }
        if let Some(covers) = step.covers {
            self.covers = covers;
        }
        self.ended = step.ended.or(self.ended);
    }

    /// A path a request left as it found it was not changed by it.
    fn drop_unchanged(&mut self) {
        self.changes.retain(|_, change| match &change.left {
            After::Is(left) => !alike(change.found.as_ref(), left.as_ref()),
            After::Unknown => true,
        });
    }

    fn write(&mut self, step: &Step) -> io::Result<()> {
        let path = self.dir.join(format!("{}.json", self.steps));
        publish(&path, &serde_json::to_vec(step)?, Existing::Replaced)?;
        self.steps += 1;
        Ok(())
    }

    /// Writes down what was `found`, before it changes, for the paths this record has not yet, and
    /// the copies it had none of.
    pub(super) fn found(&mut self, found: States, covers: Option<Covers>) -> io::Result<()> {
        let step = Step {
            found,
            covers,
            ..Step::default()
        };
        self.write(&step)?;
        self.add(step);
        Ok(())
    }

    /// Writes down what was `left` at paths it has.
    pub(super) fn left(&mut self, left: States) -> io::Result<()> {
        let step = Step {
            left,
            ..Step::default()
        };
        self.write(&step)?;
        self.add(step);
        Ok(())
    }

    /// Writes down the `new` paths of the request and what it `left` at its end, as one step in
    /// place of all. What it left as it was is forgotten, so this is only for one that changes
    /// nothing any more.
    pub(super) fn end(&mut self, new: States, left: States, at: DateTime<Utc>) -> io::Result<()> {
        self.add(Step {
            found: new,
            left,
            ended: Some(at),
            ..Step::default()
        });
        self.drop_unchanged();
        let mut whole = Step {
            head: Some(self.head.clone()),
            covers: Some(self.covers.clone()),
            ended: self.ended,
            ..Step::default()
        };
        for (place, change) in &self.changes {
            whole.found.insert(place.clone(), change.found.clone());
            if let After::Is(left) = &change.left {
                whole.left.insert(place.clone(), left.clone());
            }
        }
        let before = std::mem::take(&mut self.steps);
        self.write(&whole)?;
        // Those that a crash leaves are not read again.
        for step in 1..before {
            moment();
            std::fs::remove_file(self.dir.join(format!("{step}.json")))?;
        }
        Ok(())
    }

    /// Where the files of the record are.
    pub(super) fn dir(&self) -> &Path {
        &self.dir
    }

    /// Removes the record: its first step last, without which there is none.
    pub(super) fn remove(self) -> io::Result<()> {
        remove(&self.dir)
    }

    /// The names of the copies it needs.
    pub(super) fn copies(&self) -> impl Iterator<Item = &str> {
        self.changes.values().flat_map(|change| {
            let left = match &change.left {
                After::Is(left) => left.as_ref(),
                After::Unknown => None,
            };
            change.found.iter().chain(left).flat_map(copies_of)
        })
    }
}

/// The names of the copies `state` needs.
pub(super) fn copies_of(state: &State) -> impl Iterator<Item = &str> {
    let contents = match state {
        State::File { contents, .. } => contents.as_ref(),
        _ => None,
    };
    contents
        .into_iter()
        .flat_map(|contents| contents.pieces.iter().map(String::as_str))
}

fn remove(dir: &Path) -> io::Result<()> {
    // Without its first step a record is none, whatever is left of it.
    match std::fs::remove_file(dir.join("0.json")) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    std::fs::remove_dir_all(dir)
}
