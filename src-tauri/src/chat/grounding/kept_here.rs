//! Who may read a memory or a knowledge page (R5.10): the class it was given and the chats it came
//! from, which are looked at each time. What stays on this computer is in a file of its own, which
//! an earlier Cortex syncs and does not use; where an entry is says the class last known.

use std::path::Path;

use cortex_artifacts::Classification;
use cortex_store::{file_lock::one_at_a_time, index};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};

use super::references;
use crate::chat::artifact_gate::{Ask, Gate, Given};
use crate::chat::error::ChatError;
use crate::chat::store;
use crate::support::settings_file::SettingsFile;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct EntryClass {
    /// Given when it was made, or by the person since; `null` is Internal.
    #[serde(deserialize_with = "known")]
    #[schemars(with = "Option<String>")]
    pub classification: Option<Classification>,
    /// A chat it came from is confidential, or was when it was last there.
    pub by_chat: bool,
}

/// One that cannot be read counts as confidential.
fn known<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Classification>, D::Error> {
    let value = serde_json::Value::deserialize(from)?;
    Ok(serde_json::from_value(value).unwrap_or(Some(Classification::Confidential)))
}

impl EntryClass {
    pub(crate) fn now(&self) -> Classification {
        match self.classification.unwrap_or_default() {
            own if self.by_chat && !own.stays_here() => Classification::Confidential,
            own => own,
        }
    }
}

pub(crate) trait Entry: Clone + PartialEq + Serialize + DeserializeOwned {
    fn id(&self) -> &str;
    fn class(&self) -> &EntryClass;
    fn class_mut(&mut self) -> &mut EntryClass;
    /// The chats it came from.
    fn chats(&self) -> Vec<&str>;
    /// What the model reads of it.
    fn text(&self) -> String;
    fn stays(&self) -> bool {
        self.class().now().stays_here()
    }
}

/// The memories or the pages: what is open, and in a file apart what stays here.
pub(crate) trait List: Clone + PartialEq + Default + Serialize + DeserializeOwned {
    type Item: Entry;
    const OPEN: SettingsFile<Self>;
    const KEPT: SettingsFile<Vec<Self::Item>>;
    /// The kind and the id of its versions.
    const VERSIONS: (&'static str, &'static str);
    fn items(&mut self) -> &mut Vec<Self::Item>;
}

/// Looks at the chats of `items` as they are now.
fn look<T: Entry>(dir: &Path, items: &mut [T]) {
    let from = Chats::now(dir);
    for item in items {
        let chats = item.chats().into_iter().map(|id| from.look(id));
        let chats: Vec<Option<bool>> = chats.collect();
        let gone = chats.is_empty() || chats.contains(&None);
        let class = item.class_mut();
        class.by_chat = chats.contains(&Some(true)) || (class.by_chat && gone);
    }
}

/// What `file` holds. Why it cannot be read may quote an entry, so the log only says that.
fn read<V: Default + Serialize + DeserializeOwned>(file: &SettingsFile<V>, dir: &Path) -> V {
    file.try_load(dir).unwrap_or_else(|_| {
        log::warn!("{} could not be read", file.path(dir).display());
        V::default()
    })
}

/// Both files as one list; where both have an entry, the one that stays here counts.
pub(crate) fn load<L: List>(dir: &Path) -> L {
    let mut list: L = read(&L::OPEN, dir);
    let kept = read(&L::KEPT, dir);
    let only_open = |o: &L::Item| !kept.iter().any(|k| k.id() == o.id());
    list.items().retain(only_open);
    list.items().extend(kept);
    look(dir, list.items());
    list
}

