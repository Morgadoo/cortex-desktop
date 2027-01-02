//! Background commands for coding sessions, as in Vibe Desktop's integrated terminal.
//!
//! A dev server, a watcher or a long test run keeps going while the conversation goes on. Each
//! runs in the session's folder through the shell, its output (stdout and stderr, interleaved)
//! kept in a ring buffer; the user follows it in the Terminal panel and the model reads it with
//! `terminal_read`. Commands stop when asked, and all of them when the app quits.

use crate::chat::error::ChatError;
use crate::chat::packages::Words;
use crate::support::child::gone;
use crate::tools::connectors::bash::Isolated;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, BufReader};

use cortex_kernel::tool::ChatTool;
use cortex_machines::task_shell::Keeper;

pub const START: &str = "terminal_start";
pub const READ: &str = "terminal_read";
pub const STOP: &str = "terminal_stop";

/// Characters of output kept per command.
const OUTPUT_CHARS: usize = 64_000;
/// The longest one `terminal_read` waits for a command to end, in seconds.
pub(crate) const MAX_WAIT_SECS: u64 = 600;
/// Commands running at once, across conversations.
const MAX_RUNNING: usize = 8;

/// Where a background command stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CommandStatus {
    Running,
    /// It ended by itself; its exit code is kept.
    Exited,
    /// The user or the app stopped it.
    Stopped,
}

impl CommandStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Exited => "exited",
            Self::Stopped => "stopped",
        }
    }
}

impl std::fmt::Display for CommandStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandView {
    pub id: String,
    pub conversation_id: String,
    pub command: String,
    pub started_at: DateTime<Utc>,
    pub status: CommandStatus,
    pub exit_code: Option<i32>,
    pub output: String,
    /// Started by the user with a code task's local settings (setup, Run, Tests, the Terminal
    /// panel of a task's chat): its output is the user's, never given to the model.
    pub private: bool,
}

struct Running {
    view: CommandView,
    kill: Option<tokio::sync::oneshot::Sender<()>>,
    pid: Option<u32>,
    /// The grants of the chat under which the model started it (`without_isolation`, on this
    /// computer; `change_folder`, in that folder): it stops when the person takes one back.
    grants: Vec<&'static str>,
    /// What ends it when it runs isolated.
    keeper: Option<Arc<Keeper>>,
    /// Its output is still being read from the file it writes to.
    followed: bool,
}

/// How a command is started, and with it who ends it.
enum Runs {
    /// On this computer; its process group is stopped, also when the app quits.
    Here,
    /// On this computer, writing to the file at this path by these two handles. It goes on when
    /// this process ends.
    Detached(std::path::PathBuf, std::fs::File, std::fs::File),
    Isolated(Arc<Keeper>, Option<Words>),
}

fn piped(child: &mut tokio::process::Command) -> &mut tokio::process::Command {
    child.stdout(Stdio::piped()).stderr(Stdio::piped())
}

/// The background commands while the app runs, by id. Kept in the app's state:
/// `state.part::<Terminals>()`.
#[derive(Default)]
pub struct Terminals(Mutex<HashMap<String, Running>>);

impl Terminals {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<String, Running>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn append(&self, id: &str, text: &str) {
        if let Some(r) = self.lock().get_mut(id) {
            r.view.output.push_str(text);
            let len = r.view.output.chars().count();
            if len > OUTPUT_CHARS {
                r.view.output = r.view.output.chars().skip(len - OUTPUT_CHARS).collect();
            }
        }
    }
}

/// How long a command that ended waits for its last lines: a job it left on this computer can keep
/// its output open.
const LAST_LINES: std::time::Duration = std::time::Duration::from_secs(1);

const USE_THE_SHELL: &str = "For short commands use the regular shell tool.";

/// A chat whose Shell is switched off is offered no shell tool, only these: its model then has
/// to be told that this one runs short commands too, or it says it cannot delete or move a file.
pub(crate) fn say_if_only_shell(tools: &mut [ChatTool]) {
    if tools
        .iter()
        .any(|t| t.connector_id.as_deref() == Some("bash") && t.tool_name == "run")
    {
        return;
    }
    for start in tools.iter_mut().filter(|t| t.name == START) {
        start.description = start.description.replace(
            USE_THE_SHELL,
            "This is also how you run any short command, such as deleting, moving or renaming \
             a file or running a script: there is no other command tool here. Read its output \
             and exit code with terminal_read. Where a command needs the user's permission the \
             app asks them itself, so call the tool instead of saying you cannot do it.",
        );
    }
}

