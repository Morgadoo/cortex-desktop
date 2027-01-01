//! A project's decision log (report 08 §4.2–§4.4, roadmap R4.4): what was decided, when, where
//! it was said, who decided it and whether it still holds. Decisions get in three ways: the
//! person records or marks one, or Cortex proposes one (the `propose_decision` tool, or the card
//! update), and a proposal is never decided until the person accepts it. A decision is never
//! changed in place: it is replaced (the old one then links the new one) or withdrawn.
//!
//! The operations here are pure, on a [`Log`]; [`stored`] keeps the log as a `decision` artifact
//! in the sealed store, and [`retraction`] says what a chat that stopped sharing, or a withdrawn
//! decision, no longer gives the project's other chats. [`decisions_section`] is what a project
//! chat's prompt gets.

pub mod retraction;
pub mod stored;

use chrono::{DateTime, Utc};
use cortex_kernel::prompt::tokens;
use serde::{Deserialize, Serialize};

use crate::chat::error::ChatError;
use crate::chat::kept_here::{self, Chats};
use crate::support::text::clip;

/// Tokens the active decisions may take in a chat's system prompt (report 08 §4.3). They come
/// first in the project's budget: they are what must hold.
pub const DECISIONS_BUDGET: u64 = 800;
/// Characters of a decision's text.
const TEXT_CHARS: usize = 300;
/// Proposals that may wait for the person; more are dropped until some are handled.
const MAX_PROPOSED: usize = 20;

/// Where a decision was said: a chat and, when known, the message (the index the transcript's
/// turns carry, so the citation opens it).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "DecisionSource")
)]
pub struct Source {
    pub chat: String,
    pub title: String,
    pub message: Option<usize>,
}

/// Who decided: the person, or Cortex's suggestion that the person accepted.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "DecidedBy")
)]
pub enum DecidedBy {
    #[default]
    Person,
    /// Proposed by Cortex: by the model of the chat, when known.
    Cortex { model: Option<String> },
}

/// Where a decision stands. Only `Active` reaches the project's chats.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "DecisionStatus")
)]
pub enum Status {
    /// Suggested by Cortex, waiting for the person.
    Proposed,
    #[default]
    Active,
    /// Replaced by a newer decision (`superseded_by`).
    Superseded,
    /// Taken back by the person.
    Withdrawn,
    /// A proposal the person turned down; never proposed again.
    Declined,
}

/// One decision of the log.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Decision {
    /// Unique in its log; the answer cites it as `[decision: <id>]`.
    pub id: String,
    pub text: String,
    /// When it was decided: recorded by the person, or accepted from a proposal.
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub decided_at: DateTime<Utc>,
    pub source: Option<Source>,
    pub by: DecidedBy,
    pub status: Status,
    /// The decision that replaced this one.
    pub superseded_by: Option<String>,
    /// When its status last changed.
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub changed_at: DateTime<Utc>,
}

/// A project's decisions, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Log {
    pub decisions: Vec<Decision>,
}

/// Two texts say the same when their letters and digits do, whatever the case.
pub(crate) fn same_text(a: &str, b: &str) -> bool {
    let key = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect()
    };
    key(a) == key(b)
}

/// A decision's text, on one line and cut to size; an error when empty.
fn clean(text: &str) -> Result<String, ChatError> {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.is_empty() {
        return Err(ChatError::Invalid("Write what was decided.".into()));
    }
    Ok(clip(&one_line, TEXT_CHARS))
}

impl Decision {
    /// The chat it came from.
    pub(crate) fn chat(&self) -> Option<&str> {
        self.source.as_ref().map(|s| s.chat.as_str())
    }
}

impl Log {
    pub(crate) fn get(&self, id: &str) -> Option<&Decision> {
        self.decisions.iter().find(|d| d.id == id)
    }

    fn get_mut(&mut self, id: &str) -> Result<&mut Decision, ChatError> {
        self.decisions
            .iter_mut()
            .find(|d| d.id == id)
            .ok_or_else(|| ChatError::Invalid("There is no such decision.".into()))
    }

    /// The decisions in force, newest first.
    pub(crate) fn active(&self) -> Vec<&Decision> {
        let mut out: Vec<&Decision> = self
            .decisions
            .iter()
            .filter(|d| d.status == Status::Active)
            .collect();
        out.sort_by_key(|d| std::cmp::Reverse(d.decided_at));
        out
    }

    /// A new id: `d` and seven hex digits, not used in this log.
    fn new_id(&self) -> String {
        loop {
            let id = format!("d{}", &uuid::Uuid::new_v4().simple().to_string()[..7]);
            if self.get(&id).is_none() {
                return id;
            }
        }
    }

    fn push(
        &mut self,
        text: String,
        source: Option<Source>,
        by: DecidedBy,
        status: Status,
        now: DateTime<Utc>,
    ) -> String {
        let id = self.new_id();
        self.decisions.push(Decision {
            id: id.clone(),
            text,
            decided_at: now,
            source,
            by,
            status,
            superseded_by: None,
            changed_at: now,
        });
        id
    }

    /// The person records a decision: it is active at once. Returns its id.
    pub(crate) fn add(
        &mut self,
        text: &str,
        source: Option<Source>,
        now: DateTime<Utc>,
    ) -> Result<String, ChatError> {
        let text = clean(text)?;
        Ok(self.push(text, source, DecidedBy::Person, Status::Active, now))
    }