/// Changes the list as it is saved now, while nobody else does, also in another Cortex. A new entry
/// gets the class that the person chose for new content.
pub(crate) fn change<L: List, T>(
    dir: &Path,
    edit: impl FnOnce(&mut L) -> Result<T, ChatError>,
) -> Result<(L, T), ChatError> {
    let changed = one_at_a_time(&L::OPEN.path(dir), || {
        let mut before: L = load(dir);
        let mut list = before.clone();
        let made = edit(&mut list)?;
        for item in list.items() {
            let own = item.class().classification;
            let old = before.items().iter().any(|b| b.id() == item.id());
            let own = own.or((!old).then(|| crate::chat::privacy::new_artifacts(dir)));
            // Written as none, like those from before entries had a class.
            item.class_mut().classification = own.filter(|c| *c != Classification::Internal);
        }
        Ok((write(dir, &before, list)?, made))
    });
    changed.map_err(ChatError::internal)?
}

/// What is or was confidential is in its file until the open one is written: a stop in between
/// loses no entry and leaves none only in the open file.
fn write<L: List>(dir: &Path, before: &L, mut list: L) -> Result<L, ChatError> {
    look(dir, list.items());
    list.items().sort_by_key(Entry::stays);
    let was_open = L::OPEN.try_load(dir)?;
    let (kind, id) = L::VERSIONS;
    crate::chat::versions::keep(dir, kind, id, before, &list)?;
    let open = list.items().partition_point(|item| !item.stays());
    let kept = list.items().split_off(open);
    let was = match L::KEPT.try_load(dir) {
        // One that cannot be read is not written over.
        Err(_) if kept.is_empty() => Vec::new(),
        was => was?,
    };
    let mut both = kept.clone();
    let leaves = |w: &&L::Item| !kept.iter().any(|k| k.id() == w.id());
    both.extend(was.iter().filter(leaves).cloned());
    if both != was {
        L::KEPT.save(dir, &both)?;
    }
    if list != was_open {
        L::OPEN.save(dir, &list)?;
    }
    if both != kept {
        L::KEPT.save(dir, &kept)?;
    }
    list.items().extend(kept);
    Ok(list)
}

/// Puts the memories and pages where the classification of their chats says now.
pub(crate) fn settle(dir: &Path) -> Result<(), ChatError> {
    let memories = change::<super::memory::Memories, _>(dir, |_| Ok(())).map(drop);
    let pages = change::<Vec<super::knowledge::Page>, _>(dir, |_| Ok(())).map(drop);
    memories.and(pages)
}

/// [`settle`] now and then; whether it was done. What went wrong may quote one, so it is not
/// logged.
pub(crate) fn settle_or_log(dir: &Path) -> bool {
    let done = settle(dir).is_ok();
    if !done {
        log::warn!("the classes of memories and pages are not settled; it is tried again");
    }
    done
}

/// A confidential chat that was deleted.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Gone {
    id: String,
}

/// What came from one of these stays here while the chat is not there, in any version of a notebook, a
/// log or a list.
const GONE: SettingsFile<Vec<Gone>> = SettingsFile::sealed("chat/canvases/confidential-chats.json");

/// Adds to [`GONE`] those of `chats` that are confidential: before a chat goes for good, and as soon as
/// it is deleted, for the devices that have no copy of it or an older one.
pub(crate) fn remember(dir: &Path, mut chats: Vec<String>) -> Result<(), ChatError> {
    chats.retain(|id| references::saved_from_stays(dir, id) == Some(true));
    if chats.is_empty() {
        return Ok(());
    }
    let add = || {
        let mut gone = GONE.try_load(dir)?;
        chats.retain(|id| !gone.iter().any(|g| g.id == *id));
        if !chats.is_empty() {
            gone.extend(chats.into_iter().map(|id| Gone { id }));
            GONE.save(dir, &gone)?;
        }
        Ok(())
    };
    one_at_a_time(&GONE.path(dir), add).map_err(ChatError::internal)?
}

fn remember_trash(dir: &Path) -> Result<(), ChatError> {
    let trash = crate::chat::backup::list_trash(dir).into_iter();
    remember(dir, trash.map(|chat| chat.id).collect())
}

