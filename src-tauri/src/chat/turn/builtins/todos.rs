//! The task tools (roadmap R4.9, design D3 of `project-tasks`): the model reads and changes the
//! task list of the chat's project, or the person's own outside one. The list is named by the
//! hidden `_project` argument the engine sets, never by the model. Adding, completing, changing
//! and proposing never ask; deleting meets the approval mode in the engine before it gets here.
//! Each change answers with JSON the chat draws its card from.

use std::path::Path;

use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Utc};
use cortex_artifacts::Classification::Confidential;
use serde_json::{json, Value};

use super::{err, ok, text_arg, Outcome};
use super::{ADD_TODO, COMPLETE_TODO, DELETE_TODO, LIST_TODOS, PROPOSE_TODOS, UPDATE_TODO};
use crate::chat::artifact_gate::Gate;
use crate::chat::artifacts::ArtifactStore;
use crate::chat::error::ChatError;
use crate::chat::kept_here::{beside, Chats};
use crate::chat::project_tasks::stored::{self, Author, Owner};
use crate::chat::project_tasks::{
    AddedBy, Details, List, Refusal, Status, Task, TaskEdit, TaskSource,
};
use crate::chat::store;

/// Tasks one `propose_todos` call may file.
const MAX_PROPOSALS: usize = 15;

/// A day as the model writes it: `YYYY-MM-DD`.
fn day(text: &str) -> Result<NaiveDate, ChatError> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").map_err(|_| Refusal::BadDay.given(text))
}

/// A local date and time as the model writes it (`YYYY-MM-DD HH:MM`, a `T` also read), as the
/// moment it names in `zone`.
pub(super) fn moment<Z: TimeZone>(text: &str, zone: &Z) -> Result<DateTime<Utc>, ChatError> {
    let text = text.trim().replace('T', " ");
    let short: String = text.chars().take(16).collect();
    NaiveDateTime::parse_from_str(&short, "%Y-%m-%d %H:%M")
        .ok()
        .and_then(|local| zone.from_local_datetime(&local).earliest())
        .map(|at| at.with_timezone(&Utc))
        .ok_or_else(|| Refusal::BadTime.given(&text))
}

/// When a task should remind, from `remind_at` or `remind_in_minutes`: `None` when the call
/// gives neither, `Some(None)` when it clears the reminder (an empty `remind_at`).
fn reminder(args: &Value, now: DateTime<Utc>) -> Result<Option<Option<DateTime<Utc>>>, ChatError> {
    if let Some(minutes) = args.get("remind_in_minutes").and_then(Value::as_i64) {
        if !(1..=525_600).contains(&minutes) {
            return Err(Refusal::BadMinutes.into());
        }
        return Ok(Some(Some(now + chrono::Duration::minutes(minutes))));
    }
    match args.get("remind_at").and_then(Value::as_str).map(str::trim) {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(text) => moment(text, &Local).map(|at| Some(Some(at))),
    }
}

/// The due day of a call: `None` when it gives none, `Some(None)` when it clears it.
fn due(args: &Value) -> Result<Option<Option<NaiveDate>>, ChatError> {
    match args.get("due").and_then(Value::as_str).map(str::trim) {
        None => Ok(None),
        Some("") => Ok(Some(None)),
        Some(text) => day(text).map(|d| Some(Some(d))),
    }
}

/// A task as the model and the chat's card read it: the reminder both as the moment (for the
/// window) and in local time (for the model).
fn shown(task: &Task, list: &List) -> Value {
    json!({
        "id": task.id,
        "title": task.title,
        "note": task.note,
        "due": task.due,
        "remindAt": task.remind_at,
        "remind_local": task.remind_at.map(|at| at.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()),
        "done": task.status == Status::Done,
        "next_step": list.next.as_deref() == Some(task.id.as_str()),
    })
}

/// What a turn's call acts on: the list's owner, the chat it came from and its model. To that model
/// the tasks that stay here for their chats are not in the list, unless it `may` read them.
struct Call<'a> {
    chats: Chats<'a>,
    gate: &'a Gate,
    may: bool,
    owner: Owner<'a>,
    source: Option<TaskSource>,
    model: Option<String>,
}

