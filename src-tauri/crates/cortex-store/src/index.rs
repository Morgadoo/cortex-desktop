//! The conversation index: what makes the sidebar and search stay fast as history grows.
//!
//! Conversation files stay the source of truth. This is derived from them and rebuilt whenever it
//! is missing or out of date: `chat/index/conversations.json` holds each conversation's sidebar
//! row with the file's size and modification time, and `chat/index/text/<id>.txt` its searchable
//! text. Listing compares sizes and times and parses only the files that changed, so a history of
//! thousands of conversations costs one `stat` each instead of a full parse. A file that cannot
//! be read is recorded as damaged, not silently skipped.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
mod candidates;
mod updates;
pub(crate) use updates::{deleted, saved};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::error::StoreError;
use crate::references::References;
use crate::store::{
    chat_dir, find_conversation, write_json, ChatCard, Conversation, ConversationSummary,
};

/// Bumped when the index's own shape changes; an older index is rebuilt.
const INDEX_VERSION: u32 = 15;
/// Characters of text kept per conversation for search.
const MAX_TEXT: usize = 400_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    modified: u128,
    size: u64,
    /// `None` for a temporary conversation or a damaged file.
    summary: Option<ConversationSummary>,
    #[serde(default)]
    damaged: bool,
    /// The chat's card, for the project's other chats: kept here rather than in the summary so
    /// the sidebar's rows do not carry it.
    #[serde(default)]
    card: Option<ChatCard>,
    /// What the person refers to and the tools read in it, also for a temporary conversation.
    #[serde(default)]
    refers: References,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexFile {
    version: u32,
    /// By conversation id (the file's stem).
    entries: BTreeMap<String, Entry>,
    #[serde(skip)]
    pending: HashMap<String, Entry>,
    #[serde(skip)]
    candidates: candidates::Candidates,
    #[serde(skip)]
    dirty: bool,
    /// What [`kept`] keeps: no words of a chat.
    #[serde(skip)]
    kept: std::sync::Arc<crate::file_cache::FileCache>,
}

fn index_dir(config_dir: &Path) -> PathBuf {
    chat_dir(config_dir).join("index")
}

fn text_path(config_dir: &Path, id: &str) -> PathBuf {
    index_dir(config_dir).join("text").join(format!("{id}.txt"))
}

fn cache() -> std::sync::MutexGuard<'static, HashMap<PathBuf, IndexFile>> {
    // Process-wide: the index on disk is the one list of conversations; a second copy in memory
    // (one per caller) would show a list another caller had already changed.
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, IndexFile>>> = OnceLock::new();
    CACHE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|p| p.into_inner())
}

/// A conversation's sidebar row.
pub fn summarize(c: &Conversation) -> ConversationSummary {
    ConversationSummary {
        archived: c.archived,
        tags: c.tags.clone(),
        title: if c.title.is_empty() {
            "New chat".into()
        } else {
            c.title.clone()
        },
        id: c.id.clone(),
        project_id: c.project_id.clone(),
        workdir: c.workdir.clone(),
        agent_id: c.agent_id.clone(),
        run_start: c.run_start.clone(),
        task_id: c.task_id.clone(),
        code_task_id: c.code_task_id.clone(),
        unread: c.unread,
        pinned: c.pinned,
        created_at: c.created_at,
        updated_at: c.updated_at,
        tokens: c.usage.input_tokens + c.usage.output_tokens,
        cost: c.usage.cost,
        estimated_cost: c.usage.estimated_cost,
        model: c.model.clone(),
        chosen_model: c.chosen_model.clone(),
        preview: preview(c),
        bookmarks: c.bookmarks.clone(),
        share_with_project: c.share_with_project,
        confidential: c.confidential,
    }
}

/// The last thing said with text in it, on one line, short.
fn preview(c: &Conversation) -> String {
    let text = c
        .messages
        .iter()
        .rev()
        .map(cortex_kernel::context::message_text)
        .find(|t| !t.trim().is_empty() && !t.starts_with('{'))
        .unwrap_or_default();
    // Markdown marks read as noise in a tooltip, and so do project citations ([chat:…#4]) and the
    // lines around a text the reply set apart.
    let plain: String = without_chat_cites(&crate::store::without_writing_marks(&text))
        .chars()
        .filter(|c| !matches!(c, '*' | '#' | '`' | '>' | '_'))
        .collect();
    let flat: String = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() > 160 {
        format!("{}…", crate::text::clip(&flat, 160))
    } else {
        flat
    }
}

