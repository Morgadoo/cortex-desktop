//! Routines that sent messages or acted on websites by themselves while "Allow changes" let them
//! (change `automatic-scope-unattended`, D6). That has a switch of its own now, so the app finds
//! them once, at start, in the activity log, and asks their person instead of going quiet.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use tauri::AppHandle;

use super::Task;
use crate::chat::audit::{self, Entry, Kind, Outcome};
use crate::chat::store::owner_chat;
use crate::chat::tools::went_outside;

impl Task {
    /// Whether its person still has to say if it may send messages and act on websites by itself.
    /// Until then a step that does waits for them, whatever the routine does with its others.
    pub(in crate::chat) fn needs_choice(&self, config_dir: &Path) -> bool {
        self.act_outside_asked == Some(true)
            && self.act_outside.is_none()
            && self.allow_changes
            && !crate::settings::always_ask_to_send(config_dir)
    }
}

/// Finds the routines that need an answer and tells their person, once for each routine.
pub(super) async fn ask(app: &AppHandle) {
    let Ok(config_dir) = crate::settings::get_config_dir(app) else {
        return;
    };
    let dir = config_dir.clone();
    let found = tokio::task::spawn_blocking(move || find(&dir));
    let found = found.await.unwrap_or_default();
    let ui_text = crate::chat::ui_language::shown_text(&config_dir);
    if let Some((title, body)) = notice(&found, &ui_text) {
        crate::chat::engine::notify(app, &title, &body);
    }
}

/// The titles of the routines that `find` found, as a notification.
fn notice(found: &[String], ui_text: &impl Fn(&str) -> String) -> Option<(String, String)> {
    match found {
        [] => None,
        [title] => Some((
            title.clone(),
            ui_text("It used to send messages or act on websites by itself. Open Routines and choose whether it still may."),
        )),
        several => Some((
            ui_text("Routines that need your answer: {0}").replace("{0}", &several.len().to_string()),
            ui_text("They used to send messages or act on websites by themselves. Open Routines and choose whether they still may."),
        )),
    }
}

/// Reads the activity log for the routines it was not read for yet, and keeps the result with each.
/// The titles of those that need an answer.
fn find(config_dir: &Path) -> Vec<String> {
    let new =
        |t: &Task| t.allow_changes && t.act_outside.is_none() && t.act_outside_asked.is_none();
    let since = super::load(config_dir);
    let Some(since) = since.iter().filter(|t| new(t)).map(|t| t.created_at).min() else {
        return Vec::new();
    };
    let log = Runs::read(&audit::entries(config_dir, Some(since)));
    // Loaded again: the log may be long, and the page may have saved a routine meanwhile.
    let mut tasks = super::load(config_dir);
    let mut found = Vec::new();
    for task in tasks.iter_mut().filter(|t| new(t)) {
        task.act_outside_asked = Some(log.went_outside(task));
        if task.needs_choice(config_dir) {
            found.push(task.title.clone());
        }
    }
    match super::store(config_dir, &tasks) {
        Ok(()) => found,
        Err(e) => {
            log::warn!("could not save which routines need an answer: {e}");
            Vec::new()
        }
    }
}

/// What the activity log says of the routines' runs.
#[derive(Default)]
struct Runs {
    /// The chats where each routine ran.
    chats: HashSet<(String, String)>,
    /// The routines that sent something or acted on a website without a card, or may have.
    outside: HashSet<String>,
}

impl Runs {
    fn read(log: &[Entry]) -> Self {
        let mut read = Self::default();
        // The run going on in each chat. A follow-up works in a chat of the person's own.
        let mut running: HashMap<&str, &str> = HashMap::new();
        // The calls that a person approved, which come before the call itself.
        let mut approved: HashSet<(&str, &str)> = HashSet::new();
        for entry in log {
            let chat = owner_chat(&entry.conversation);
            let tool = entry.tool.as_str();
            match (entry.kind, entry.outcome) {
                (Kind::AgentRun, outcome) => {
                    let Some(task) = entry.run.as_deref() else {
                        continue;
                    };
                    running.retain(|_, running| *running != task);
                    if outcome == Outcome::Started {
                        running.insert(chat, task);
                        read.chats.insert((task.into(), chat.into()));
                    }
                }
                (Kind::Approval, Outcome::Approved | Outcome::ApprovedAlways) => {
                    approved.insert((chat, tool));
                }
                (Kind::Tool, _) => {
                    let asked = approved.remove(&(chat, tool));
                    let Some(task) = running.get(chat).filter(|_| !asked) else {
                        continue;
                    };
                    // One that cannot be told counts: a question costs a click, a message that is
                    // not sent costs more.
                    if went_outside(tool, &entry.arguments).unwrap_or(true) {
                        read.outside.insert((*task).into());
                    }
                }
                _ => {}
            }
        }
        read
    }