impl Call<'_> {
    /// Changes the list as [`stored::update`] does, for `edit` without the tasks set apart.
    fn change<T>(
        &self,
        artifacts: &ArtifactStore,
        message: &str,
        edit: impl FnOnce(&mut List) -> Result<T, ChatError>,
    ) -> Result<(T, List), ChatError> {
        let apart = |t: &Task| !self.may && self.chats.stay(t.from());
        let beside = |l: &mut List| beside(l, |l| &mut l.tasks, |t| &t.id, apart, edit);
        stored::update(artifacts, self.owner, self.author(), message, beside)
    }

    /// [`shown`], remembered as given to the model.
    fn give(&self, task: &Task, list: &List) -> Value {
        self.chats.gave(self.gate, task.from());
        shown(task, list)
    }

    fn author(&self) -> Author {
        Author::Cortex {
            model: self.model.clone(),
        }
    }

    fn whose(&self) -> String {
        match self.owner {
            Owner::Project(p) => format!("the project \"{}\"", p.name),
            Owner::Person => "the user's own list, outside any project".into(),
        }
    }
}

/// Runs the task tool `name`. The list is the one `_project` names (the person's own when it is
/// absent), as the engine set it. Each answer says what the list holds, so `gate` is asked first
/// (R5.10); that of an addition says only what the model wrote.
pub(super) fn todo(config_dir: &Path, name: &str, args: &Value, gate: &Gate) -> Outcome {
    let projects = store::load_projects(config_dir);
    let owner = match Owner::named(&projects, &text_arg(args, "_project")) {
        Ok(owner) => owner,
        Err(e) => return err(e.to_string()),
    };
    let id = text_arg(args, "_conversation");
    let chat = store::load_conversation(config_dir, &id).ok();
    let asked = args.get("confidential").and_then(Value::as_bool) == Some(true);
    let named = matches!(name, COMPLETE_TODO | UPDATE_TODO | DELETE_TODO);
    let here = gate.admits(Confidential);
    let call = Call {
        chats: Chats::now(config_dir),
        gate,
        may: here && (asked || named) || gate.read_confidential(),
        owner,
        // Also of a chat that was deleted while it answers.
        source: (!id.is_empty()).then(|| TaskSource {
            chat: id,
            title: chat.as_ref().map(|c| c.title.clone()).unwrap_or_default(),
            message: args
                .get("_message")
                .and_then(Value::as_u64)
                .and_then(|m| usize::try_from(m).ok()),
        }),
        model: chat.and_then(|c| c.model),
    };
    let artifacts = ArtifactStore::local(config_dir);
    if let Ok(Some(e)) = stored::find_whole(&artifacts, call.owner.id()) {
        let id = e.id.to_string();
        let may = || gate.pass_artifact(&id, &e.title, e.classification, ());
        if name != ADD_TODO && may().is_none() {
            return err(ChatError::from(Refusal::StaysHere).to_string());
        }
    }
    let now = Utc::now();
    let result = match name {
        LIST_TODOS => list(&artifacts, &call, args),
        ADD_TODO => add(&artifacts, &call, args, now),
        COMPLETE_TODO => complete(&artifacts, &call, args, now),
        UPDATE_TODO => update(&artifacts, &call, args, now),
        PROPOSE_TODOS => propose(&artifacts, &call, args, now),
        DELETE_TODO => delete(&artifacts, &call, args),
        _ => Err(ChatError::Internal(format!("Unknown task tool {name}."))),
    };
    match result {
        Ok(value) => ok(serde_json::to_string_pretty(&value).unwrap_or_default()),
        Err(why) => err(why.to_string()),
    }
}

fn list(artifacts: &ArtifactStore, call: &Call, args: &Value) -> Result<Value, ChatError> {
    let mut list = stored::load(artifacts, call.owner.id())?;
    let with_done = args.get("include_done").and_then(Value::as_bool) == Some(true);
    let all = list.open().count();
    list.tasks
        .retain(|t| call.may || !call.chats.stay(t.from()));
    let apart = all - list.open().count();
    let tasks: Vec<Value> = list
        .tasks
        .iter()
        .filter(|t| t.status == Status::Open || (with_done && t.status == Status::Done))
        .map(|t| call.give(t, &list))
        .collect();
    let waiting = list
        .tasks
        .iter()
        .filter(|t| t.status == Status::Proposed)
        .count();
    let mut out = json!({
        "list_of": call.whose(),
        "tasks": tasks,
        "proposals_waiting_for_the_user": waiting,
        "note": if list.next_step().is_none() { "The user has not chosen a next step." } else { "" },
    });
    if apart > 0 && call.gate.admits(Confidential) {
        out["confidential_not_shown"] = json!(format!("{apart} more tasks are confidential. Only when the user asks for them, list again with confidential true: the chat then stays on this computer and changes no more tasks."));
    }
    Ok(out)
}

