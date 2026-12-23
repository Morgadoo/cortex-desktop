//! A code task's environment (report 08 §5.3 point 2, §7 phase 4): the repository's
//! `cortex.json` (setup, run and test commands, port names, env files), the ignored files a new
//! worktree gets for its processes but the model's tools do not, the ports the task holds, and
//! the commands the user approved.
//!
//! Everything that comes from the repository is untrusted: `cortex.json` is validated and its
//! commands run only once the user approved that exact text for the repository (a changed file
//! asks again); it is read from the main checkout, never from the worktree the model edits.
//! Copies live only in the app's own data (`<local data>/task-files/<task>`), never in the
//! worktree: the processes the user starts get their variables ([`user_env`]), the model's
//! tools get neither the variables nor the folder, and the task's chats carry the copies as a
//! deny list ([`hidden_files`]). Design D1–D7.

use std::io::Read as _;
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{list_tasks, load_task, task_of, CodeTask, Repo, TaskState};
use crate::chat::error::ChatError;
use crate::chat::store::{self, Conversation};
use crate::chat::terminal::Terminals;
use crate::support::folder::{is_link, Folder};

mod dotenv;
mod include;
mod seed;
pub(in crate::chat) use seed::seed;

pub(super) const CONFIG_FILE: &str = "cortex.json";
/// Bytes of `cortex.json` read.
const CONFIG_BYTES: u64 = 64 * 1024;
const MAX_SETUP: usize = 20;
const COMMAND_CHARS: usize = 2_000;
const MAX_PORTS: usize = 10;
const MAX_ENV: usize = 50;
/// The ports tasks reserve: below the systems' ephemeral ranges (Linux from 32768, Windows and
/// macOS from 49152) and clear of the usual dev servers' 3000, 5173, 8000 and 8080.
pub(super) const PORT_RANGE: RangeInclusive<u16> = 24_000..=24_999;

/// A repository's `cortex.json`: how to set up, run and test it in a new worktree.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RepoConfig {
    /// Commands run once in a new worktree, in order (`npm ci`).
    #[serde(default)]
    pub setup: Vec<String>,
    /// The ▶ Executar command (a dev server).
    #[serde(default)]
    pub run: Option<String>,
    /// The Testes command.
    #[serde(default)]
    pub test: Option<String>,
    /// Names of the ports the project needs: each becomes `CORTEX_PORT_<NAME>`.
    #[serde(default)]
    pub ports: Vec<String>,
    /// Env files to copy from the main checkout, relative to its root.
    #[serde(default)]
    pub env: Vec<String>,
}

/// A port a task holds, and the name `cortex.json` gave it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PortLease {
    pub name: Option<String>,
    pub port: u16,
}

/// Where a task's setup commands stand.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SetupState {
    /// There is nothing to set up.
    #[default]
    None,
    /// Setup commands wait for the user's approval or click.
    Waiting,
    /// They were started in the task's terminal.
    Started,
}

/// A command from `cortex.json` the user starts from the task's header.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum TaskCommand {
    Setup,
    Run,
    Test,
}

/// What a task's worktree was given: its configuration as read when the worktree was made, the
/// ports it holds and the files copied for its processes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskEnvironment {
    pub config: Option<RepoConfig>,
    /// What the user approves: the configuration's hash.
    pub config_hash: Option<String>,
    /// Why `cortex.json` was not used.
    pub problem: Option<String>,
    pub ports: Vec<PortLease>,
    /// Files copied for the processes and kept from the model's tools, relative to the worktree.
    pub hidden: Vec<String>,
    /// The app's folder holding those copies (`<local data>/task-files/<task>`).
    pub files: Option<String>,
    pub setup: SetupState,
    /// Build folders cloned from the main checkout into the worktree (`node_modules`,
    /// `src-tauri/target`), relative to it (change `dogfood-fixes-1`).
    #[serde(default)]
    pub seeded: Vec<String>,
    // The repository's own check, when `config` names no test command.
    #[serde(default)]
    pub check: Option<String>,
}