    /// Whether `task` sent or acted on a website by itself, as far as the log can tell. A run that
    /// is not there any more may have.
    fn went_outside(&self, task: &Task) -> bool {
        let runs = task.runs.iter().map(|run| run.conversation_id.as_str());
        let mut chats = runs.chain(task.last_conversation.as_deref());
        self.outside.contains(&task.id)
            || chats.any(|chat| {
                !chat.is_empty() && !self.chats.contains(&(task.id.clone(), chat.into()))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn routine(id: &str, chats: &[&str]) -> Task {
        let runs = chats.iter().map(
            |chat| json!({ "conversationId": chat, "at": "2026-12-01T08:00:00Z", "status": "ok" }),
        );
        serde_json::from_value(json!({
            "id": id, "title": id, "prompt": "Work", "allowChanges": true,
            "frequency": { "kind": "daily", "time": "08:00" },
            "createdAt": "2026-11-01T08:00:00Z", "runs": runs.collect::<Vec<_>>(),
        }))
        .unwrap()
    }

    fn run(dir: &Path, task: &str, chat: &str, outcome: Outcome) {
        let trigger = cortex_artifacts::RunTrigger::Schedule;
        audit::agent_run(dir, task, task, None, chat, trigger, outcome, None);
    }

    fn log(dir: &Path, kind: Kind, outcome: Outcome, chat: &str, tool: &str, arguments: &str) {
        let arguments = arguments.to_string();
        audit::record(
            dir,
            Entry {
                arguments,
                ..Entry::new(kind, outcome, chat, tool)
            },
        );
    }

    /// Whether a routine whose one run made `calls` needs an answer.
    fn needs(calls: &[(&str, Value)]) -> bool {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        super::super::store(dir, &[routine("t1", &["c1"])]).unwrap();
        run(dir, "t1", "c1", Outcome::Started);
        for (tool, input) in calls {
            let input = input
                .as_str()
                .map_or_else(|| input.to_string(), str::to_string);
            log(dir, Kind::Tool, Outcome::Ok, "c1", tool, &input);
        }
        run(dir, "t1", "c1", Outcome::Done);
        find(dir) == ["t1"]
    }

    #[test]
    fn a_routine_that_sent_or_acted_on_a_website_needs_an_answer() {
        let post = json!({ "url": "https://a.example", "method": "POST", "body": "x" });
        let acts = json!({ "url": "https://a.example", "steps": [] });
        assert!(needs(&[(
            "mcp-mail__send_email",
            json!({ "to": "a@b.example" })
        )]));
        assert!(needs(&[("browser__fetch", post.clone())]));
        assert!(needs(&[("browser_act", acts)]));
        assert!(needs(&[(
            "computer__computer",
            json!({ "action": "click" })
        )]));
        // What the log kept is cut before the method.
        assert!(needs(&[("browser__fetch", json!(post.to_string()[..20]))]));
        assert!(!needs(&[]));
        assert!(!needs(&[
            (
                "filesystem__fs_write",
                json!({ "path": "a.md", "content": "send_email" })
            ),
            ("bash__run", json!("{\"command\": \"make")),
            ("browser__fetch", json!({ "url": "https://a.example" })),
            ("computer__computer", json!({ "action": "screenshot" })),
            ("email__read_message", json!({ "id": "1" })),
            ("web_search", json!({ "query": "x" })),
        ]));
    }

    #[test]
    fn a_step_that_was_approved_is_not_one_it_did_by_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let send = "mcp-mail__send_email";
        let tasks = ["asked", "worker", "chat"].map(|id| routine(id, &[id]));
        super::super::store(dir, &tasks).unwrap();
        let worker = crate::chat::store::worker_id("worker");
        for task in ["asked", "worker", "chat"] {
            run(dir, task, task, Outcome::Started);
        }
        log(dir, Kind::Approval, Outcome::Approved, "asked", send, "{}");
        log(dir, Kind::Tool, Outcome::Ok, "asked", send, "{}");
        log(dir, Kind::Tool, Outcome::Ok, &worker, send, "{}");
        run(dir, "chat", "chat", Outcome::Done);
        // The person, in the chat that the run continued.
        log(dir, Kind::Tool, Outcome::Ok, "chat", send, "{}");
        assert_eq!(find(dir), ["worker"]);
    }

    /// The log is read once for each routine, and a routine made since needs nothing.
    #[test]
    fn the_question_comes_once_and_goes_with_the_answer() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        // Its run is no longer in the log, or never was.
        let mut quiet = routine("quiet", &["c9"]);
        quiet.allow_changes = false;
        super::super::store(dir, &[routine("t1", &["c1"]), quiet]).unwrap();
        super::super::save(dir, routine("new", &[])).unwrap();
        assert_eq!(find(dir), ["t1"]);
        assert!(find(dir).is_empty());
        let saved = |id: &str| {
            super::super::load(dir)
                .into_iter()
                .find(|t| t.id == id)
                .unwrap()
        };
        assert!(saved("t1").needs_choice(dir) && !saved("new").needs_choice(dir));
        // Pausing it is no answer, whatever the page sends back.
        let mut paused = saved("t1");
        (paused.enabled, paused.act_outside_asked) = (false, None);
        super::super::save(dir, paused).unwrap();
        assert!(saved("t1").needs_choice(dir));
        // With every such step asked about, there is nothing to choose.
        let account = dir.join("accounts/local");
        std::fs::create_dir_all(&account).unwrap();
        let settings = account.join("settings.json");
        std::fs::write(&settings, r#"{"always_ask_to_send": true}"#).unwrap();
        assert!(!saved("t1").needs_choice(dir));
        std::fs::remove_file(settings).unwrap();
        for answer in [false, true] {
            let mut answered = saved("t1");
            answered.act_outside = Some(answer);
            super::super::save(dir, answered).unwrap();
            assert!(!saved("t1").needs_choice(dir));
        }
        // A version from before the question does not take the answer back.
        super::super::save(dir, routine("t1", &["c1"])).unwrap();
        assert_eq!(saved("t1").act_outside, Some(true));
    }

    #[test]
    fn one_notification_says_which_or_how_many() {
        let same = |text: &str| text.to_string();
        assert_eq!(notice(&[], &same), None);
        assert_eq!(notice(&["Brief".into()], &same).unwrap().0, "Brief");
        let several = notice(&["Brief".into(), "Mail".into()], &same).unwrap();
        assert_eq!(several.0, "Routines that need your answer: 2");
    }
}