fn add(
    artifacts: &ArtifactStore,
    call: &Call,
    args: &Value,
    now: DateTime<Utc>,
) -> Result<Value, ChatError> {
    let details = Details {
        note: text_arg(args, "note"),
        due: due(args)?.flatten(),
        remind_at: reminder(args, now)?.flatten(),
        source: call.source.clone(),
    };
    let by = AddedBy::Cortex {
        model: call.model.clone(),
    };
    let (id, list) = call.change(artifacts, "Added", |list| {
        list.add(&text_arg(args, "title"), details, by, now)
    })?;
    let task = list.get(&id).map(|t| shown(t, &list));
    let reminds = task.as_ref().is_some_and(|t| !t["remindAt"].is_null());
    Ok(json!({
        "list": call.owner.id(),
        "task": task,
        "note": if reminds {
            "Added. The user gets a notification at that time; nothing else runs. Confirm in one short sentence."
        } else {
            "Added to the task list. Confirm in one short sentence."
        },
    }))
}

fn complete(
    artifacts: &ArtifactStore,
    call: &Call,
    args: &Value,
    now: DateTime<Utc>,
) -> Result<Value, ChatError> {
    let id = text_arg(args, "id");
    let done = args.get("done").and_then(Value::as_bool) != Some(false);
    let message = if done { "Completed" } else { "Reopened" };
    let (_, list) = call.change(artifacts, message, |list| list.set_done(&id, done, now))?;
    Ok(json!({ "list": call.owner.id(), "task": list.get(&id).map(|t| call.give(t, &list)) }))
}

fn update(
    artifacts: &ArtifactStore,
    call: &Call,
    args: &Value,
    now: DateTime<Utc>,
) -> Result<Value, ChatError> {
    let id = text_arg(args, "id");
    let field = |key: &str| args.get(key).and_then(Value::as_str).map(str::to_string);
    let edit = TaskEdit {
        title: field("title"),
        note: field("note"),
        due: due(args)?,
        remind_at: reminder(args, now)?,
    };
    let suggest = args.get("next_step").and_then(Value::as_bool) == Some(true);
    if edit == TaskEdit::default() && !suggest {
        return Err(Refusal::NoChange.into());
    }
    let (_, list) = call.change(artifacts, "Changed", |list| {
        if edit != TaskEdit::default() {
            list.edit(&id, edit, now)?;
            list.came_from(&id, call.source.as_ref().map(|s| s.chat.as_str()));
        }
        if suggest {
            list.suggest_next(&id)?;
        }
        Ok(())
    })?;
    Ok(json!({
        "list": call.owner.id(),
        "task": list.get(&id).map(|t| call.give(t, &list)),
        "suggestedNext": suggest,
        "note": if suggest {
            "Suggested as the next step. It is not the next step until the user accepts it on the Tasks tab; say so."
        } else {
            ""
        },
    }))
}

fn propose(
    artifacts: &ArtifactStore,
    call: &Call,
    args: &Value,
    now: DateTime<Utc>,
) -> Result<Value, ChatError> {
    let wanted: Vec<&Value> = args
        .get("tasks")
        .and_then(Value::as_array)
        .map(|a| a.iter().take(MAX_PROPOSALS).collect())
        .unwrap_or_default();
    if wanted.is_empty() {
        return Err(Refusal::NoProposals.into());
    }
    let mut parsed = Vec::new();
    for task in wanted {
        let details = Details {
            note: text_arg(task, "note"),
            due: due(task)?.flatten(),
            remind_at: None,
            source: call.source.clone(),
        };
        parsed.push((text_arg(task, "title"), details));
    }
    let model = call.model.clone();
    let (ids, _) = call.change(artifacts, "Proposed", |list| {
        Ok(parsed
            .into_iter()
            .filter_map(|(title, details)| list.propose(&title, details, model.clone(), now))
            .collect::<Vec<String>>())
    })?;
    if ids.is_empty() {
        return Ok(json!({
            "list": call.owner.id(),
            "proposed": ids,
            "note": "Nothing proposed: these tasks are already in the list or the user declined them. Do not propose them again.",
        }));
    }
    Ok(json!({
        "list": call.owner.id(),
        "proposed": ids,
        "note": "Proposed. The chat shows them for the user to accept; they are not in the list yet. Do not repeat the list of tasks: say in one short sentence that they can pick which to add.",
    }))
}