fn is_listed(dir: &Path, id: &str) -> bool {
    let listed = || GONE.try_load(dir).map(std::sync::Arc::new);
    let gone = index::kept(dir, "confidential chats", listed);
    gone.map_or(true, |gone| gone.iter().any(|g| g.id == id))
}

/// Whether what came from some chats stays here, each chat looked at once: for one reading, not to be
/// kept for the next.
pub(crate) struct Chats<'a> {
    dir: &'a Path,
    seen: std::cell::RefCell<std::collections::HashMap<String, Option<bool>>>,
}

impl<'a> Chats<'a> {
    pub(crate) fn now(dir: &'a Path) -> Self {
        let seen = Default::default();
        Chats { dir, seen }
    }

    /// Whether the chat `id` is confidential, `None` when it is not in the trash either. While it is
    /// there, what it is now counts alone. In the trash it can be older than what another device knew.
    fn look(&self, id: &str) -> Option<bool> {
        let id = store::owner_chat(id);
        let now = || {
            let stays = references::saved_from_stays(self.dir, id)?;
            Some(stays || store::is_gone(self.dir, id) && is_listed(self.dir, id))
        };
        *(self.seen.borrow_mut().entry(id.to_string())).or_insert_with(now)
    }

    /// Whether any of `chats` is confidential, or was when it was deleted.
    pub(crate) fn stay<'c>(&self, chats: impl IntoIterator<Item = &'c str>) -> bool {
        let listed = |id| is_listed(self.dir, store::owner_chat(id));
        (chats.into_iter()).any(|id| self.look(id).unwrap_or_else(|| listed(id)))
    }

    /// Remembers that a tool gave the reader of `gate` something that came from `chats`.
    pub(crate) fn gave<'c>(&self, gate: &Gate, chats: impl Iterator<Item = &'c str> + Clone) {
        if self.stay(chats.clone()) {
            gate.pass("", Classification::Confidential, ());
        }
        chats.for_each(|id| gate.gave(Given::Chat(store::owner_chat(id).to_string())));
    }
}

/// Asks, when called, whether what came from any of `chats` stays here.
pub(crate) fn asking(dir: &Path, chats: impl Iterator<Item = String>) -> Ask {
    let (dir, chats) = (dir.to_path_buf(), chats.collect::<Vec<_>>());
    Ask::new(move || Chats::now(&dir).stay(chats.iter().map(String::as_str)))
}

/// Runs `edit` on a list as if the `items` that `stays` names were not in it. Each goes back after the
/// item that it came after, or after the one before that when it is gone.
pub(crate) fn beside<L, T: Clone, R>(
    list: &mut L,
    items: fn(&mut L) -> &mut Vec<T>,
    id: fn(&T) -> &str,
    stays: impl Fn(&T) -> bool,
    edit: impl FnOnce(&mut L) -> R,
) -> R {
    let before = items(list).clone();
    items(list).retain(|item| !stays(item));
    let made = edit(list);
    let (all, mut at) = (items(list), 0);
    for item in before {
        if stays(&item) {
            all.insert(at, item);
            at += 1;
        } else if let Some(is) = all.iter().position(|i| id(i) == id(&item)) {
            at = is + 1;
        }
    }
    made
}

/// The daily backup. Deleted chats past their days go only once what came from them is settled, and
/// wait for the next start otherwise.
pub(crate) fn daily(dir: &Path) {
    crate::chat::backup::daily_and(dir, settle_or_log(dir) && remember_trash(dir).is_ok());
    if let Err(e) = super::typed::forget(dir, &[]) {
        log::warn!("the typed messages of deleted chats are forgotten later: {e}");
    }
}