impl TaskEnvironment {
    /// The command that checks the task's files (change `attempt-check`): the `test` of the
    /// `cortex.json` read when the task was made, else the one the person chose. Nothing in the
    /// worktree changes it.
    pub(in crate::chat) fn check_command(&self) -> Option<&str> {
        let test = self.config.as_ref().and_then(|c| c.test.as_deref());
        test.or(self.check.as_deref()).map(str::trim)
    }
}

/// A port's variable, as the task's processes see it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PortVariable {
    pub name: String,
    pub port: u16,
}

/// A task's environment for its header: what is configured, whether the user approved it, and
/// the variables its processes get.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct TaskEnvironmentView {
    pub task_id: String,
    pub environment: TaskEnvironment,
    pub approved: bool,
    pub variables: Vec<PortVariable>,
}

/// `cortex.json`'s text as a configuration, or why it is refused (design D1).
pub(super) fn parse_config(text: &str) -> Result<RepoConfig, ChatError> {
    let config: RepoConfig = serde_json::from_str(text)
        .map_err(|e| ChatError::Invalid(format!("it is not valid: {e}")))?;
    if config.setup.len() > MAX_SETUP {
        return Err(ChatError::Invalid(format!(
            "it has more than {MAX_SETUP} setup commands"
        )));
    }
    let commands = config
        .setup
        .iter()
        .chain(config.run.iter())
        .chain(config.test.iter());
    for command in commands {
        if command.trim().is_empty() {
            return Err(ChatError::Invalid("a command is empty".into()));
        }
        if command.chars().count() > COMMAND_CHARS {
            return Err(ChatError::Invalid(format!(
                "a command is longer than {COMMAND_CHARS} characters"
            )));
        }
        if command.chars().any(hidden_char) {
            return Err(ChatError::Invalid(
                "a command holds a line break, a control character or an invisible character"
                    .into(),
            ));
        }
    }
    if config.ports.len() > MAX_PORTS {
        return Err(ChatError::Invalid(format!(
            "it asks for more than {MAX_PORTS} ports"
        )));
    }
    let mut seen: Vec<String> = Vec::new();
    for name in &config.ports {
        let mut chars = name.chars();
        let valid = name.len() <= 32
            && chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !valid {
            return Err(ChatError::Invalid(format!(
                "the port name \"{name}\" is not a plain name"
            )));
        }
        let upper = name.to_ascii_uppercase();
        if seen.contains(&upper) {
            return Err(ChatError::Invalid(format!(
                "the port name \"{name}\" is there twice"
            )));
        }
        seen.push(upper);
    }
    if config.env.len() > MAX_ENV {
        return Err(ChatError::Invalid(format!(
            "it names more than {MAX_ENV} env files"
        )));
    }
    if let Some(bad) = config.env.iter().find(|p| !include::plain_relative(p)) {
        return Err(ChatError::Invalid(format!(
            "the env file \"{bad}\" is not a plain path inside the repository"
        )));
    }
    Ok(config)
}