/// `text` without the `[chat:<id>#<n>]` tags answers cite project chats by.
fn without_chat_cites(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("[chat:") {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        match tail.find(']') {
            Some(end) if end < 50 && tail[..end].contains('#') => {
                rest = &tail[end + 1..];
                // The space before the tag goes with it.
                while out.ends_with(' ') {
                    out.pop();
                }
            }
            _ => {
                out.push_str("[chat:");
                rest = &tail[6..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// What search reads: the title, then exactly one line per message, so line `k + 1` is message
/// `k` and a match knows the message it is in (project search cites it). A message's own line
/// breaks become spaces, and a message without text (a tool call) leaves its line empty.
fn searchable(c: &Conversation) -> String {
    let mut text = format!("{}\n", c.title.replace('\n', " "));
    for message in &c.messages {
        if text.len() > MAX_TEXT {
            break;
        }
        let said = cortex_kernel::context::message_text(message);
        text.push_str(&said.split_whitespace().collect::<Vec<_>>().join(" "));
        text.push('\n');
    }
    if text.len() > MAX_TEXT {
        let mut cut = MAX_TEXT;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
    }
    text
}

/// Brings the index in line with the conversation files and returns it. The conversation
/// `skip`, when given, keeps its entry as it is, even if its file changed: the caller leaves it
/// out (a turn's own chat, saved a moment ago, which its digest does not show), and a later full
/// listing brings it up to date.
fn synced<R>(config_dir: &Path, skip: Option<&str>, read: impl FnOnce(&IndexFile) -> R) -> R {
    sync_index(config_dir, skip, false, |index| read(index))
}

impl IndexFile {
    fn load(config_dir: &Path) -> Self {
        crate::at_rest::read_to_string(index_dir(config_dir).join("conversations.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<IndexFile>(&t).ok())
            .filter(|i| i.version == INDEX_VERSION)
            .unwrap_or_default()
    }
}

fn sync_index<R>(
    config_dir: &Path,
    skip: Option<&str>,
    searching: bool,
    read: impl FnOnce(&mut IndexFile) -> R,
) -> R {
    let mut cache = cache();
    let index = cache
        .entry(config_dir.to_path_buf())
        .or_insert_with(|| IndexFile::load(config_dir));
    index.version = INDEX_VERSION;
    let mut dirty = index.dirty;
    let mut seen = std::collections::HashSet::new();
    let files = std::fs::read_dir(chat_dir(config_dir).join("conversations"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok);
    for file in files {
        let path = file.path();
        if path.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let Ok(meta) = file.metadata() else { continue };
        let modified = updates::modified(&meta);
        seen.insert(id.clone());
        if skip == Some(id.as_str()) && index.entries.contains_key(&id) {
            continue;
        }
        if let Some(entry) = index.pending.remove(&id) {
            // Project digests take their cards from the persisted conversation,
            // while a full listing can consume the summary prepared at save time.
            if skip.is_none() && entry.modified == modified && entry.size == meta.len() {
                index.entries.insert(id, entry);
                dirty = true;
                continue;
            }
            index.entries.remove(&id);
        }
        // A damaged entry is looked at again: the cause may have passed (a locked keychain).
        if index
            .entries
            .get(&id)
            .is_some_and(|e| !e.damaged && e.modified == modified && e.size == meta.len())
        {
            continue;
        }
        dirty = true;
        let parsed = crate::at_rest::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Conversation>(&t).ok());
        if parsed.is_none() {
            log::warn!("conversation file {path:?} cannot be read; kept and reported as damaged");
        }
        let entry = index.replace(config_dir, &id, parsed.as_ref(), &meta);
        index.entries.insert(id, entry);
    }
    index.pending.retain(|id, _| {
        if seen.contains(id) {
            return true;
        }
        index.candidates.update(id, None);
        let _ = crate::at_rest::remove_file(&text_path(config_dir, id));
        false
    });
    if index.entries.len() != seen.len() {
        let gone: Vec<String> = index
            .entries
            .keys()
            .filter(|id| !seen.contains(*id))
            .cloned()
            .collect();
        for id in gone {
            index.entries.remove(&id);
            index.candidates.update(&id, None);
            let _ = crate::at_rest::remove_file(&text_path(config_dir, &id));
            dirty = true;
        }
    }
    // Batch the sidebar snapshot on the next listing, outside search latency.
    index.dirty = dirty;
    if dirty && !searching {
        if let Err(e) = write_json(&index_dir(config_dir).join("conversations.json"), index) {
            log::warn!("could not save the conversation index: {e}");
        } else {
            index.dirty = false;
        }
    }
    if skip.is_none() {
        index.candidates.start(config_dir, &index.entries);
    }
    read(index)
}

/// The sidebar rows: pinned first, then newest.
pub fn list(config_dir: &Path) -> Vec<ConversationSummary> {
    let mut out: Vec<ConversationSummary> = synced(config_dir, None, |index| {
        index
            .entries
            .values()
            .filter_map(|e| e.summary.clone())
            .collect()
    });
    sort_rows(&mut out, |s| s);
    out
}

/// The sidebar's order: pinned first, then newest.
fn sort_rows<T>(rows: &mut [T], summary: impl Fn(&T) -> &ConversationSummary) {
    rows.sort_by(|a, b| {
        let (a, b) = (summary(a), summary(b));
        b.pinned
            .cmp(&a.pinned)
            .then(b.updated_at.cmp(&a.updated_at))
    });
}

/// The cards of a project's conversations other than `except` that share with the project, in
/// the sidebar's order, each with its row. Reads no conversation that is unchanged since it was
/// indexed, and never `except`.
pub fn project_cards(
    config_dir: &Path,
    project_id: &str,
    except: &str,
) -> Vec<(ConversationSummary, ChatCard)> {
    let mut out: Vec<(ConversationSummary, ChatCard)> = synced(config_dir, Some(except), |index| {
        index
            .entries
            .values()
            .filter_map(|e| Some((e.summary.clone()?, e.card.clone()?)))
            .filter(|(s, _)| {
                s.project_id.as_deref() == Some(project_id)
                    && s.id != except
                    && s.share_with_project
            })
            .collect()
    });
    sort_rows(&mut out, |(s, _)| s);
    out
}

/// The ids of the project's conversations whose sharing is off, other than `except`: what the
/// project's other chats no longer get (R4.4's retraction). Like [`project_cards`], it never
/// reads `except`.
pub fn project_unshared(config_dir: &Path, project_id: &str, except: &str) -> Vec<String> {
    synced(config_dir, Some(except), |index| {
        index
            .entries
            .values()
            .filter_map(|e| e.summary.as_ref())
            .filter(|s| {
                s.project_id.as_deref() == Some(project_id)
                    && s.id != except
                    && !s.share_with_project
            })
            .map(|s| s.id.clone())
            .collect()
    })
}

/// The project's conversations other than `except` that share with the project, each with its
/// card when it has one, in the sidebar's order: what project search looks in. Like
/// [`project_cards`], it never reads `except`.
pub fn project_chats(
    config_dir: &Path,
    project_id: &str,
    except: &str,
) -> Vec<(ConversationSummary, Option<ChatCard>)> {
    let mut out: Vec<(ConversationSummary, Option<ChatCard>)> =
        synced(config_dir, Some(except), |index| {
            index
                .entries
                .values()
                .filter_map(|e| Some((e.summary.clone()?, e.card.clone())))
                .filter(|(s, _)| {
                    s.project_id.as_deref() == Some(project_id)
                        && s.id != except
                        && s.share_with_project
                })
                .collect()
        });
    sort_rows(&mut out, |(s, _)| s);
    out
}

/// What each message of a conversation said, with the message's index, from the index's text
/// (one line per message); messages without text are left out. The text is as fresh as the last
/// listing ([`list`], [`project_chats`]) made it.
pub fn chat_messages(config_dir: &Path, id: &str) -> Vec<(usize, String)> {
    let text = crate::at_rest::read_to_string(text_path(config_dir, id)).unwrap_or_default();
    text.lines()
        .skip(1)
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
        .map(|(i, line)| (i, line.to_string()))
        .collect()
}

/// What the conversation `id` refers to, as its file is now; `None` only when there is none. One that
/// cannot be read is an error. Reads the file only when it changed since it was indexed.
pub fn references(config_dir: &Path, id: &str) -> Result<Option<References>, StoreError> {
    let known = || {
        let path = chat_dir(config_dir)
            .join("conversations")
            .join(format!("{id}.json"));
        let meta = path.metadata().ok()?;
        let mut cache = cache();
        let index = cache
            .entry(config_dir.to_path_buf())
            .or_insert_with(|| IndexFile::load(config_dir));
        let entry = index.pending.get(id).or_else(|| index.entries.get(id))?;
        let same = entry.modified == updates::modified(&meta) && entry.size == meta.len();
        (same && !entry.damaged).then(|| entry.refers.clone())
    };
    let refers = known().or_else(|| {
        sync_index(config_dir, None, true, |_| ());
        known()
    });
    match refers {
        Some(refers) => Ok(Some(refers)),
        None => Ok(find_conversation(config_dir, id)?.map(|chat| References::of(&chat))),
    }
}

/// What `load` makes of the files it reads, kept under `key` until one of them changes. An error is
/// not kept: the key may only be missing for now.
pub fn kept<T: Clone + Send + Sync + 'static, E>(
    config_dir: &Path,
    key: &str,
    load: impl Fn() -> Result<T, E>,
) -> Result<T, E> {
    let files = (cache().entry(config_dir.to_path_buf()))
        .or_insert_with(|| IndexFile::load(config_dir))
        .kept
        .clone();
    let made = files.get_or_load(key, &[], || load().ok());
    made.as_ref().clone().map_or_else(load, Ok)
}

/// The temporary conversations that are there.
pub fn temporary(config_dir: &Path) -> Vec<String> {
    synced(config_dir, None, |index| {
        let temporary = (index.entries.iter()).filter(|(_, e)| e.summary.is_none() && !e.damaged);
        temporary.map(|(id, _)| id.clone()).collect()
    })
}

/// Conversation files that exist but cannot be read.
pub fn damaged(config_dir: &Path) -> Vec<String> {
    synced(config_dir, None, |index| {
        index
            .entries
            .iter()
            .filter(|(_, e)| e.damaged)
            .map(|(id, _)| id.clone())
            .collect()
    })
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(export, rename = "SearchHit")
)]
pub struct Hit {
    pub id: String,
    pub title: String,
    /// The words around the first match in what was said; empty when only the title matches.
    pub snippet: String,
    pub in_title: bool,
    pub archived: bool,
    pub tags: Vec<String>,
    pub updated_at: DateTime<Utc>,
}

fn snippet(text: &str, lower: &str, term: &str) -> String {
    let Some(at) = lower.find(term) else {
        return String::new();
    };
    // Lowercasing can change byte lengths; fall back to the lowercased text when it did.
    let source = if lower.len() == text.len() {
        text
    } else {
        lower
    };
    let (mut start, mut end) = (
        at.saturating_sub(60),
        (at + term.len() + 100).min(source.len()),
    );
    while !source.is_char_boundary(start) {
        start -= 1;
    }
    while !source.is_char_boundary(end) {
        end += 1;
    }
    let body = source[start..end]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{}{body}{}",
        if start > 0 { "…" } else { "" },
        if end < source.len() { "…" } else { "" }
    )
}

/// Full-text search over titles and what was said: every word must appear. Title matches come
/// first, then the newest.
pub fn search(config_dir: &Path, query: &str, limit: usize) -> Vec<Hit> {
    search_in(config_dir, query, limit, &|_| true)
}

/// [`search`] among the conversations `keep` accepts, chosen before the limit so others cannot
/// crowd them out.
pub fn search_in(
    config_dir: &Path,
    query: &str,
    limit: usize,
    keep: &dyn Fn(&ConversationSummary) -> bool,
) -> Vec<Hit> {
    let terms: Vec<String> = query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    if terms.is_empty() {
        return Vec::new();
    }
    let mut rows: Vec<_> = sync_index(config_dir, None, true, |index| {
        let ids = index.candidates.matching(&terms);
        index
            .entries
            .values()
            .filter_map(|e| e.summary.as_ref())
            .filter(|s| ids.as_ref().is_none_or(|ids| ids.contains(&s.id)))
            .cloned()
            .collect()
    });
    sort_rows(&mut rows, |s| s);
    let mut hits: Vec<Hit> = rows
        .into_iter()
        .filter(|c| keep(c))
        .filter_map(|c| {
            let title = c.title.to_lowercase();
            let in_title = terms.iter().all(|t| title.contains(t));
            let text =
                crate::at_rest::read_to_string(text_path(config_dir, &c.id)).unwrap_or_default();
            // The first line repeats the title; snippets come from what was said.
            let said = text.split_once('\n').map_or("", |(_, rest)| rest);
            let lower = said.to_lowercase();
            let in_text = terms.iter().all(|t| lower.contains(t) || title.contains(t))
                && terms.iter().any(|t| lower.contains(t));
            if !in_title && !in_text {
                return None;
            }
            let first = terms.iter().find(|t| lower.contains(t.as_str()));
            Some(Hit {
                snippet: first.map_or(String::new(), |t| snippet(said, &lower, t)),
                id: c.id,
                title: c.title,
                in_title,
                archived: c.archived,
                tags: c.tags,
                updated_at: c.updated_at,
            })
        })
        .collect();
    hits.sort_by(|a, b| {
        b.in_title
            .cmp(&a.in_title)
            .then(b.updated_at.cmp(&a.updated_at))
    });
    hits.truncate(limit);
    hits
}

/// Earlier conversations matching `query`: every word first; failing that, the most words.
pub fn search_chats(config_dir: &Path, query: &str) -> Vec<Hit> {
    search_chats_in(config_dir, query, &|_| true)
}

/// [`search_chats`] among the conversations `keep` accepts.
pub fn search_chats_in(
    config_dir: &Path,
    query: &str,
    keep: &dyn Fn(&ConversationSummary) -> bool,
) -> Vec<Hit> {
    let all = search_in(config_dir, query, 8, keep);
    let words: Vec<&str> = query
        .split_whitespace()
        .filter(|w| w.chars().count() > 2)
        .collect();
    if !all.is_empty() || words.len() < 2 {
        return all;
    }
    let mut found: Vec<(usize, crate::index::Hit)> = Vec::new();
    for word in words {
        for hit in search_in(config_dir, word, 20, keep) {
            match found.iter_mut().find(|(_, h)| h.id == hit.id) {
                Some((n, _)) => *n += 1,
                None => found.push((1, hit)),
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.updated_at.cmp(&a.1.updated_at)));
    found.into_iter().take(8).map(|(_, h)| h).collect()
}

#[cfg(test)]
mod search_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{delete_conversation, save_conversation};

    pub(super) fn conversation(id: &str, title: &str, said: &str) -> Conversation {
        let mut c = Conversation::new(id.into(), None, None);
        c.title = title.into();
        c.messages.push(rig_core::completion::Message::user(said));
        c
    }

    #[test]
    #[ignore = "manual December audit benchmark"]
    fn perf_collection_search() {
        let dir = tempfile::tempdir().unwrap();
        let start = std::time::Instant::now();
        for i in 0..1000 {
            let id = format!("audit{i}");
            save_conversation(dir.path(), &conversation(&id, &id, &"fixture ".repeat(75))).unwrap();
        }
        println!("save={:?}", start.elapsed());
        for _ in 0..6 {
            let start = std::time::Instant::now();
            let hits = search_chats(dir.path(), "audit999");
            println!("chats={:?}", start.elapsed());
            assert_eq!(hits.len(), 1);
            assert_eq!(hits[0].id, "audit999");
        }
    }

    #[test]
    fn lists_from_the_index_and_follows_changes() {
        let dir = tempfile::tempdir().unwrap();
        save_conversation(
            dir.path(),
            &conversation(
                "11111111-1111-4111-8111-111111111111",
                "Trip to Porto",
                "Book the Douro valley train",
            ),
        )
        .unwrap();
        let mut temp = conversation(
            "22222222-2222-4222-8222-222222222222",
            "Secret",
            "a hidden thing",
        );
        temp.temporary = true;
        save_conversation(dir.path(), &temp).unwrap();
        assert_eq!(list(dir.path()).len(), 1);
        assert!(index_dir(dir.path()).join("conversations.json").exists());

        // Search finds what was said, not just titles, and leaves temporary chats out.
        let hits = search(dir.path(), "douro TRAIN", 10);
        assert_eq!(hits.len(), 1);
        assert!(!hits[0].in_title && hits[0].snippet.contains("Douro valley"));
        assert!(search(dir.path(), "porto", 10)[0].in_title);
        assert!(search(dir.path(), "hidden", 10).is_empty());
        assert!(search(dir.path(), "douro missing", 10).is_empty());

        // A rebuilt index gives the same answer.
        cache().remove(dir.path());
        std::fs::remove_dir_all(index_dir(dir.path())).unwrap();
        assert_eq!(search(dir.path(), "douro", 10).len(), 1);

        // A file that cannot be read is reported, and the rest still list.
        let bad =
            chat_dir(dir.path()).join("conversations/33333333-3333-4333-8333-333333333333.json");
        crate::at_rest::write(&bad, "{ not json").unwrap();
        assert_eq!(list(dir.path()).len(), 1);
        assert_eq!(
            damaged(dir.path()),
            vec!["33333333-3333-4333-8333-333333333333".to_string()]
        );

        delete_conversation(dir.path(), "11111111-1111-4111-8111-111111111111").unwrap();
        assert!(list(dir.path()).is_empty());
        assert!(search(dir.path(), "douro", 10).is_empty());
    }

    /// A project chat: one question and `answer`, with a card that says `answer`.
    fn project_chat(id: &str, project: &str, answer: &str) -> Conversation {
        let mut c = Conversation::new(id.into(), Some(project.into()), None);
        c.title = format!("Chat {id}");
        c.messages
            .push(rig_core::completion::Message::user("Where are we?"));
        c.messages
            .push(rig_core::completion::Message::assistant(answer));
        c.card = Some(card(answer, 2));
        c
    }

    fn card(found: &str, covers_upto: usize) -> ChatCard {
        ChatCard {
            topic: "Where we are".into(),
            found: vec![crate::store::CardItem {
                text: found.into(),
                messages: vec![1],
                from: Vec::new(),
            }],
            covers_upto,
            ..ChatCard::default()
        }
    }

    #[test]
    fn the_index_keeps_the_card() {
        let dir = tempfile::tempdir().unwrap();
        save_conversation(dir.path(), &project_chat("a", "p", "In Alfama.")).unwrap();
        let rows = project_cards(dir.path(), "p", "other");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1.found[0].text, "In Alfama.");
        // A later card replaces it once the chat is saved again.
        let mut c = project_chat("a", "p", "In Alfama.");
        c.messages
            .push(rig_core::completion::Message::assistant("Done now."));
        c.card = Some(card("Done now.", 3));
        save_conversation(dir.path(), &c).unwrap();
        assert_eq!(
            project_cards(dir.path(), "p", "other")[0].1.found[0].text,
            "Done now."
        );
        // And it survives the index being read back from disk.
        cache().remove(dir.path());
        assert_eq!(project_cards(dir.path(), "p", "other")[0].1.covers_upto, 3);
    }

    #[test]
    fn a_chat_that_does_not_share_or_has_no_card_is_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let mut private = project_chat("private", "p", "Secret.");
        private.share_with_project = false;
        save_conversation(dir.path(), &private).unwrap();
        let mut bare = project_chat("bare", "p", "No card.");
        bare.card = None;
        save_conversation(dir.path(), &bare).unwrap();
        save_conversation(dir.path(), &project_chat("shared", "p", "Shared.")).unwrap();
        let ids: Vec<String> = project_cards(dir.path(), "p", "me")
            .into_iter()
            .map(|(s, _)| s.id)
            .collect();
        assert_eq!(ids, vec!["shared".to_string()]);
        // The sidebar knows the switch, for the chat's menu.
        let listed = list(dir.path());
        assert!(
            !listed
                .iter()
                .find(|c| c.id == "private")
                .unwrap()
                .share_with_project
        );
    }

    #[test]
    fn project_cards_read_no_conversation_file() {
        let dir = tempfile::tempdir().unwrap();
        for k in 0..8 {
            let id = format!("chat-{k}");
            save_conversation(dir.path(), &project_chat(&id, "p", &format!("Answer {k}.")))
                .unwrap();
        }
        save_conversation(dir.path(), &project_chat("elsewhere", "q", "Not this one.")).unwrap();
        save_conversation(dir.path(), &project_chat("me", "p", "My own.")).unwrap();
        let texts = |rows: Vec<(ConversationSummary, ChatCard)>| -> Vec<String> {
            rows.into_iter()
                .map(|(_, c)| c.found[0].text.clone())
                .collect()
        };
        let first = texts(project_cards(dir.path(), "p", "me"));
        assert_eq!(first.len(), 8);
        assert!(first.contains(&"Answer 3.".to_string()));
        assert!(
            !first.contains(&"My own.".to_string())
                && !first.contains(&"Not this one.".to_string())
        );
        // The chat asking was just saved by its turn: it is not read to gather its siblings.
        let mut me = project_chat("me", "p", "My own.");
        me.messages
            .push(rig_core::completion::Message::user("And now?"));
        save_conversation(dir.path(), &me).unwrap();
        let (again, reads) =
            crate::io_stats::files_read(|| texts(project_cards(dir.path(), "p", "me")));
        assert_eq!(again, first);
        assert!(reads.is_empty(), "read {reads:?}");
        // Another chat with a new card since is read once, and its new card shows.
        let mut other = project_chat("chat-2", "p", "Answer 2.");
        other.card = Some(card("Answer 2, revised.", 2));
        save_conversation(dir.path(), &other).unwrap();
        let (cards, reads) =
            crate::io_stats::files_read(|| texts(project_cards(dir.path(), "p", "me")));
        assert!(cards.contains(&"Answer 2, revised.".to_string()));
        assert_eq!(reads.len(), 1, "read {reads:?}");
        // The sidebar's listing still brings the skipped chat up to date.
        let listed = list(dir.path());
        assert_eq!(
            listed.iter().find(|c| c.id == "me").unwrap().preview,
            "And now?"
        );
    }

    #[test]
    fn message_lines_keep_their_indexes() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = conversation("m", "Trip", "Where do we stay?\nTwo lines.");
        // A message without text (a tool call's turn, say) still takes its index.
        c.messages
            .push(rig_core::completion::Message::assistant(""));
        c.messages
            .push(rig_core::completion::Message::assistant("In Alfama."));
        save_conversation(dir.path(), &c).unwrap();
        list(dir.path());
        assert_eq!(
            chat_messages(dir.path(), "m"),
            vec![
                (0, "Where do we stay? Two lines.".to_string()),
                (2, "In Alfama.".to_string())
            ]
        );
        assert!(chat_messages(dir.path(), "missing").is_empty());
    }

    #[test]
    fn project_chats_keep_to_the_project_and_its_sharing() {
        let dir = tempfile::tempdir().unwrap();
        save_conversation(dir.path(), &project_chat("a", "p", "Alfama.")).unwrap();
        let mut bare = project_chat("bare", "p", "No card yet.");
        bare.card = None;
        save_conversation(dir.path(), &bare).unwrap();
        let mut private = project_chat("private", "p", "Secret.");
        private.share_with_project = false;
        save_conversation(dir.path(), &private).unwrap();
        save_conversation(dir.path(), &project_chat("other", "q", "Elsewhere.")).unwrap();
        save_conversation(dir.path(), &project_chat("me", "p", "Mine.")).unwrap();
        let mut ids: Vec<(String, bool)> = project_chats(dir.path(), "p", "me")
            .into_iter()
            .map(|(s, card)| (s.id, card.is_some()))
            .collect();
        ids.sort();
        assert_eq!(
            ids,
            vec![("a".to_string(), true), ("bare".to_string(), false)]
        );
    }

    #[test]
    fn a_filtered_search_is_not_crowded_out() {
        let dir = tempfile::tempdir().unwrap();
        // Ten newer chats elsewhere would fill the first eight places of an unfiltered search.
        let mut mine = conversation("mine", "Budget", "The apartment costs 900.");
        mine.project_id = Some("p".into());
        mine.updated_at = Utc::now() - chrono::Duration::days(30);
        save_conversation(dir.path(), &mine).unwrap();
        for k in 0..10 {
            save_conversation(
                dir.path(),
                &conversation(&format!("x{k}"), "Other", "Another apartment."),
            )
            .unwrap();
        }
        assert!(!search_chats(dir.path(), "apartment")
            .iter()
            .any(|h| h.id == "mine"));
        let only = |s: &ConversationSummary| s.project_id.as_deref() == Some("p");
        let hits = search_chats_in(dir.path(), "apartment", &only);
        assert_eq!(
            hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
            vec!["mine"]
        );
        // The relaxed form ("most words") keeps the filter too.
        let hits = search_chats_in(dir.path(), "apartment walnut", &only);
        assert_eq!(
            hits.iter().map(|h| h.id.as_str()).collect::<Vec<_>>(),
            vec!["mine"]
        );
    }

    #[test]
    fn previews_leave_out_project_citations() {
        assert_eq!(
            without_chat_cites("In Alfama [chat:1a2b3c4d#4]. And [chat:x] stays."),
            "In Alfama. And [chat:x] stays."
        );
    }
}