/// The tools over background commands; in a chat's Code folder (`folder`) one can also ask for
/// this computer.
pub(crate) fn definitions(folder: bool) -> Vec<ChatTool> {
    let tool =
        |name: &str, description: &str, parameters: serde_json::Value, read_only: bool| ChatTool {
            name: name.into(),
            description: description.into(),
            parameters,
            connector_id: None,
            tool_name: name.into(),
            read_only,
        };
    let mut start = json!({ "type": "object", "properties": { "command": { "type": "string" } }, "required": ["command"] });
    let mut about = format!(
        "Start a long-running command in the background in the session's folder: a dev \
         server, a watcher, a long build or test run. It keeps running while you work; read its \
         output with terminal_read. Give `git push` a command of its own, without `cd`. \
         {USE_THE_SHELL}"
    );
    if folder {
        use crate::tools::connectors::bash;
        start["properties"][bash::ON_COMPUTER] = bash::on_computer_property();
        about.push_str(" It runs isolated, with no network: a server the user opens in a browser needs `on_computer`.");
    }
    vec![
        tool(START, &about, start, false),
        tool(
            READ,
            "Read the latest output and status of a background command. With `wait`, it answers as \
             soon as the command ends, or after that many seconds: use it instead of `sleep` when \
             you need the result to go on.",
            json!({ "type": "object", "properties": { "id": { "type": "string" }, "chars": { "type": "integer", "default": 4000 }, "wait": { "type": "integer", "minimum": 0, "maximum": MAX_WAIT_SECS, "default": 0 } }, "required": ["id"] }),
            true,
        ),
        tool(
            STOP,
            "Stop a background command.",
            json!({ "type": "object", "properties": { "id": { "type": "string" } }, "required": ["id"] }),
            false,
        ),
    ]
}

impl Terminals {
    /// Starts the `command` a person typed, in `dir` for `conversation_id`, with the variables the
    /// app has, as in their own terminal, and `env` added (a code task's ports and its env files'
    /// variables); returns its id. A `private` command's output is kept from the model
    /// ([`Terminals::for_model`]). What the model or a repository asks for goes to
    /// [`Terminals::start_process`], with a clean list of variables.
    pub fn start(
        self: &Arc<Self>,
        conversation_id: &str,
        dir: &str,
        command: &str,
        env: &[(String, String)],
        private: bool,
    ) -> Result<String, ChatError> {
        #[cfg(windows)]
        let mut child = tokio::process::Command::new("cmd");
        #[cfg(windows)]
        child.args(["/C", command.trim()]);
        #[cfg(not(windows))]
        let mut child = tokio::process::Command::new("sh");
        #[cfg(not(windows))]
        child.args(["-c", command.trim()]);
        child.current_dir(dir).envs(env.iter().map(|(k, v)| (k, v)));
        self.start_process(conversation_id, command, child, private)
    }

    /// Starts `child`, which runs `command`, so that it outlives this process (change `harness-uplift-1`),
    /// for a run inside a disposable container whose task wants a server left running. Its
    /// output goes to a file, not to pipes this process holds: when the run ends, a server on
    /// pipes stays alive but fails at its next line of log, and stops answering.
    pub(crate) fn start_detached(
        self: &Arc<Self>,
        conversation_id: &str,
        command: &str,
        child: tokio::process::Command,
    ) -> Result<String, ChatError> {
        let failed = |e: std::io::Error| ChatError::Invalid(format!("Could not start it: {e}"));
        let log = std::env::temp_dir().join(format!(
            "cortex-background-{}.log",
            &uuid::Uuid::new_v4().to_string()[..8]
        ));
        let out = std::fs::File::create(&log).map_err(failed)?;
        let err = out.try_clone().map_err(failed)?;
        self.spawn(
            conversation_id,
            command,
            child,
            false,
            Runs::Detached(log, out, err),
        )
    }

    /// Starts `isolated`, which runs `command` (as the Terminal panel shows it), as
    /// [`Self::start_process`] does. It stops with everything it started.
    pub(crate) fn start_isolated(
        self: &Arc<Self>,
        conversation_id: &str,
        command: &str,
        isolated: Isolated,
    ) -> Result<String, ChatError> {
        let Isolated {
            process,
            keeper,
            words,
        } = isolated;
        let runs = Runs::Isolated(keeper, words);
        self.spawn(conversation_id, command, process, false, runs)
    }

    /// Starts `child`, which runs `command` (as the Terminal panel shows it), on this computer. Its
    /// output is kept, and it stops with its process group.
    pub(crate) fn start_process(
        self: &Arc<Self>,
        conversation_id: &str,
        command: &str,
        child: tokio::process::Command,
        private: bool,
    ) -> Result<String, ChatError> {
        self.spawn(conversation_id, command, child, private, Runs::Here)
    }