/// Whether `c` could make a command read differently from what runs: a control character, a
/// line or paragraph break, any space but the plain one, a format character (Unicode Cf: the
/// bidirectional overrides and isolates, zero-width spaces and joiners, the BOM, tags) or an
/// invisible filler.
pub(super) fn hidden_char(c: char) -> bool {
    c.is_control()
        || (c.is_whitespace() && c != ' ')
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{0600}'..='\u{0605}'
                | '\u{061C}'
                | '\u{06DD}'
                | '\u{070F}'
                | '\u{0890}'..='\u{0891}'
                | '\u{08E2}'
                | '\u{115F}'..='\u{1160}'
                | '\u{17B4}'..='\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{110BD}'
                | '\u{110CD}'
                | '\u{13430}'..='\u{1343F}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// The hash the user approves: of the configuration re-serialised, so spacing does not count but
/// every command, port and file does.
pub(super) fn config_hash(config: &RepoConfig) -> String {
    let text = serde_json::to_string(config).unwrap_or_default();
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The main checkout's `cortex.json`: none when absent, else the configuration or why it was
/// refused.
pub(super) fn read_config(repo: &Path) -> Result<Option<RepoConfig>, ChatError> {
    match own_text(repo, CONFIG_FILE)? {
        Some(text) => parse_config(&text).map(Some),
        None => Ok(None),
    }
}

/// The text of the file `name` at the top of the checkout `repo`, `None` when there is none.
/// Never of what a link leads to: the file is held open from the moment it is looked at.
fn own_text(repo: &Path, name: &str) -> Result<Option<String>, ChatError> {
    let refused = |why: &str| Err(ChatError::Invalid(why.into()));
    let held = repo
        .canonicalize()
        .and_then(|repo| Folder::open(&repo)?.hold(Path::new(name)));
    let file = match held {
        Ok(file) if file.is_file() => file,
        Err(e) if !is_link(&e) => return Ok(None),
        _ => return refused("it is not a plain file"),
    };
    let mut text = String::new();
    let read = file
        .read()
        .and_then(|file| file.take(CONFIG_BYTES + 1).read_to_string(&mut text));
    match read {
        Ok(read) if read as u64 <= CONFIG_BYTES => Ok(Some(text)),
        Ok(_) => refused("it is larger than 64 KiB"),
        Err(_) => refused("it is not UTF-8 text"),
    }
}

/// The folder for a task's copies: beside the worktrees folder in the app's local data, not
/// inside it, so the file tools treat it as the app's own data.
pub(super) fn files_dir(worktrees: &Path, task_id: &str) -> PathBuf {
    worktrees
        .parent()
        .unwrap_or(worktrees)
        .join("task-files")
        .join(task_id)
}

/// Reads the main checkout's configuration and copies the files it and `.worktreeinclude` name
/// into `files` (the task's folder for copies), and only there; the worktree gets only clones of
/// the checkout's ignored build folders ([`seed::seed`]). Ports are reserved separately
/// ([`reserve`]).
pub(super) fn prepare(
    repo: &Path,
    files: &Path,
    worktree: &Path,
    dependencies: bool,
) -> TaskEnvironment {
    let repo = repo.canonicalize().unwrap_or_else(|_| repo.to_path_buf());
    let (config, problem) = match read_config(&repo) {
        Ok(config) => (config, None),
        Err(ChatError::Invalid(why)) => (None, Some(format!("{CONFIG_FILE} was not used: {why}."))),
        Err(e) => (None, Some(format!("{CONFIG_FILE} was not used: {e}."))),
    };
    let env = config.as_ref().map(|c| c.env.clone()).unwrap_or_default();
    let wanted = include::wanted(&repo, &include::read_rules(&repo), &env);
    let hidden = if wanted.is_empty() {
        Vec::new()
    } else {
        include::make_store(files)
            .and_then(|()| include::place(&repo, files, &wanted))
            .unwrap_or_else(|e| {
                log::warn!("copying a task's files: {e}");
                Vec::new()
            })
    };
    TaskEnvironment {
        config_hash: config.as_ref().map(config_hash),
        setup: if config.as_ref().is_some_and(|c| !c.setup.is_empty()) {
            SetupState::Waiting
        } else {
            SetupState::None
        },
        config,
        problem,
        ports: Vec::new(),
        hidden,
        files: Some(files.to_string_lossy().into_owned()),
        seeded: if dependencies {
            seed(&repo, worktree)
        } else {
            Vec::new()
        },
        check: None,
    }
}

/// Deletes a task's copies.
pub(super) fn discard_files(environment: &mut TaskEnvironment) {
    if let Some(dir) = environment.files.take() {
        let _ = std::fs::remove_dir_all(dir);
    }
    environment.hidden.clear();
}

/// Whether nothing on this computer listens on `port` (on the loopback, where dev servers do).
pub(super) fn port_is_free(port: u16) -> bool {
    std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
}

/// Reserves a task's ports: one per name, or one unnamed, from `range`, none held by another
/// active task nor refused by `free`. The returned lock is held until the task is saved, so two
/// tasks made at once never get the same port.
pub(super) fn reserve(
    config_dir: &Path,
    task_id: &str,
    names: &[String],
    range: RangeInclusive<u16>,
    free: impl Fn(u16) -> bool,
) -> Result<(cortex_store::file_lock::FileLock, Vec<PortLease>), ChatError> {
    let lock = cortex_store::file_lock::hold(
        &store::chat_dir(config_dir).join("repos").join("ports.lock"),
    );
    let held: Vec<u16> = list_tasks(config_dir, None)
        .iter()
        .filter(|t| t.state == TaskState::Active && t.id != task_id)
        .flat_map(|t| t.environment.ports.iter().map(|p| p.port))
        .collect();
    let wanted: Vec<Option<String>> = if names.is_empty() {
        vec![None]
    } else {
        names.iter().cloned().map(Some).collect()
    };
    let mut ports = range.filter(|p| !held.contains(p) && free(*p));
    let leases: Vec<PortLease> = wanted
        .into_iter()
        .map_while(|name| ports.next().map(|port| PortLease { name, port }))
        .collect();
    if leases.len() < names.len().max(1) {
        return Err(ChatError::Invalid(
            "No free ports are left for a new task; archive a task first.".into(),
        ));
    }
    Ok((lock, leases))
}

/// The variables a task's processes get: `PORT` and `CORTEX_PORT` (the first port) and
/// `CORTEX_PORT_<NAME>` for each named one.
pub(super) fn variables(environment: &TaskEnvironment) -> Vec<PortVariable> {
    let mut out = Vec::new();
    if let Some(first) = environment.ports.first() {
        for name in ["PORT", "CORTEX_PORT"] {
            out.push(PortVariable {
                name: name.into(),
                port: first.port,
            });
        }
    }
    out.extend(environment.ports.iter().filter_map(|p| {
        p.name.as_ref().map(|name| PortVariable {
            name: format!("CORTEX_PORT_{}", name.to_ascii_uppercase()),
            port: p.port,
        })
    }));
    out
}

/// The ports' variables of a task.
fn port_env(environment: &TaskEnvironment) -> Vec<(String, String)> {
    variables(environment)
        .into_iter()
        .map(|v| (v.name, v.port.to_string()))
        .collect()
}

/// The environment of the commands the model starts in a chat (`terminal_start`): its task's
/// ports, when it is a chat of an active task. Never the env files' variables nor their folder.
pub(in crate::chat) fn process_env(
    config_dir: &Path,
    conversation: &Conversation,
) -> Vec<(String, String)> {
    task_of(config_dir, conversation)
        .filter(|t| t.state == TaskState::Active)
        .map(|t| port_env(&t.environment))
        .unwrap_or_default()
}

/// The environment of the processes the user starts for a task (setup, Run, Tests, the Terminal
/// panel): the variables of its copied env files, `CORTEX_ENV_DIR` (the folder of the copies)
/// and its ports, which win over a file's `PORT`.
fn task_user_env(task: &CodeTask) -> Vec<(String, String)> {
    let environment = &task.environment;
    let mut out = Vec::new();
    if let Some(dir) = environment
        .files
        .as_deref()
        .filter(|_| !environment.hidden.is_empty())
    {
        let named = environment
            .config
            .as_ref()
            .map(|c| c.env.clone())
            .unwrap_or_default();
        out = dotenv::read(Path::new(dir), &environment.hidden, &named);
        out.push(("CORTEX_ENV_DIR".into(), dir.to_string()));
    }
    let ports = port_env(environment);
    out.retain(|(k, _)| !ports.iter().any(|(p, _)| p == k));
    out.extend(ports);
    out
}

/// [`task_user_env`] for a chat, when it is a chat of an active task.
pub(in crate::chat) fn user_env(
    config_dir: &Path,
    conversation: &Conversation,
) -> Vec<(String, String)> {
    task_of(config_dir, conversation)
        .filter(|t| t.state == TaskState::Active)
        .map(|t| task_user_env(&t))
        .unwrap_or_default()
}

/// The copies a chat's tools must not open or list, in the app's data: the task's folder of
/// copies keeps them out of the worktree, and this list keeps them from the tools however they
/// are reached (a link, a hard link). Empty for any other chat.
pub(in crate::chat) fn hidden_files(
    config_dir: &Path,
    conversation: &Conversation,
) -> Vec<PathBuf> {
    task_of(config_dir, conversation)
        .filter(|t| t.state == TaskState::Active)
        .and_then(|t| {
            let dir = PathBuf::from(t.environment.files.as_ref()?);
            Some(
                t.environment
                    .hidden
                    .iter()
                    .map(|rel| dir.join(rel))
                    .collect(),
            )
        })
        .unwrap_or_default()
}

/// Whether the user approved this task's configuration for its repository: its hash, computed
/// again from the commands that would run, not the one stored beside them.
pub(super) fn is_approved(repo: &Repo, task: &CodeTask) -> bool {
    task.environment
        .config
        .as_ref()
        .map(config_hash)
        .is_some_and(|hash| repo.approved_config.as_ref() == Some(&hash))
}

/// A chat's task environment for its header, when it is a chat of an active task.
pub(in crate::chat) fn view(
    config_dir: &Path,
    conversation: &Conversation,
) -> Option<TaskEnvironmentView> {
    let task = task_of(config_dir, conversation).filter(|t| t.state == TaskState::Active)?;
    let approved =
        super::find_repo(config_dir, &task.repo_id).is_ok_and(|repo| is_approved(&repo, &task));
    Some(TaskEnvironmentView {
        task_id: task.id.clone(),
        variables: variables(&task.environment),
        environment: task.environment,
        approved,
    })
}

/// The shell text of one of the task's commands; setup's commands run one after another, each
/// only if the one before succeeded.
fn command_text(config: &RepoConfig, command: TaskCommand) -> Option<String> {
    match command {
        TaskCommand::Setup => (!config.setup.is_empty()).then(|| config.setup.join(" && ")),
        TaskCommand::Run => config.run.clone(),
        TaskCommand::Test => config.test.clone(),
    }
}

/// Starts one of the task's commands for `conversation_id` in its worktree's terminal, with its
/// ports. Refused unless the user approved the configuration for the repository. Returns the
/// terminal command's id.
pub(in crate::chat) fn start(
    config_dir: &Path,
    terminals: &Arc<Terminals>,
    conversation_id: &str,
    command: TaskCommand,
) -> Result<String, ChatError> {
    let conversation = store::load_conversation(config_dir, conversation_id)?;
    let mut task = task_of(config_dir, &conversation)
        .filter(|t| t.state == TaskState::Active)
        .ok_or_else(|| ChatError::Invalid("This chat is not an active code task.".into()))?;
    let repo = super::find_repo(config_dir, &task.repo_id)?;
    let text = task
        .environment
        .config
        .as_ref()
        .and_then(|c| command_text(c, command))
        .ok_or_else(|| {
            ChatError::Invalid("The repository's cortex.json has no such command.".into())
        })?;
    if !is_approved(&repo, &task) {
        return Err(ChatError::Invalid(
            "Approve the repository's commands first.".into(),
        ));
    }
    // The repository's commands get what programs need and the task's own variables, never the
    // app's.
    let mut child =
        crate::tools::connectors::bash::shell_line(&text, Some(Path::new(&task.worktree)), false);
    child.envs(task_user_env(&task));
    let id = terminals.start_process(conversation_id, &text, child, true)?;
    if command == TaskCommand::Setup {
        task.environment.setup = SetupState::Started;
        super::save_task(config_dir, &mut task)?;
    }
    Ok(id)
}

/// Approves a task's configuration for its repository, when `config_hash` is the one the user
/// was shown: the next tasks with the same configuration need no approval.
pub(in crate::chat) fn approve(
    config_dir: &Path,
    task_id: &str,
    config_hash: &str,
) -> Result<(), ChatError> {
    let task = load_task(config_dir, task_id)?;
    let current = task.environment.config.as_ref().map(self::config_hash);
    if current.as_deref() != Some(config_hash) {
        return Err(ChatError::Invalid(
            "The repository's commands changed; look at them again.".into(),
        ));
    }
    super::set_approved_config(config_dir, &task.repo_id, config_hash)
}

#[cfg(test)]
mod tests;
