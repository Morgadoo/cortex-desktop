//! What a person can change about a chat while it is answering. A turn keeps the chat as it read
//! it and saves all of it, so each of these is written only when the writer changed it: a value
//! it merely held leaves the one on disk, which may be newer.

use std::sync::Mutex;

use serde::Deserialize;

use super::*;

/// The values a chat had when it was last read or saved; nothing for one never saved.
#[derive(Debug, Default)]
pub struct Seen(Mutex<Option<Box<Settings>>>);

impl Clone for Seen {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.lock().clone()))
    }
}

impl Seen {
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Box<Settings>>> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Declares [`Settings`] and how it is kept. The fields of one group change together.
macro_rules! settings {
    ($([$($field:ident: $type:ty),+])+) => {
        #[derive(Debug, Clone, Deserialize)]
        #[serde(rename_all = "camelCase", default)]
        struct Settings {
            $($($field: $type,)+)+
        }

        impl Settings {
            fn of(chat: &Conversation) -> Self {
                Self { $($($field: chat.$field.clone(),)+)+ }
            }

            /// Puts into `chat` what is on `disk` and differs, for each group `chat` still
            /// holds as `self` saw it.
            fn keep(&self, disk: Self, chat: &mut std::borrow::Cow<'_, Conversation>) {
                $(
                    if true $(&& chat.$field == self.$field)+ && !(true $(&& disk.$field == self.$field)+) {
                        $(chat.to_mut().$field = disk.$field;)+
                    }
                )+
            }
        }
    };
}

settings! {
    [title: String, greeting_title: bool, stand_in_title: bool]
    [model: Option<String>, chosen_model: Option<String>]
    [pinned: bool]
    [unread: bool]
    [temporary: bool]
    [archived: bool]
    [tags: Vec<String>]
    [project_id: Option<String>]
    [share_with_project: bool]
    [confidential: bool]
    [folders: Vec<String>]
    [params: ChatParams]
    [ratings: Vec<(usize, i8)>]
    [rating_reasons: Vec<(usize, String)>]
    [bookmarks: Vec<(usize, String)>]
}

impl Default for Settings {
    /// What a file that does not name a value holds: that of a new chat.
    fn default() -> Self {
        Self::of(&Conversation::new(String::new(), None, None))
    }
}

/// Remembers what `chat` holds now as what its next save compares with.
pub(super) fn saw(chat: &Conversation) {
    *chat.seen.lock() = Some(Box::new(Settings::of(chat)));
}

/// Leaves in `chat`, about to be written over `path`, what somebody else changed there.
pub(super) fn keep_newer(path: &Path, chat: &mut std::borrow::Cow<'_, Conversation>) {
    let Some(seen) = chat.seen.lock().clone() else {
        return;
    };
    if let Some(disk) = read_json::<Settings>(path) {
        seen.keep(disk, chat);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    /// A change a person makes: read the chat, change it, save it.
    fn person(dir: &Path, change: impl FnOnce(&mut Conversation)) {
        let mut chat = load_conversation(dir, "chat").unwrap();
        change(&mut chat);
        save_conversation(dir, &chat).unwrap();
    }

    fn turn_starts(dir: &Path) -> Conversation {
        let mut chat = Conversation::new("chat".into(), None, Some("local/first".into()));
        chat.folders = vec!["/a".into()];
        chat.temporary = true;
        save_conversation(dir, &chat).unwrap();
        let mut turn = load_conversation(dir, "chat").unwrap();
        turn.model = Some("local/asked".into());
        save_conversation(dir, &turn).unwrap();
        turn
    }

    #[test]
    fn what_a_person_changes_during_a_reply_stays_after_the_turn_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut turn = turn_starts(dir);
        person(dir, |c| {
            c.share_with_project = false;
            c.folders.clear();
            c.temporary = false;
            c.title = "Mine".into();
            c.pinned = true;
            c.archived = true;
            c.tags = vec!["tag".into()];
            c.project_id = Some("p".into());
            c.params.instructions = "short".into();
            c.ratings.push((1, -1));
            c.rating_reasons.push((1, "wrong".into()));
            c.bookmarks.push((1, "this".into()));
            c.model = Some("local/picked".into());
        });
        // The turn saves twice: what it still holds as it was never comes back.
        for _ in 0..2 {
            turn.updated_at = Utc::now();
            save_conversation(dir, &turn).unwrap();
        }
        let saved = load_conversation(dir, "chat").unwrap();
        assert!(!saved.share_with_project && !saved.temporary && saved.folders.is_empty());
        assert!(saved.pinned && saved.archived);
        assert_eq!(saved.title, "Mine");
        assert_eq!(saved.tags, ["tag"]);
        assert_eq!(saved.project_id.as_deref(), Some("p"));
        assert_eq!(saved.params.instructions, "short");
        assert_eq!(saved.ratings, [(1, -1)]);
        assert_eq!(saved.rating_reasons, [(1, "wrong".into())]);
        assert_eq!(saved.bookmarks, [(1, "this".into())]);
        assert_eq!(saved.model.as_deref(), Some("local/picked"));
        // Picked back to what the chat had before the reply began: still the person's.
        person(dir, |c| c.model = Some("local/first".into()));
        save_conversation(dir, &turn).unwrap();
        let saved = load_conversation(dir, "chat").unwrap();
        assert_eq!(saved.model.as_deref(), Some("local/first"));
    }

    #[test]
    fn what_the_turn_changes_itself_is_written_and_stays_narrow() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut turn = turn_starts(dir);
        // Read before the turn marked the chat, saved after it.
        let mut stale = load_conversation(dir, "chat").unwrap();
        turn.confidential = true;
        turn.unread = true;
        save_conversation(dir, &turn).unwrap();
        stale.pinned = true;
        save_conversation(dir, &stale).unwrap();
        save_conversation(dir, &turn).unwrap();
        let saved = load_conversation(dir, "chat").unwrap();
        assert!(saved.confidential && saved.unread && saved.pinned);
    }

    /// A bookmark or a rating is set while a reply saves its steps: neither takes the other back.
    #[test]
    fn a_change_a_person_makes_never_takes_back_what_a_reply_saved() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut turn = turn_starts(dir);
        let ended = std::sync::atomic::AtomicBool::new(false);
        let lost = std::thread::scope(|s| {
            s.spawn(|| {
                let mut on = false;
                while !ended.load(std::sync::atomic::Ordering::Relaxed) {
                    on = !on;
                    edit_conversation::<_, StoreError>(dir, "chat", |c| {
                        c.pinned = on;
                        Ok(())
                    })
                    .unwrap();
                    std::thread::sleep(std::time::Duration::from_micros(200));
                }
            });
            let mut lost = 0;
            for i in 0..300 {
                turn.messages.push(Message::assistant(format!("Step {i}")));
                save_conversation(dir, &turn).unwrap();
                std::thread::sleep(std::time::Duration::from_micros(300));
                let saved = load_conversation(dir, "chat").unwrap();
                lost += usize::from(saved.messages.len() < turn.messages.len());
            }
            ended.store(true, std::sync::atomic::Ordering::Relaxed);
            lost
        });
        assert_eq!(lost, 0, "saves a person's change took back");
    }

    #[test]
    fn a_change_that_is_refused_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        turn_starts(dir);
        let refused = edit_conversation::<(), StoreError>(dir, "chat", |c| {
            c.pinned = true;
            Err(StoreError::NotFound {
                kind: "message",
                id: "9".into(),
            })
        });
        assert!(refused.is_err());
        assert!(!load_conversation(dir, "chat").unwrap().pinned);
    }
}