    /// Starts `child` and keeps its output: read from its pipes, or from the file it writes to.
    fn spawn(
        self: &Arc<Self>,
        conversation_id: &str,
        command: &str,
        mut child: tokio::process::Command,
        private: bool,
        runs: Runs,
    ) -> Result<String, ChatError> {
        let command = command.trim();
        if command.is_empty() {
            return Err(ChatError::Invalid("Give the command to run.".into()));
        }
        if self
            .lock()
            .values()
            .filter(|r| r.view.status == CommandStatus::Running)
            .count()
            >= MAX_RUNNING
        {
            return Err(ChatError::Invalid(format!(
                "{MAX_RUNNING} commands are already running; stop one first."
            )));
        }
        let child = child
            .env("FORCE_COLOR", "0")
            .env("NO_COLOR", "1")
            .stdin(Stdio::null());
        // An isolated one is in its keeper's group.
        #[cfg(unix)]
        let child = match runs {
            Runs::Isolated(..) => child,
            // Its own, so stopping it reaches what the shell started (a server, a watcher).
            Runs::Here | Runs::Detached(..) => child.process_group(0),
        };
        let (child, log, keeper, words) = match runs {
            Runs::Detached(log, out, err) => (child.stdout(out).stderr(err), Some(log), None, None),
            Runs::Here => (piped(child).kill_on_drop(true), None, None, None),
            Runs::Isolated(keeper, words) => (piped(child), None, Some(keeper), words),
        };
        let mut child = child
            .spawn()
            .map_err(|e| ChatError::Invalid(format!("Could not start the command: {e}")))?;
        let pid = child.id();
        let id = uuid::Uuid::new_v4().to_string()[..8].to_string();
        let (kill_tx, mut kill_rx) = tokio::sync::oneshot::channel();
        self.lock().insert(
            id.clone(),
            Running {
                view: CommandView {
                    id: id.clone(),
                    conversation_id: conversation_id.to_string(),
                    command: command.to_string(),
                    started_at: Utc::now(),
                    status: CommandStatus::Running,
                    exit_code: None,
                    output: String::new(),
                    private,
                },
                kill: Some(kill_tx),
                pid,
                grants: Vec::new(),
                keeper: keeper.clone(),
                followed: log.is_some(),
            },
        );
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let mut readers = Vec::new();
        for stream in [
            stdout.map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
            stderr.map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>),
        ]
        .into_iter()
        .flatten()
        {
            let id = id.clone();
            let terminals = self.clone();
            readers.push(tauri::async_runtime::spawn(async move {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    terminals.append(&id, &format!("{line}\n"));
                }
            }));
        }
        if let Some(log) = log {
            self.follow(&id, log);
        }
        let watch_id = id.clone();
        let terminals = self.clone();
        tauri::async_runtime::spawn(async move {
            let (status, code) = tokio::select! {
                result = child.wait() => (CommandStatus::Exited, result.ok().and_then(|s| s.code())),
                _ = &mut kill_rx => {
                    match &keeper {
                        Some(keeper) => keeper.stop(),
                        None => stop_group(pid).await,
                    }
                    let _ = child.kill().await;
                    (CommandStatus::Stopped, None)
                }
            };
            if let Some(keeper) = &keeper {
                // What it started ends with it, before it counts as ended.
                keeper.ended();
                gone(keeper).await;
            }
            if let Some(r) = terminals.lock().get_mut(&watch_id) {
                // The number can be another process's from now on.
                r.pid = None;
            }
            // Who sees that it ended also finds its last lines.
            let read = async {
                for reader in readers {
                    let _ = reader.await;
                }
            };
            let _ = tokio::time::timeout(LAST_LINES, read).await;
            if let Some(words) = words {
                let failed = status == CommandStatus::Exited && code != Some(0);
                let output = || terminals.get(&watch_id).map(|view| view.output);
                let output = failed.then(|| output().unwrap_or_default());
                for line in words.told(output).await {
                    terminals.append(&watch_id, &format!("{line}\n"));
                }
            }
            if let Some(r) = terminals.lock().get_mut(&watch_id) {
                r.view.status = status;
                r.view.exit_code = code;
                r.kill = None;
                r.keeper = None;
            }
        });
        Ok(id)
    }

    /// Keeps the output of command `id` up to date from the file it writes to, until a moment
    /// after it ends.
    fn follow(self: &Arc<Self>, id: &str, log: std::path::PathBuf) {
        use tokio::io::AsyncReadExt;
        let id = id.to_string();
        let terminals = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut file = tokio::fs::File::open(&log).await.ok();
            let mut buffer = vec![0u8; 16 * 1024];
            let mut ended = false;
            while let Some(file) = &mut file {
                match file.read(&mut buffer).await {
                    Ok(0) if ended => break,
                    Ok(0) => {
                        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
                        // Once more after it ends, for its last lines.
                        ended = terminals
                            .get(&id)
                            .is_none_or(|view| view.status != CommandStatus::Running);
                    }
                    Ok(n) => terminals.append(&id, &String::from_utf8_lossy(&buffer[..n])),
                    Err(_) => break,
                }
            }
            if let Some(r) = terminals.lock().get_mut(&id) {
                r.followed = false;
            }
        });
    }

    /// Waits until command `id` has ended and what it printed was read, `limit` at most.
    pub(in crate::chat) async fn settled(&self, id: &str, limit: std::time::Duration) {
        let done = || {
            let running = self.lock();
            let command = running.get(id);
            command.is_none_or(|r| r.view.status != CommandStatus::Running && !r.followed)
        };
        let _ = tokio::time::timeout(limit, async {
            while !done() {
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await;
    }

    /// Ends every running command and what it started, synchronously: the app is quitting.
    pub(crate) fn stop_all(&self) {
        let mut pids = Vec::new();
        for running in self.lock().values() {
            match &running.keeper {
                Some(keeper) => keeper.stop(),
                None if running.view.status == CommandStatus::Running => pids.extend(running.pid),
                None => {}
            }
        }
        for pid in pids {
            #[cfg(unix)]
            let _ = std::process::Command::new("kill")
                .args(["-KILL", "--", &format!("-{pid}")])
                .status();
            #[cfg(windows)]
            let _ = std::process::Command::new("taskkill")
                .args(["/T", "/F", "/PID", &pid.to_string()])
                .status();
        }
    }

    /// Stops a running command.
    pub(crate) fn stop(&self, id: &str) -> Result<(), ChatError> {
        let kill = self.lock().get_mut(id).and_then(|r| r.kill.take());
        match kill {
            Some(tx) => {
                let _ = tx.send(());
                Ok(())
            }
            None => Err(ChatError::Invalid("That command is not running.".into())),
        }
    }

    /// Takes the grant `id` back. What the model left running in that chat under the permission to
    /// work without isolation, or to change a folder, stops with it; other chats' commands go on,
    /// and so do those the user started.
    pub(crate) fn revoke_grant(
        &self,
        config_dir: &std::path::Path,
        id: &str,
    ) -> Result<(), crate::support::error::StoreError> {
        use crate::chat::grants;
        let gone = grants::list(config_dir).into_iter().find(|g| g.id == id);
        grants::revoke(config_dir, id)?;
        for key in [grants::WITHOUT_ISOLATION, grants::CHANGE_FOLDER] {
            if let Some(gone) = gone.as_ref().filter(|g| g.tool == key) {
                self.stop_under_grant(key, |chat| of_chat(chat, &gone.conversation));
            }
        }
        Ok(())
    }

    /// Stops what the model left running without isolation in the chats that have no permission
    /// of their own for it: the person no longer wants that in every approved folder.
    pub(crate) fn stop_without_grant(&self, config_dir: &std::path::Path) {
        use crate::chat::{grants, store::owner_chat};
        let kept =
            |chat: &str| grants::allowed(config_dir, owner_chat(chat), grants::WITHOUT_ISOLATION);
        self.stop_under_grant(grants::WITHOUT_ISOLATION, |chat| !kept(chat));
    }

    fn stop_under_grant(&self, key: &'static str, of: impl Fn(&str) -> bool) {
        let left: Vec<String> = self
            .lock()
            .values()
            .filter(|r| r.grants.contains(&key) && of(&r.view.conversation_id))
            .map(|r| r.view.id.clone())
            .collect();
        for id in left {
            // One that has just ended has nothing left to stop.
            let _ = self.stop(&id);
        }
    }

    /// Marks command `id` as started because the chat holds the grant `key`.
    pub(crate) fn started_under_grant(&self, id: &str, key: &'static str) {
        if let Some(r) = self.lock().get_mut(id) {
            r.grants.push(key);
        }
    }

    pub(crate) fn running_in(&self, chats: &[String]) -> Vec<String> {
        self.lock()
            .values()
            .filter(|r| {
                r.view.status == CommandStatus::Running
                    && chats.iter().any(|c| of_chat(&r.view.conversation_id, c))
            })
            .map(|r| r.view.id.clone())
            .collect()
    }

    /// The chats, or their workers, that have a command running.
    pub(crate) fn chats_running(&self) -> Vec<String> {
        self.lock()
            .values()
            .filter(|r| r.view.status == CommandStatus::Running)
            .map(|r| r.view.conversation_id.clone())
            .collect()
    }

    /// Sending the stop request alone leaves the process group writable during
    /// its termination grace period. Wait until the watcher has reaped it.
    pub(crate) async fn stop_for_review(&self, chats: &[String]) -> Result<(), &'static str> {
        // stop_group escalates TERM to KILL after 800 ms. Reaping can still stall.
        self.stop_within(chats, std::time::Duration::from_secs(10))
            .await
    }

    async fn stop_within(
        &self,
        chats: &[String],
        limit: std::time::Duration,
    ) -> Result<(), &'static str> {
        tokio::time::timeout(limit, async {
            loop {
                let running = self.running_in(chats);
                if running.is_empty() {
                    return;
                }
                for id in running {
                    let _ = self.stop(&id);
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await
        .map_err(|_| "Background commands did not stop in time. Check the terminal and try again.")
    }

    /// The commands of a conversation, newest first.
    pub fn list(&self, conversation_id: &str) -> Vec<CommandView> {
        let mut out: Vec<CommandView> = self
            .lock()
            .values()
            .filter(|r| of_chat(&r.view.conversation_id, conversation_id))
            .map(|r| r.view.clone())
            .collect();
        out.sort_by_key(|a| std::cmp::Reverse(a.started_at));
        out
    }

    pub fn get(&self, id: &str) -> Option<CommandView> {
        self.lock().get(id).map(|r| r.view.clone())
    }

    /// A command of `conversation_id` the model may read or stop: any but one the user started
    /// with a task's local settings, whose output (a test that prints the environment, say)
    /// could hold its keys. The user sees it in the Terminal panel and shares what they choose.
    pub(crate) fn for_model(
        &self,
        id: &str,
        conversation_id: &str,
    ) -> Result<CommandView, ChatError> {
        match self.get(id) {
            Some(view) if of_chat(&view.conversation_id, conversation_id) && view.private => {
                Err(ChatError::Invalid(
                    "The user started that command with this task's local settings, such as \
                     keys, so its output is theirs: you may not read or stop it. Ask the user \
                     for what you need from it."
                        .into(),
                ))
            }
            Some(view) if of_chat(&view.conversation_id, conversation_id) => Ok(view),
            _ => Err(ChatError::Invalid(
                "There is no background command with that id here.".into(),
            )),
        }
    }

    /// Forgets finished commands of a conversation.
    pub(in crate::chat) fn clear_finished(&self, conversation_id: &str) {
        self.lock().retain(|_, r| {
            !of_chat(&r.view.conversation_id, conversation_id)
                || r.view.status == CommandStatus::Running
        });
    }
}

/// Ends a command's whole process group: TERM first, then KILL for anything still running.
/// Whether a command started in conversation `owner` belongs to `chat`: started there, or by one
/// of its `delegate` workers ([`crate::chat::store::owner_chat`]), so the chat's Terminal panel,
/// its task's review and its model see and stop what a worker left running.
fn of_chat(owner: &str, chat: &str) -> bool {
    owner == chat || crate::chat::store::owner_chat(owner) == chat
}

async fn stop_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid {
        let group = format!("-{pid}");
        let _ = tokio::process::Command::new("kill")
            .args(["-TERM", "--", &group])
            .status()
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;
        let _ = tokio::process::Command::new("kill")
            .args(["-KILL", "--", &group])
            .status()
            .await;
    }
    #[cfg(windows)]
    if let Some(pid) = pid {
        let _ = tokio::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .status()
            .await;
    }
}

/// The tail of a command's output, for the model.
pub(crate) fn tail(view: &CommandView, chars: usize) -> String {
    let count = view.output.chars().count();
    if count <= chars {
        view.output.clone()
    } else {
        format!(
            "[… {} earlier characters]\n{}",
            count - chars,
            view.output.chars().skip(count - chars).collect::<String>()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    #[cfg(unix)]
    async fn review_waits_for_task_writers_and_leaves_other_tasks_running() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Arc::new(Terminals::default());
        let start = |id| {
            terminals
                .start(id, dir.path().to_str().unwrap(), "sleep 30", &[], false)
                .unwrap()
        };
        let writer = start("task");
        let other = start("other");
        assert_eq!(
            terminals.running_in(&["task".into()]),
            std::slice::from_ref(&writer)
        );
        assert!(terminals.lock()[&writer].kill.is_some());
        terminals.stop_for_review(&["task".into()]).await.unwrap();
        assert_eq!(
            terminals.get(&writer).unwrap().status,
            CommandStatus::Stopped
        );
        assert_eq!(
            terminals.get(&other).unwrap().status,
            CommandStatus::Running
        );
        terminals.stop_for_review(&["other".into()]).await.unwrap();
    }

    /// A `delegate` worker's command belongs to its chat: the chat's review waits for it and the
    /// chat may stop it, while the worker never reaches the chat's own commands.
    #[tokio::test(flavor = "multi_thread")]
    #[cfg(unix)]
    async fn a_workers_command_belongs_to_its_chat() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Arc::new(Terminals::default());
        let worker = crate::chat::store::worker_id("task");
        let start = |id: &str| {
            terminals
                .start(id, dir.path().to_str().unwrap(), "sleep 30", &[], false)
                .unwrap()
        };
        let by_worker = start(&worker);
        let by_chat = start("task");
        assert_eq!(terminals.list("task").len(), 2);
        assert!(terminals.for_model(&by_worker, "task").is_ok());
        assert!(terminals.for_model(&by_worker, &worker).is_ok());
        assert!(terminals.for_model(&by_chat, &worker).is_err());
        let other = crate::chat::store::worker_id("task");
        assert!(terminals.for_model(&by_worker, &other).is_err());
        assert_eq!(
            terminals.running_in(std::slice::from_ref(&worker)),
            std::slice::from_ref(&by_worker)
        );
        terminals.stop_for_review(&["task".into()]).await.unwrap();
        assert_eq!(
            terminals.get(&by_worker).unwrap().status,
            CommandStatus::Stopped
        );
    }

    /// Taking back "without isolation" stops what the model started under it in that chat, in a
    /// worker of it too, and nothing else (change `automatic-scope`).
    #[tokio::test(flavor = "multi_thread")]
    #[cfg(unix)]
    async fn taking_back_work_without_isolation_stops_what_ran_under_it() {
        use crate::chat::grants;
        let dir = tempfile::tempdir().unwrap();
        let terminals = Arc::new(Terminals::default());
        let folder = dir.path().to_str().unwrap();
        let start = |chat: &str, private, under_grant| {
            let id = terminals
                .start(chat, folder, "sleep 30", &[], private)
                .unwrap();
            if under_grant {
                terminals.started_under_grant(&id, grants::WITHOUT_ISOLATION);
            }
            id
        };
        let worker = crate::chat::store::worker_id("chat");
        let left = [start("chat", false, true), start(&worker, false, true)];
        let others = [
            start("chat", false, false),
            start("chat", true, false),
            start("other", false, true),
        ];
        for tool in ["bash__run", grants::WITHOUT_ISOLATION] {
            grants::grant(dir.path(), "chat", tool, None);
        }
        let revoke = |tool: &str| {
            let kept = grants::list(dir.path());
            let id = &kept.iter().find(|g| g.tool == tool).unwrap().id;
            terminals.revoke_grant(dir.path(), id).unwrap();
        };
        let status = |id: &String| terminals.get(id).unwrap().status;
        let running = CommandStatus::Running;

        // Another permission taken back stops nothing.
        revoke("bash__run");
        assert!(left.iter().all(|id| status(id) == running));

        revoke(grants::WITHOUT_ISOLATION);
        assert!(grants::list(dir.path()).is_empty());
        for _ in 0..100 {
            if left.iter().all(|id| status(id) == CommandStatus::Stopped) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(left.iter().all(|id| status(id) == CommandStatus::Stopped));
        assert!(others.iter().all(|id| status(id) == running));

        // "Ask once per chat" chosen again: what a chat has a permission for goes on.
        grants::grant(dir.path(), "other", grants::WITHOUT_ISOLATION, None);
        terminals.stop_without_grant(dir.path());
        assert!(others.iter().all(|id| status(id) == running));
        for grant in grants::list(dir.path()) {
            grants::revoke(dir.path(), &grant.id).unwrap();
        }
        terminals.stop_without_grant(dir.path());
        for _ in 0..100 {
            if status(&others[2]) == CommandStatus::Stopped {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(status(&others[2]), CommandStatus::Stopped);
        assert!(others[..2].iter().all(|id| status(id) == running));
        for id in &others[..2] {
            terminals.stop(id).unwrap();
        }
    }

    #[tokio::test]
    async fn stalled_watcher_blocks_publication_without_hanging() {
        let terminals = Terminals::default();
        terminals.lock().insert(
            "stalled".into(),
            Running {
                view: CommandView {
                    id: "stalled".into(),
                    conversation_id: "task".into(),
                    command: String::new(),
                    started_at: Utc::now(),
                    status: CommandStatus::Running,
                    exit_code: None,
                    output: String::new(),
                    private: false,
                },
                kill: None,
                pid: None,
                grants: Vec::new(),
                keeper: None,
                followed: false,
            },
        );
        let result = terminals
            .stop_within(&["task".into()], std::time::Duration::from_millis(40))
            .await;
        assert!(result.unwrap_err().contains("did not stop"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn runs_in_the_background_and_stops() {
        if cfg!(windows) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let terminals = Arc::new(Terminals::default());
        let quick = terminals
            .start(
                "conv-t",
                dir.path().to_str().unwrap(),
                "echo hello; echo oops >&2; exit 3",
                &[],
                false,
            )
            .unwrap();
        // A marker no other run of this test shares: worktrees test in parallel on one machine,
        // and a fixed one let this test find another run's child.
        let marker = format!("sleep {}", 90_000 + std::process::id() % 9_999);
        let slow = terminals
            .start(
                "conv-t",
                dir.path().to_str().unwrap(),
                &format!("{marker} & while true; do echo tick; sleep 0.1; done"),
                &[],
                false,
            )
            .unwrap();
        // Both loops wait for a condition, up to ten seconds on a loaded machine.
        for _ in 0..200 {
            if terminals
                .get(&quick)
                .is_some_and(|v| v.status == CommandStatus::Exited)
                && terminals
                    .get(&slow)
                    .is_some_and(|v| v.output.contains("tick"))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let q = terminals.get(&quick).unwrap();
        assert_eq!((q.status, q.exit_code), (CommandStatus::Exited, Some(3)));
        assert!(q.output.contains("hello") && q.output.contains("oops"));
        assert_eq!(terminals.get(&slow).unwrap().status, CommandStatus::Running);
        terminals.stop(&slow).unwrap();
        for _ in 0..200 {
            if terminals
                .get(&slow)
                .is_some_and(|v| v.status == CommandStatus::Stopped)
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(terminals.get(&slow).unwrap().status, CommandStatus::Stopped);
        // What the shell started is gone too. It got the signal with its group, but a loaded
        // machine can take a while to end it: wait for that, up to ten seconds.
        let survives = || {
            std::process::Command::new("pgrep")
                .args(["-f", &marker])
                .output()
                .is_ok_and(|o| !o.stdout.is_empty())
        };
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while survives() && std::time::Instant::now() < deadline {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert!(!survives(), "the background child survived");
        assert!(terminals.stop(&slow).is_err());
        assert_eq!(terminals.list("conv-t").len(), 2);
        terminals.clear_finished("conv-t");
        assert!(terminals.list("conv-t").is_empty());
        assert!(terminals
            .start("conv-t", dir.path().to_str().unwrap(), "  ", &[], false)
            .is_err());
    }

    /// Change `harness-uplift-1`: a command started to outlive the run writes to a file, never
    /// to a pipe this process holds, and is still read and stopped like any other.
    #[cfg(target_os = "linux")]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_detached_command_writes_to_a_file_and_is_read_and_stopped() {
        let dir = tempfile::tempdir().unwrap();
        let terminals = Arc::new(Terminals::default());
        let line = "echo ready; echo warn >&2; exec sleep 43210";
        let mut child = tokio::process::Command::new("sh");
        child.args(["-c", line]).current_dir(dir.path());
        let id = terminals.start_detached("conv-d", line, child).unwrap();
        for _ in 0..200 {
            if terminals
                .get(&id)
                .is_some_and(|v| v.output.contains("ready") && v.output.contains("warn"))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let view = terminals.get(&id).unwrap();
        assert!(
            view.output.contains("ready") && view.output.contains("warn"),
            "{view:?}"
        );
        assert_eq!(view.status, CommandStatus::Running);
        let pid = terminals.lock().get(&id).and_then(|r| r.pid).unwrap();
        for fd in [1, 2] {
            let target = std::fs::read_link(format!("/proc/{pid}/fd/{fd}")).unwrap();
            let name = target.to_string_lossy().into_owned();
            assert!(name.contains("cortex-background-"), "fd {fd} is {name}");
        }
        terminals.stop(&id).unwrap();
        for _ in 0..200 {
            if terminals
                .get(&id)
                .is_some_and(|v| v.status == CommandStatus::Stopped)
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(terminals.get(&id).unwrap().status, CommandStatus::Stopped);
    }

    /// The model reads and stops its own commands, not one the user started with a task's
    /// local settings, nor another conversation's.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_users_private_commands_are_kept_from_the_model() {
        if cfg!(windows) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let dir = dir.path().to_str().unwrap();
        let terminals = Arc::new(Terminals::default());
        let env = [("API_KEY".to_string(), "sekrit".to_string())];
        let users = terminals
            .start("conv-p", dir, "printenv API_KEY; sleep 30", &env, true)
            .unwrap();
        let models = terminals
            .start("conv-p", dir, "echo mine", &[], false)
            .unwrap();
        for _ in 0..50 {
            if terminals
                .get(&users)
                .is_some_and(|v| v.output.contains("sekrit"))
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        // The user's panel shows it all.
        assert!(terminals.get(&users).unwrap().output.contains("sekrit"));
        assert!(terminals.list("conv-p").iter().any(|v| v.private));
        let refused = terminals
            .for_model(&users, "conv-p")
            .unwrap_err()
            .to_string();
        assert!(refused.contains("local settings"), "{refused}");
        assert!(!refused.contains("sekrit"));
        assert!(terminals.for_model(&models, "conv-p").is_ok());
        assert!(terminals.for_model(&models, "other").is_err());
        assert!(terminals.for_model("nope", "conv-p").is_err());
        terminals.stop(&users).unwrap();
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_command_has_ended_once_its_last_line_is_there() {
        if cfg!(windows) {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_str().unwrap();
        let terminals = Arc::new(Terminals::default());
        for _ in 0..10 {
            let id = terminals
                .start("conv-l", folder, "seq 5000; echo last", &[], false)
                .unwrap();
            let ended = loop {
                let view = terminals.get(&id).unwrap();
                if view.status != CommandStatus::Running {
                    break view;
                }
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            };
            assert!(ended.output.ends_with("5000\nlast\n"));
        }
        // A job that keeps the output open does not keep the command from ending.
        let left = terminals
            .start("conv-l", folder, "sleep 5 & echo last", &[], false)
            .unwrap();
        let limit = std::time::Duration::from_secs(3);
        terminals.settled(&left, limit).await;
        assert_eq!(terminals.get(&left).unwrap().status, CommandStatus::Exited);
    }

    /// The assistant is told of a command that ended at once without waiting for the moment a
    /// server gets for its first lines.
    #[cfg(unix)]
    #[tokio::test(flavor = "multi_thread")]
    async fn a_command_that_ended_is_not_waited_for() {
        use std::time::{Duration, Instant};
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_str().unwrap();
        let terminals = Arc::new(Terminals::default());
        let start = |line| terminals.start("conv-m", folder, line, &[], false).unwrap();
        let (short, long) = (start("seq 5000; echo last"), start("echo first; sleep 60"));
        let since = Instant::now();
        terminals.settled(&short, Duration::from_secs(60)).await;
        assert!(since.elapsed() < Duration::from_secs(50));
        let view = terminals.get(&short).unwrap();
        assert_eq!(view.status, CommandStatus::Exited);
        assert!(view.output.ends_with("5000\nlast\n"));
        let since = Instant::now();
        terminals.settled(&long, Duration::from_millis(300)).await;
        assert!(since.elapsed() >= Duration::from_millis(300));
        assert_eq!(terminals.get(&long).unwrap().status, CommandStatus::Running);
        terminals.stop(&long).unwrap();
        // One whose output goes through a file is done once the file was read to its end.
        terminals.lock().get_mut(&short).unwrap().followed = true;
        let since = Instant::now();
        terminals.settled(&short, Duration::from_millis(300)).await;
        assert!(since.elapsed() >= Duration::from_millis(300));
    }

    #[test]
    fn a_chat_with_no_shell_tool_is_told_its_commands_also_run_short_ones() {
        let mut alone = definitions(true);
        say_if_only_shell(&mut alone);
        assert!(!alone[0].description.contains(USE_THE_SHELL));
        assert!(alone[0]
            .description
            .contains("there is no other command tool"));
        // What it said about running isolated stays.
        assert!(alone[0].description.contains("on_computer"));

        let mut beside = definitions(true);
        beside.push(ChatTool {
            name: "bash__run".into(),
            description: String::new(),
            parameters: json!({}),
            connector_id: Some("bash".into()),
            tool_name: "run".into(),
            read_only: false,
        });
        say_if_only_shell(&mut beside);
        assert!(beside[0].description.contains(USE_THE_SHELL));
    }
}