/// Deletes the chat `id`, or all in the trash, for good: not before what came from them is settled.
pub(crate) fn delete_chats_forever(dir: &Path, id: Option<&str>) -> Result<(), ChatError> {
    settle(dir)?;
    remember_trash(dir)?;
    let binned = crate::chat::backup::list_trash(dir);
    let binned: Vec<String> = binned.into_iter().map(|chat| chat.id).collect();
    let deleted = crate::chat::backup::delete_forever(dir, id);
    // Also when only some of them went. What fails here is done at a later start.
    let forgotten = super::typed::forget(dir, &binned);
    Ok(deleted?).and(forgotten)
}

/// Deletes the chat `id`. A temporary one goes for good: not before its class is remembered.
pub(crate) fn delete_chat(dir: &Path, id: &str) -> Result<(), ChatError> {
    let remembered = remember(dir, vec![id.to_string()]);
    if store::load_conversation(dir, id).is_ok_and(|chat| chat.temporary) {
        remembered?;
    }
    Ok(store::delete_conversation(dir, id)?)
}

/// Puts back an earlier version, whose entries keep the class that they have now, or had last: not
/// while what is confidential now cannot be read.
pub(crate) fn restore<L: List>(dir: &Path, mut version: L) -> Result<(), ChatError> {
    let put = |list: &mut L| {
        L::KEPT.try_load(dir)?;
        let (kind, id) = L::VERSIONS;
        // The list as it is becomes the last version, so that the one before it is asked too.
        crate::chat::versions::record(dir, kind, id, list)?;
        let all = crate::chat::versions::list(dir, kind, id)?.into_iter();
        let all = all.filter_map(|v| serde_json::from_value::<L>(v.value).ok());
        let mut all: Vec<L> = all.collect();
        let mut last = |id: &str| {
            let mut entries = all.iter_mut().flat_map(|l| l.items().iter());
            entries.find(|e| e.id() == id).map(|e| e.class().clone())
        };
        for item in version.items() {
            match list.items().iter().find(|now| now.id() == item.id()) {
                Some(now) => *item.class_mut() = now.class().clone(),
                // Not new content: one with no class had none then either.
                None => {
                    let last = last(item.id());
                    *item.class_mut() = last.unwrap_or_else(|| item.class().clone());
                    item.class_mut().classification.get_or_insert_default();
                }
            }
        }
        *list = version;
        Ok(())
    };
    change(dir, put).map(drop)
}

/// The person chooses who may read the entry `id`; false when it is not in this list. A confidential
/// chat that it came from still counts while it is there.
pub(crate) fn classify<L: List>(
    dir: &Path,
    id: &str,
    to: Classification,
) -> Result<bool, ChatError> {
    let class = EntryClass {
        classification: Some(to),
        by_chat: false,
    };
    let set = |list: &mut L| {
        let item = list.items().iter_mut().find(|item| item.id() == id);
        Ok(item.map(|item| *item.class_mut() = class).is_some())
    };
    Ok(change(dir, set)?.1)
}

/// Takes out of `items` what does not come with the prompt by itself: what stays here, unless the
/// chat of `gate` does already.
pub(crate) fn set_apart<T: Entry>(dir: &Path, gate: &Gate, items: &mut Vec<T>) -> Vec<T> {
    look(dir, items);
    let apart = |item: &T| item.stays() && !gate.read_confidential();
    let (apart, along) = std::mem::take(items).into_iter().partition(apart);
    *items = along;
    apart
}

/// Remembers that the reader of `gate`, which may read it, was given `item`: by a tool, and not with
/// the prompt. What the chats it came from had read from outside counts with it.
pub(crate) fn gave<T: Entry>(gate: &Gate, item: &T) {
    gate.pass("", item.class().now(), ());
    for chat in item.chats() {
        let chat = store::owner_chat(chat);
        gate.note_chat(chat, &item.text());
        gate.gave(Given::Chat(chat.to_string()));
    }
}

#[cfg(test)]
mod gone_tests;
#[cfg(test)]
mod sync_tests;
#[cfg(test)]
mod tests;
