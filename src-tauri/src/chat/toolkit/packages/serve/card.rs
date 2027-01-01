//! The one card of a command that failed (design D17 of `trusted-packages`): what it lists, and what
//! a person's yes to it keeps. A yes is for what this card showed, and for nothing else.

#![cfg_attr(
    not(test),
    allow(dead_code, reason = "the chat asks with it in the next step")
)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use cortex_packages::answer::{Announced, Answer, LARGEST};
use cortex_packages::files::Kept;
use cortex_packages::rules::{malicious, refusal, Bytes};
use cortex_packages::Ecosystem;
use cortex_tools::hidden_text::changes_direction;
use serde_json::{json, Value};

use super::super::kept::{self, Choice, Switch};
use super::super::question::{Question, Why};
use super::shown::key;
use super::visit::{Had, Visit};
use super::Store;
use crate::support::error::StoreError;

/// Packages on one card.
pub(super) const MOST_LISTED: usize = 20;
/// For looking them up; what is not looked up by then counts among those that are not listed.
const LONGEST: Duration = Duration::from_secs(2);

pub(in super::super) struct Card {
    folder: PathBuf,
    listed: Vec<Listed>,
    /// Those that are not listed, which a yes does not let in.
    more: usize,
    /// The switch as it was: once it was touched, a yes keeps nothing.
    switch: Option<Switch>,
}

struct Listed {
    /// What a yes keeps, and the files that it is for.
    choice: Choice,
    files: Vec<Announced>,
    why: Why,
    first_published: Option<DateTime<Utc>>,
}

impl Store {
    /// The card for `questions` of the command of `visit`; `None` when a person can allow none.
    pub(in super::super) async fn card(
        self: &Arc<Self>,
        visit: &Visit,
        questions: Vec<Question>,
    ) -> Option<Card> {
        let state = kept::STATE.load(&visit.config_dir);
        // Turned off while the command ran.
        let switch = state.is_on().then_some(state.switch)?;
        let had = visit.had(self).await.ok()?;
        let (store, folder) = (self.clone(), visit.folder.clone());
        let make = move |_: &AtomicBool| {
            let folder = crate::chat::code::main_checkout(&folder).unwrap_or(folder);
            let until = Instant::now() + LONGEST;
            let (mut listed, mut more) = (Vec::<Listed>::new(), 0);
            for question in questions {
                if listed.len() == MOST_LISTED || Instant::now() > until {
                    more += 1;
                } else if let Some(one) = store.listed(&question, &had, &folder) {
                    if !listed.iter().any(|other| other.choice.is_like(&one.choice)) {
                        listed.push(one);
                    }
                }
            }
            (!listed.is_empty()).then_some(Card {
                folder,
                listed,
                more,
                switch,
            })
        };
        self.apart(visit, make).await.ok()?
    }

    /// The version that `question` is about, by the rules as they are now: `None` when it is
    /// refused, or needs nobody any more.
    fn listed(&self, question: &Question, had: &Had, folder: &Path) -> Option<Listed> {
        let of = (question.ecosystem, question.name.as_str());
        let version = question.version.as_ref()?;
        let (_, bytes) = self.files.answer(of.0, of.1, LARGEST)?;
        let answer = Answer::read(of.0, of.1, &bytes).ok()?;
        let first_published = answer.first_published();
        let (mut why, mut files) = (None, Vec::new());
        for file in answer.files().iter().filter(|f| f.version == *version) {
            let decision = self.decided(of, (file, first_published), had, self.seen(of, file));
            if let Some(waits) = Why::of(&decision, file.published) {
                why = Some(waits);
                files.push(file.clone());
            }
        }
        let choice = Choice {
            project: question.project.clone(),
            folder: folder.to_string_lossy().into_owned(),
            ecosystem: of.0,
            name: of.0.normal(of.1)?,
            version: version.clone(),
            checksums: files.iter().map(|f| f.checksum.to_string()).collect(),
            at: Utc::now(),
        };
        Some(Listed {
            choice,
            files,
            why: why?,
            first_published,
        })
    }

    /// Whether the store has `file` with other bytes than are announced now.
    fn seen(&self, of: (Ecosystem, &str), file: &Announced) -> Bytes {
        let (key, goes_on) = (key(of, file, false), AtomicBool::new(false));
        match self.files.open(&key, &file.checksum, Utc::now(), &goes_on) {
            Ok(Kept::NotAsAnnounced) => Bytes::ChangedSinceFirst,
            _ => Bytes::NotSeen,
        }
    }

    /// Keeps a person's yes to `card` and gives what it lets in: nothing when package protection was
    /// turned off meanwhile, and nothing that is refused by now. Blocks.
    pub(in super::super) fn keep(
        &self,
        config_dir: &Path,
        card: &Card,
    ) -> Result<Vec<String>, StoreError> {
        let is_good = |listed: &&Listed| {
            let Choice { name, version, .. } = &listed.choice;
            let of = (listed.choice.ecosystem, name.as_str());
            let reports = malicious(&self.list, of.0, of.1, version);
            let mut files = listed.files.iter();
            !files.any(|file| refusal(&reports, self.seen(of, file)).is_some())
        };
        let good: Vec<_> = card.listed.iter().filter(is_good).collect();
        kept::change(config_dir, |state| {
            let is_same = state.switch == card.switch;
            let keep = |choice: &Choice| {
                state.choices.retain(|old| !old.is_like(choice));
                let at = Utc::now();
                state.choices.push(Choice {
                    at,
                    ..choice.clone()
                });
                format!("{} {}", choice.name, choice.version)
            };
            let good = good.iter().filter(|_| is_same);
            good.map(|listed| &listed.choice).map(keep).collect()
        })
    }
}

impl Card {
    /// What the window draws. Every text in it is from others.
    pub(in super::super) fn shown(&self) -> Value {
        let listed = self.listed.iter().map(|listed| {
            let (why, until) = match listed.why {
                Why::Waits(until) => ("waits", until),
                Why::IsNew | Why::ManyNames => ("isNew", None),
            };
            json!({
                "ecosystem": listed.choice.ecosystem, "name": plain(&listed.choice.name),
                "version": plain(&listed.choice.version), "checksums": listed.choice.checksums,
                "why": why, "until": until, "firstPublished": listed.first_published,
            })
        });
        let name = self.folder.file_name().unwrap_or(self.folder.as_os_str());
        json!({
            "project": plain(&name.to_string_lossy()),
            "folder": plain(&self.folder.to_string_lossy()),
            "packages": listed.collect::<Vec<_>>(),
            "more": self.more,
        })
    }
}

/// Without what hides or turns text round, each of which is shown as a mark.
fn plain(text: &str) -> String {
    let hides = |c: char| c.is_control() || changes_direction(c);
    let plain = |c: char| if hides(c) { '\u{fffd}' } else { c };
    text.chars().map(plain).collect()
}