    /// Cortex proposes a decision; it waits for the person. `None` when it adds nothing: the
    /// same text is already in the log (and not withdrawn), was declined, another proposal cites
    /// the same message, or too many proposals wait.
    pub(crate) fn propose(
        &mut self,
        text: &str,
        source: Option<Source>,
        model: Option<String>,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let text = clean(text).ok()?;
        let known = self
            .decisions
            .iter()
            .any(|d| d.status != Status::Withdrawn && same_text(&d.text, &text));
        let same_message = source.as_ref().is_some_and(|s| {
            s.message.is_some()
                && self.decisions.iter().any(|d| {
                    d.status == Status::Proposed
                        && d.source
                            .as_ref()
                            .is_some_and(|o| o.chat == s.chat && o.message == s.message)
                })
        });
        let waiting = self
            .decisions
            .iter()
            .filter(|d| d.status == Status::Proposed)
            .count();
        if known || same_message || waiting >= MAX_PROPOSED {
            return None;
        }
        Some(self.push(
            text,
            source,
            DecidedBy::Cortex { model },
            Status::Proposed,
            now,
        ))
    }

    /// [`Self::propose`] as if the decisions that `chats` keep here were not in the log.
    pub(crate) fn propose_beside(
        &mut self,
        chats: &Chats,
        text: &str,
        source: Option<Source>,
        model: Option<String>,
        now: DateTime<Utc>,
    ) -> Option<String> {
        let stays = |d: &Decision| chats.stay(d.chat());
        let propose = |log: &mut Log| log.propose(text, source, model, now);
        kept_here::beside(self, |l| &mut l.decisions, |d| &d.id, stays, propose)
    }

    /// The person accepts a proposal, with their edit of its text when they made one.
    pub(crate) fn accept(
        &mut self,
        id: &str,
        text: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<(), ChatError> {
        let text = text.map(clean).transpose()?;
        let d = self.get_mut(id)?;
        if d.status != Status::Proposed {
            return Err(ChatError::Invalid(
                "Only a proposal can be accepted.".into(),
            ));
        }
        if let Some(text) = text {
            d.text = text;
        }
        d.status = Status::Active;
        d.decided_at = now;
        d.changed_at = now;
        Ok(())
    }

    /// The person turns a proposal down.
    pub(crate) fn decline(&mut self, id: &str, now: DateTime<Utc>) -> Result<(), ChatError> {
        let d = self.get_mut(id)?;
        if d.status != Status::Proposed {
            return Err(ChatError::Invalid(
                "Only a proposal can be declined.".into(),
            ));
        }
        d.status = Status::Declined;
        d.changed_at = now;
        Ok(())
    }

    /// The person replaces an active decision with `text`: the new one is active, keeps the old
    /// one's source, and the old one links it. Returns the new id.
    pub(crate) fn replace(
        &mut self,
        id: &str,
        text: &str,
        now: DateTime<Utc>,
    ) -> Result<String, ChatError> {
        let text = clean(text)?;
        let source = {
            let old = self.get_mut(id)?;
            if old.status != Status::Active {
                return Err(ChatError::Invalid(
                    "Only a decision in force can be replaced.".into(),
                ));
            }
            old.source.clone()
        };
        let new = self.push(text, source, DecidedBy::Person, Status::Active, now);
        let old = self.get_mut(id)?;
        old.status = Status::Superseded;
        old.superseded_by = Some(new.clone());
        old.changed_at = now;
        Ok(new)
    }

    /// The person takes an active decision back.
    pub(crate) fn withdraw(&mut self, id: &str, now: DateTime<Utc>) -> Result<(), ChatError> {
        let d = self.get_mut(id)?;
        if d.status != Status::Active {
            return Err(ChatError::Invalid(
                "Only a decision in force can be withdrawn.".into(),
            ));
        }
        d.status = Status::Withdrawn;
        d.changed_at = now;
        Ok(())
    }
}

/// How a decision is cited in an answer and in the prompt.
pub(crate) fn cite(id: &str) -> String {
    format!("[decision: {id}]")
}

const DECISIONS_HEADER: &str = "\n\nDecisions taken in this project, in force now. Follow \
     them; when you rely on one, cite its tag (like [decision: d1a2b3c4]) right after the claim. \
     If the user wants to change one, suggest replacing it on the project's Decisions tab.";

/// The prompt section with the active decisions of `log`, newest first, within `budget` tokens:
/// a decision that does not fit is left out and counted. Returns it and how many it shows;
/// `None` when there is no active decision.
pub(crate) fn decisions_section(log: &Log, budget: u64) -> Option<(String, usize)> {
    let active = log.active();
    if active.is_empty() {
        return None;
    }
    let left_out_line = |n: usize| match n {
        0 => String::new(),
        1 => "\n(1 more decision is not shown.)".to_string(),
        n => format!("\n({n} more decisions are not shown.)"),
    };
    let reserve = left_out_line(active.len());
    let mut text = DECISIONS_HEADER.to_string();
    let (mut shown, mut left_out) = (0, 0);
    for d in active {
        let from = d
            .source
            .as_ref()
            .filter(|s| !s.title.trim().is_empty())
            .map(|s| format!(", chat \"{}\"", s.title.trim()))
            .unwrap_or_default();
        let line = format!(
            "\n- {} {} ({}{from})",
            cite(&d.id),
            d.text,
            d.decided_at.format("%Y-%m-%d")
        );
        if tokens(&format!("{text}{line}{reserve}")) > budget {
            left_out += 1;
            continue;
        }
        text.push_str(&line);
        shown += 1;
    }
    if shown == 0 {
        return None;
    }
    text.push_str(&left_out_line(left_out));
    Some((text, shown))
}

#[cfg(test)]
mod tests;