fn delete(artifacts: &ArtifactStore, call: &Call, args: &Value) -> Result<Value, ChatError> {
    let id = text_arg(args, "id");
    let (task, _) = call.change(artifacts, "Deleted", |list| list.remove(&id))?;
    call.chats.gave(call.gate, task.from());
    Ok(json!({ "list": call.owner.id(), "deleted": { "id": task.id, "title": task.title } }))
}

/// The six task tools, offered in every chat that keeps what it does (not a temporary one).
pub(in crate::chat::turn) fn todo_tools() -> Vec<crate::chat::tools::ChatTool> {
    use super::schemas::tool;
    let when = json!({ "type": "string", "description": "Reminder: local date and time, YYYY-MM-DD HH:MM. The user gets a desktop notification then; nothing else runs. Empty removes it." });
    let in_minutes = json!({ "type": "integer", "minimum": 1, "description": "Reminder this many minutes from now, instead of remind_at (\"in 20 minutes\")." });
    let due = json!({ "type": "string", "description": "The day it is due, YYYY-MM-DD. Empty removes it." });
    let note = json!({ "type": "string", "description": "Details, if the user gave any." });
    let id = json!({ "type": "string", "description": "The task's id, from list_todos." });
    vec![
        tool(
            LIST_TODOS,
            "The user's task list: this project's tasks in a project chat, otherwise their own \
             list. Use it before completing or changing a task (to get its id) and when they ask \
             what there is to do or what comes next.",
            json!({
                "type": "object",
                "properties": { "include_done": { "type": "boolean", "description": "Also the tasks already done." },
                    "confidential": { "type": "boolean", "description": "Also the confidential tasks, when the user asks for them." } }
            }),
        ),
        tool(
            ADD_TODO,
            "Add a task the USER will do to their task list, or a reminder (\"remind me to call \
             Rui tomorrow at 9\": a task with remind_at). A reminder only notifies the user at \
             that time. Use it when they ask to add a task or to be reminded; for several tasks \
             taken from a conversation or a plan, use propose_todos instead.",
            json!({
                "type": "object",
                "properties": {
                    "title": { "type": "string", "description": "What to do, in a few words, in the user's language." },
                    "due": due,
                    "remind_at": when,
                    "remind_in_minutes": in_minutes,
                    "note": note
                },
                "required": ["title"]
            }),
        ),
        tool(
            COMPLETE_TODO,
            "Mark a task of the list as done when the user says it is done, or open it again \
             with done false.",
            json!({
                "type": "object",
                "properties": { "id": id, "done": { "type": "boolean", "description": "False opens it again. Default true." } },
                "required": ["id"]
            }),
        ),
        tool(
            UPDATE_TODO,
            "Change a task: its title, note, due day or reminder. With next_step true, suggest \
             it as the project's next step: the user decides, you never set it.",
            json!({
                "type": "object",
                "properties": {
                    "id": id,
                    "title": { "type": "string" },
                    "due": due,
                    "remind_at": when,
                    "remind_in_minutes": in_minutes,
                    "note": note,
                    "next_step": { "type": "boolean", "description": "Suggest this task as the next step." }
                },
                "required": ["id"]
            }),
        ),
        tool(
            PROPOSE_TODOS,
            "Propose tasks for the user to accept, when they ask to turn this conversation, a \
             plan or notes into tasks (\"turn this into tasks\"). Call it once with all of them. \
             They are shown in the chat and enter the list only when the user accepts them.",
            json!({
                "type": "object",
                "properties": {
                    "tasks": {
                        "type": "array",
                        "maxItems": MAX_PROPOSALS,
                        "items": {
                            "type": "object",
                            "properties": {
                                "title": { "type": "string", "description": "What to do, starting with a verb, in the user's language." },
                                "due": due,
                                "note": note
                            },
                            "required": ["title"]
                        }
                    }
                },
                "required": ["tasks"]
            }),
        ),
        tool(
            DELETE_TODO,
            "Delete a task from the list for good, when the user asks to remove it. A task that \
             was done is completed with complete_todo, not deleted.",
            json!({ "type": "object", "properties": { "id": id }, "required": ["id"] }),
        ),
    ]
}
