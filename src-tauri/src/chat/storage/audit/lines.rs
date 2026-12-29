//! The log as lines a person reads: one per message they sent, routine that ran, request made
//! outside a turn, or service used, with who received something, what kind of data and when.
//! Lines are data; the window writes the sentences (`settings/activity-lines.ts`).

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;

use super::{Entry, Kind, Outcome};
use crate::chat::tool_names::WEB_SEARCH;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ActivityKind {
    #[default]
    Message,
    Routine,
    Request,
    Service,
    /// Some activity could not be recorded.
    Gap,
}

/// Who received a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ActivityRecipient {
    pub vendor: String,
    pub host: Option<String>,
    /// Whether the entry would hold the address if it were not the vendor's own.
    pub host_recorded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ActivitySearch {
    /// `None` when the log holds no words to show.
    pub words: Option<String>,
    /// Empty when the entry is older than the record of them.
    pub services: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ActivityLine {
    #[cfg_attr(feature = "typescript", ts(type = "string"))]
    pub at: DateTime<Utc>,
    pub kind: ActivityKind,
    /// The routine's name.
    pub routine: Option<String>,
    /// The chat's title, when the chat is kept and not temporary.
    pub chat: Option<String>,
    pub temporary: bool,
    /// What a request outside a turn was for, or the service used.
    pub about: Option<String>,
    pub to: Vec<ActivityRecipient>,
    pub files: Vec<String>,
    /// Sent before file names were recorded.
    pub files_unrecorded: bool,
    pub images: u32,
    pub searches: Vec<ActivitySearch>,
    /// For a gap: the first and the last action not recorded, and how many, when known.
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub since: Option<DateTime<Utc>>,
    #[cfg_attr(feature = "typescript", ts(type = "string | null"))]
    pub until: Option<DateTime<Utc>>,
    #[cfg_attr(feature = "typescript", ts(type = "number | null"))]
    pub missed: Option<u64>,
    /// Sites a page was asked from.
    pub pages: Vec<String>,
    /// Connections and programs used, whose requests the log does not see.
    pub connections: Vec<String>,
    /// Private, or a bad address, stopped something.
    pub refused: bool,
}

/// How long after a turn an errand with no turn of its own still belongs to it.
const FOLLOWS: i64 = 10;

/// What the lines are built from besides the entries.
pub(crate) struct Chats {
    /// Titles of the chats that are kept.
    pub titles: HashMap<String, String>,
}

#[derive(Default)]
struct Lines {
    lines: Vec<ActivityLine>,
    /// Line by turn or task run.
    by_run: HashMap<String, usize>,
    /// The newest line of each chat.
    by_chat: HashMap<String, usize>,
    /// Chats a routine is running in.
    routines: HashMap<String, usize>,
    /// Lines of a turn on this computer, shown even with nothing sent.
    local: HashSet<usize>,
    /// Search services asked, waiting for the entry of the call that asked them.
    searching: HashMap<String, Vec<Entry>>,
}

impl Lines {
    fn open(&mut self, entry: &Entry, kind: ActivityKind, chats: &Chats) -> usize {
        let chat = chats.titles.get(&entry.conversation);
        self.lines.push(ActivityLine {
            at: entry.at,
            kind,
            chat: chat.filter(|t| !t.is_empty() && !entry.temporary).cloned(),
            temporary: entry.temporary,
            ..ActivityLine::default()
        });
        self.lines.len() - 1
    }

    /// The line `entry` belongs to, opened when it is the first of its kind.
    fn line(&mut self, entry: &Entry, chats: &Chats) -> usize {
        let chat = entry.conversation.as_str();
        let run = entry.run.clone();
        let found = self
            .routines
            .get(chat)
            .or_else(|| run.as_ref().and_then(|r| self.by_run.get(r)))
            .copied()
            .or_else(|| {
                // A title or follow-up questions, asked for once the answer was there.
                let recent = *self.by_chat.get(chat)?;
                let fresh = entry.at - self.lines[recent].at <= Duration::minutes(FOLLOWS);
                (run.is_none() && fresh).then_some(recent)
            });
        let at = found.unwrap_or_else(|| {
            let turn = !chat.is_empty() && run.is_some();
            let kind = if turn {
                ActivityKind::Message
            } else {
                ActivityKind::Request
            };
            let at = self.open(entry, kind, chats);
            if !turn {
                self.lines[at].about = entry.about.clone();
            }
            at
        });
        if !chat.is_empty() {
            self.by_chat.insert(chat.to_string(), at);
        }
        if let Some(run) = run {
            self.by_run.insert(run, at);
        }
        let line = &mut self.lines[at];
        line.temporary |= entry.temporary;
        if line.temporary {
            line.chat = None;
        }
        at
    }
}

/// The lines of `entries` (oldest first), newest first.
pub(crate) fn lines(entries: &[Entry], chats: &Chats) -> Vec<ActivityLine> {
    let mut all = Lines::default();
    for entry in entries {
        match entry.kind {
            Kind::AgentRun if entry.outcome == Outcome::Started => {
                let at = all.open(entry, ActivityKind::Routine, chats);
                all.lines[at].routine = Some(entry.tool.clone());
                all.routines.insert(entry.conversation.clone(), at);
            }
            Kind::AgentRun => {
                all.routines.remove(&entry.conversation);
            }
            Kind::Route => {
                if entry.model.as_ref().is_some_and(|m| m.local) {
                    let at = all.line(entry, chats);
                    all.local.insert(at);
                }
            }
            Kind::Egress => sent(&mut all, entry, chats),
            Kind::Gap => {
                let at = all.open(entry, ActivityKind::Gap, chats);
                let line = &mut all.lines[at];
                line.since = entry.since;
                line.until = entry.until;
                line.missed = entry.missed;
            }
            Kind::Tool => called(&mut all, entry, chats),
            Kind::ExternalTool => {
                let at = all.line(entry, chats);
                add(&mut all.lines[at].connections, agent(entry));
            }
            Kind::MachineNetwork if entry.outcome == Outcome::Ok => {
                let at = all.line(entry, chats);
                let host = entry.arguments.rsplit_once(':').map_or("", |(h, _)| h);
                add(&mut all.lines[at].pages, host.to_string());
            }
            _ => {}
        }
    }
    // Searches no tool call made, from the search page.
    let mut left: Vec<Entry> = std::mem::take(&mut all.searching)
        .into_values()
        .flatten()
        .collect();
    left.sort_by_key(|e| e.seq);
    for entry in &left {
        service(&mut all, entry, &entry.arguments, chats);
    }
    all.lines.sort_by_key(|l| l.at);
    let local = all.local;
    let mut out: Vec<ActivityLine> = all
        .lines
        .into_iter()
        .enumerate()
        .filter(|(i, line)| local.contains(i) || line.says_something())
        .map(|(_, line)| line)
        .collect();
    out.reverse();
    out
}

impl ActivityLine {
    fn says_something(&self) -> bool {
        matches!(self.kind, ActivityKind::Routine | ActivityKind::Gap)
            || self.refused
            || !self.to.is_empty()
            || !self.searches.is_empty()
            || !self.pages.is_empty()
            || !self.connections.is_empty()
    }
}

fn add(list: &mut Vec<String>, item: String) {
    if !item.is_empty() && !list.contains(&item) {
        list.push(item);
    }
}

fn agent(entry: &Entry) -> String {
    entry.agent.clone().unwrap_or_default()
}

/// What a search's services and its call share.
fn call_of(entry: &Entry) -> String {
    entry
        .run
        .clone()
        .unwrap_or_else(|| entry.conversation.clone())
}

/// A service used outside a message's own line: several requests in a row are one line.
fn service(all: &mut Lines, entry: &Entry, host: &str, chats: &Chats) {
    let about = Some(entry.tool.clone());
    let refused = entry.outcome == Outcome::Denied;
    let repeats = all.lines.last().is_some_and(|l| {
        l.kind == ActivityKind::Service
            && l.about == about
            && l.refused == refused
            && l.pages.first().is_some_and(|h| h == host)
            && entry.at - l.at <= Duration::minutes(1)
    });
    if !repeats {
        let at = all.open(entry, ActivityKind::Service, chats);
        let line = &mut all.lines[at];
        line.about = about;
        line.refused = refused;
        line.pages.push(host.to_string());
    }
}

/// A request that left: to a model, or to a service of search, speech or images.
fn sent(all: &mut Lines, entry: &Entry, chats: &Chats) {
    let Some(model) = &entry.model else {
        if entry.tool == WEB_SEARCH {
            all.searching
                .entry(call_of(entry))
                .or_default()
                .push(entry.clone());
        } else {
            service(all, entry, &entry.arguments, chats);
        }
        return;
    };
    let at = all.line(entry, chats);
    let line = &mut all.lines[at];
    let to = ActivityRecipient {
        vendor: model.provider.clone(),
        host: model.host.clone(),
        host_recorded: entry.files.is_some(),
    };
    if !line.to.contains(&to) {
        line.to.push(to);
    }
    match &entry.files {
        Some(files) => {
            for name in files {
                add(&mut line.files, name.clone());
            }
        }
        // Compaction and the errands of old carried no file of their own to name.
        None => line.files_unrecorded |= entry.tool == "turn",
    }
    line.images = line.images.max(entry.images.unwrap_or_default());
}

/// A tool call that gave something to somebody outside.
fn called(all: &mut Lines, entry: &Entry, chats: &Chats) {
    let tool = entry.tool.as_str();
    let arguments: serde_json::Value =
        serde_json::from_str(&entry.arguments).unwrap_or(serde_json::Value::Null);
    let services: Vec<String> = if tool == WEB_SEARCH {
        let asked = all.searching.remove(&call_of(entry)).unwrap_or_default();
        let mut names = Vec::new();
        for entry in asked {
            add(&mut names, entry.arguments);
        }
        names
    } else {
        Vec::new()
    };
    let old = tool == WEB_SEARCH && !entry.services_logged && entry.outcome == Outcome::Ok;
    if old || !services.is_empty() {
        // An old entry of a chat that is gone may have been temporary: its words stay unsaid.
        let kept = entry.services_logged || chats.titles.contains_key(&entry.conversation);
        let words = (kept && !entry.temporary)
            .then(|| arguments.get("query")?.as_str().map(str::to_string))
            .flatten();
        let at = all.line(entry, chats);
        all.lines[at]
            .searches
            .push(ActivitySearch { words, services });
        return;
    }
    if entry.outcome != Outcome::Ok {
        return;
    }
    let Some((connection, name)) = tool.split_once("__") else {
        return;
    };
    let at = all.line(entry, chats);
    let page = arguments
        .get("url")
        .and_then(|u| url::Url::parse(u.as_str()?).ok())
        .and_then(|u| u.host_str().map(str::to_string));
    match page.filter(|_| name == "fetch" && !entry.temporary) {
        Some(host) => add(&mut all.lines[at].pages, host),
        None => add(
            &mut all.lines[at].connections,
            if connection != "script" {
                connection
            } else {
                name
            }
            .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests;
