//! What the app knows about a tool call, for the one decision (change `automatic-scope`, D2):
//! its effect from the tool and its arguments, the place it will really run in, and what the
//! person allows now. What the model says about the call is not read, except by [`stated`], which
//! can only add a card.

use std::path::{Path, PathBuf};

use cortex_kernel::approval::code_auto as reader;
use cortex_kernel::approval::decide::{
    Effect, Facts, Held, Mode, NoPoint, Outward, Place, Presence, Raised,
};
use cortex_kernel::approval::{names_protected, sends_or_pays, Outbound, PROTECTED};
use cortex_tools::exposure::outside::{COMPUTER, SEND};
use serde_json::Value;

use super::{code_auto, reads_only, task_commands, ApprovalMode, ChatTool};
use crate::chat::computer::{self, Target};
use crate::chat::host::Host;
use crate::chat::tool_names::*;
use crate::chat::turn::scope::current::Current;
use crate::chat::{
    agents, code, deferred, grants, media, org, sandbox, script_tools, store, terminal, webpage,
};
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::connectors::bash;
use crate::tools::session_scope::{Network, RootOrigin, ScopedRoot, SessionScope};

/// A call as its turn makes it.
#[derive(Clone, Copy)]
pub(in crate::chat::turn) struct Call<'a> {
    pub host: &'a dyn Host,
    pub dir: &'a Path,
    pub chat: &'a str,
    pub tool: &'a ChatTool,
    pub input: &'a Value,
    pub mode: ApprovalMode,
    pub target: &'a Target,
    /// Whether a delete can be put back: the turn's restore point of the task's worktree was
    /// saved, or all of the folder it is in ([`super::saved`]).
    pub restore_point: bool,
    /// Why what the call changes in such a folder could not be saved.
    pub unsaved: Option<NoPoint>,
    /// It is a command that could change a repository inside the folder ([`super::saved`]).
    pub repository: bool,
    /// What the app runs by itself (`run_code`, an animation, a background command) is ready to
    /// start isolated. Read from the launch, never guessed: without it the call runs here.
    pub isolated: bool,
    /// The app's own call, which the person did not ask for: nobody is asked about it.
    pub quiet: bool,
    /// The turn read confidential content, which the saved chat may not say yet.
    pub confidential: bool,
    /// What the person allowed the tool as, where the caller found that already: a mini app's
    /// connection.
    pub pin: Option<&'a str>,
}

const NOT_WEB: &str = "it is not a web address";

/// The facts of `call`, with what the chat may use `now`. `opinion` is what the Decisor, a
/// reviewer or the untrusted-content gate said, which the caller asked them.
pub(in crate::chat::turn) fn gather(
    call: &Call<'_>,
    now: &Current,
    opinion: Option<Raised>,
) -> Facts {
    let place = place(call, now);
    let effect = effect(call, now, place);
    let (mode, presence) = who(call, now, effect);
    let in_task =
        named(call.tool).0 != Some(computer::CONNECTOR) && task_commands::in_task(&now.scope);
    let own = raised(call, now, place, effect).first().copied();
    // An agent's "ask first" is the only opinion whose card can keep a yes, so it is last, and no
    // model's opinion takes the place of the others.
    let first = own.filter(|raised| *raised != Raised::AskFirst);
    Facts {
        mode,
        presence,
        effect,
        place,
        leaves: place == Place::Host && leaves(call, now),
        read_outside: match effect {
            Effect::Act => read_elsewhere(call, now),
            Effect::Outside(Outward::Send) => now.outside.since(SEND),
            _ => place == Place::Host && read_outside(call, now, presence),
        },
        task: in_task || (runs_command(call.tool) && place == Place::Isolated),
        held: held(call, now, place, presence),
        raised: first.or(opinion).or(own),
    }
}

/// The mode and who can answer. A routine is a mode of the chat's with nobody there, and its
/// "Allow changes" counts as it is now. So is a run of the command line that asks nobody.
fn who(call: &Call<'_>, now: &Current, effect: Effect) -> (Mode, Presence) {
    let outside = matches!(effect, Effect::Act | Effect::Outside(Outward::Send));
    let presence = if call.quiet || !call.host.can_answer() {
        Presence::Nobody
    } else if !call.mode.unattended() {
        Presence::Watching
    } else if call.host.waits_for_approval(call.chat) || (now.needs_choice && outside) {
        Presence::Pausing
    } else {
        Presence::Nobody
    };
    let mode = match call.mode {
        ApprovalMode::Autonomous if now.allow_changes == Some(false) => Mode::Ask,
        ApprovalMode::Auto | ApprovalMode::Autonomous => Mode::Auto,
        ApprovalMode::Ask | ApprovalMode::Unattended => Mode::Ask,
        ApprovalMode::AcceptEdits => Mode::AcceptEdits,
        ApprovalMode::Plan => Mode::Plan,
    };
    (mode, presence)
}

/// The tool a call is read, shown and remembered as: `terminal_start` is a command like the
/// Shell's, of a connector the app runs itself.
pub(super) fn as_connector(tool: &ChatTool) -> std::borrow::Cow<'_, ChatTool> {
    let (Some(connector), name) = named(tool) else {
        return std::borrow::Cow::Borrowed(tool);
    };
    if tool.connector_id.is_some() {
        return std::borrow::Cow::Borrowed(tool);
    }
    std::borrow::Cow::Owned(ChatTool {
        name: format!("{connector}__{name}"),
        connector_id: Some(connector.into()),
        tool_name: name.into(),
        ..tool.clone()
    })
}

/// Whether a call is a command line: the Shell's, or one left running.
pub(super) fn runs_command(tool: &ChatTool) -> bool {
    task_commands::is_command(&as_connector(tool))
}

/// Whether a call is a command line, or code that the app itself runs.
pub(super) fn runs_code(tool: &ChatTool) -> bool {
    runs_command(tool) || is_native_code(tool)
}

/// The connector and tool a call is read as.
fn named(tool: &ChatTool) -> (Option<&str>, &str) {
    match (tool.connector_id.as_deref(), tool.tool_name.as_str()) {
        (None, terminal::START) => (Some("terminal"), "start"),
        other => other,
    }
}

fn effect(call: &Call<'_>, now: &Current, place: Place) -> Effect {
    match named(call.tool) {
        (Some("bash" | "terminal" | "filesystem"), _) => command_or_file(call, now, place),
        (Some(connector), name) => connector_effect(call, connector, name, place),
        // Isolated or not, a program that says it destroys something asks each time.
        (None, _) if is_native_code(call.tool) => cortex_kernel::approval::command_risk(call.input)
            .map_or(Effect::Code, Effect::Protected),
        (None, name) => handled(name, call.input, call.dir).unwrap_or(Effect::Unknown),
    }
}

/// A command or a file call, read by the Code folder's own reader over every folder the call may
/// reach.
fn command_or_file(call: &Call<'_>, now: &Current, place: Place) -> Effect {
    let (connector, name) = named(call.tool);
    let tool = as_connector(call.tool);
    if code_auto::names_protected(call.dir, call.chat, &tool, call.input) {
        return Effect::Protected(PROTECTED);
    }
    let roots = folders(now, connector != Some("filesystem"));
    let scratch = code_auto::scratch(call.dir, call.chat);
    // Only a command sees the sandbox's private temporary folders.
    let isolated = place == Place::Isolated && connector != Some("filesystem");
    let locate = |path: &Path| code_auto::locate(&roots, scratch.as_deref(), isolated, path);
    let on_main = || roots.first().is_none_or(|root| code_auto::on_main(root));
    let direct = code_auto::curl_is_direct;
    match reader::effect(&tool, call.input, isolated, locate, on_main, direct) {
        Some(Effect::Delete { restorable }) => Effect::Delete {
            restorable: restorable && call.restore_point,
        },
        // Reading needs nothing that isolation leaves out, so a command that asks for this
        // computer is no such command.
        Some(Effect::Read) if asks_for_computer(call.input) => Effect::Code,
        // A name inside the folder can be a link that leads out of it.
        Some(Effect::Read) if place == Place::Host && connector == Some("bash") => {
            let text = |key: &str| call.input[key].as_str().unwrap_or_default();
            let scratch = scratch.as_deref();
            match code_auto::reads_inside(&roots, scratch, text("command"), text("workdir")) {
                true => Effect::Read,
                false => Effect::Code,
            }
        }
        // The reader knows where a file call works; a tool named for deleting deletes there.
        // The file tool names each file it deletes.
        Some(Effect::Change { .. }) if deletes(name) => Effect::Delete {
            restorable: call.restore_point
                && (connector, name) == (Some("filesystem"), "fs_delete"),
        },
        Some(effect) => effect,
        None => Effect::Unknown,
    }
}

/// Whether every path that a command deletes is in `saved`, which has the folder it starts in.
/// The folders open to every chat are not saved, and neither is the chat's scratch folder.
pub(super) fn deletes_only_in(
    call: &Call<'_>,
    now: &Current,
    place: Place,
    saved: &[PathBuf],
) -> bool {
    let first = usable(now).find(|root| root.shell).map(|r| &r.folder.path);
    if first.is_none() || first != saved.first() {
        return false;
    }
    let isolated = place == Place::Isolated;
    let locate = |path: &Path| code_auto::locate(saved, None, isolated, path);
    let on_main = || saved.first().is_none_or(|root| code_auto::on_main(root));
    let tool = as_connector(call.tool);
    let direct = code_auto::curl_is_direct;
    let effect = reader::effect(&tool, call.input, isolated, locate, on_main, direct);
    effect == Some(Effect::Delete { restorable: true })
}

/// The chat's own folders that can be used now: one that is off, or replaced, stays the chat's and
/// gives it nothing.
fn usable(now: &Current) -> impl Iterator<Item = &ScopedRoot> {
    now.scope.roots.iter().filter(|r| r.folder.check().is_ok())
}

/// Why no command runs in the chat's folder now, so nobody is asked about one.
pub(super) fn folder_refused(call: &Call<'_>, now: &Current) -> Option<String> {
    let mut own = now.scope.roots.iter().filter(|r| r.shell);
    let folder = &own.next().filter(|_| runs_command(call.tool))?.folder;
    let why = folder.check().err()?;
    Some(format!("{}: {why}", folder.path.display()))
}

/// The folders a command, or a file call, may reach: the chat's own first, then the ones open to
/// every chat, where the account allows it.
fn folders(now: &Current, command: bool) -> Vec<PathBuf> {
    let own = usable(now).filter(|r| !command || r.shell);
    let mut roots: Vec<&AllowedFolder> = own.map(|r| &r.folder).collect();
    let (open, shell) = &now.open;
    if now.scope.global_roots && !task_commands::in_task(&now.scope) && (*shell || !command) {
        roots.extend(open);
    }
    roots
        .into_iter()
        .filter(|folder| folder.check().is_ok())
        .map(|folder| folder.path.clone())
        .collect()
}

/// The folder a command starts in when it names none.
pub(super) fn starts_in(now: &Current) -> Option<PathBuf> {
    folders(now, true).into_iter().next()
}

/// A tool of a connector: by what the app knows of it, then by what its name says.
fn connector_effect(call: &Call<'_>, connector: &str, name: &str, place: Place) -> Effect {
    let (tool, input) = (call.tool, call.input);
    if names_protected(tool, input, &super::protected_places(call.dir)) {
        return Effect::Protected(PROTECTED);
    }
    if reads_only(tool, input) {
        return Effect::Read;
    }
    match connector {
        computer::CONNECTOR if matches!(place, Place::Machine { .. }) => {
            // Switching the agent's own machine on does nothing in it yet.
            return if input["action"] == crate::chat::machines::screen::START {
                Effect::Change { undo: true }
            } else {
                Effect::Act
            };
        }
        // On the person's own screen a click can do anything.
        computer::CONNECTOR => return Effect::Unknown,
        // The card shows all that a web request sends, so each one has its own.
        "browser" if name == "fetch" => return Effect::Outside(Outward::Send),
        _ => {}
    }
    if let Some(effect) = by_name(name) {
        return effect;
    }
    // A server the person added by hand says what it likes about its tools. The tools outside the
    // registry are the app's own, or read from the method of the request they make.
    let vouched = call
        .host
        .registry()
        .connectors()
        .iter()
        .find(|c| crate::tools::registry::Connector::id(c.as_ref()) == connector)
        .map_or_else(
            || super::is_external(connector),
            |c| crate::tools::registry::Connector::vetted(c.as_ref()),
        );
    if tool.read_only && vouched {
        Effect::Read
    } else {
        Effect::Unknown
    }
}

/// Whether a tool's name says that it deletes.
fn deletes(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let words = ["delete", "remove", "unlink", "rmdir"];
    words.iter().any(|w| name.contains(w))
}

/// What a tool's name says it does to others, the strictest first.
fn by_name(name: &str) -> Option<Effect> {
    match sends_or_pays(name) {
        Some(Outbound::Pays) => Some(Effect::Outside(Outward::Pay)),
        Some(Outbound::Sends) if name.to_ascii_lowercase().contains("publish") => {
            Some(Effect::Outside(Outward::Publish))
        }
        _ if deletes(name) => Some(Effect::Delete { restorable: false }),
        Some(Outbound::Sends) => Some(Effect::Outside(Outward::Send)),
        None => None,
    }
}

/// Whether a call of the activity log sent something or acted on a website, by the tool's `name`
/// as the model calls it. `None` where that depends on arguments of which the log kept too little.
pub(in crate::chat) fn went_outside(name: &str, arguments: &str) -> Option<bool> {
    let Some((connector, tool)) = name.split_once("__") else {
        return Some(matches!(name, webpage::BROWSER_ACT | VIDEO_EVIDENCE));
    };
    let input = || serde_json::from_str::<Value>(arguments).ok();
    let reads = |input: Value| {
        cortex_kernel::approval::reads_only(
            &ChatTool {
                name: name.into(),
                description: String::new(),
                parameters: Value::Null,
                connector_id: Some(connector.into()),
                tool_name: tool.into(),
                read_only: false,
            },
            &input,
        )
    };
    match connector {
        "bash" | "terminal" | "filesystem" => Some(false),
        computer::CONNECTOR => input().map(|input| !reads(input)),
        "browser" if tool == "fetch" => input().map(|input| !reads(input)),
        _ => Some(by_name(tool) == Some(Effect::Outside(Outward::Send))),
    }
}

/// Whether a tool the engine runs itself only reads, whatever its arguments.
pub(in crate::chat::turn) fn only_reads(name: &str) -> bool {
    handled(name, &Value::Null, Path::new("")) == Some(Effect::Read)
}

/// The effect of a tool the engine runs itself; `None` for a name it does not know, which a test
/// keeps from happening for any it has.
pub(in crate::chat::turn) fn handled(name: &str, input: &Value, dir: &Path) -> Option<Effect> {
    let undo = Effect::Change { undo: true };
    Some(match name {
        QUERY_TRACES | GET_RUN | MEMORY_SEARCH | RECALL | USAGE_STATS | FAILURE_SUMMARY
        | WEB_SEARCH | CALENDAR_EVENTS | FIND_CONTACT | USE_SKILL | SHOW | SEARCH_LIBRARY
        | READ_DOCUMENT | KNOWLEDGE_READ | KNOWLEDGE_SEARCH | SEARCH_CHATS | READ_CHAT
        | SEARCH_PROJECT | NOTES_SEARCH | NOTES_READ | RULES_CHECK | LIST_TODOS | NOTIFY => {
            Effect::Read
        }
        // A worker has its parent's tools and folders, and its calls are decided one by one.
        DELEGATE => Effect::Read,
        agents::MESSAGE_AGENT => Effect::Handover,
        deferred::FIND_TOOLS
        | "unload_tools"
        | "context_status"
        | "fold_context"
        | crate::chat::engine::READ_TOOL_OUTPUT
        | super::ASK_USER
        | terminal::READ
        | webpage::BROWSER_VIEW
        | script_tools::RUN_SCRIPT => Effect::Read,
        PROPOSE_DECISION
        | UPDATE_PLAN
        | CANVAS
        | ADD_TODO
        | COMPLETE_TODO
        | UPDATE_TODO
        | PROPOSE_TODOS
        | terminal::STOP => Effect::Note,
        REMEMBER | FORGET | KNOWLEDGE_WRITE | agents::NOTEBOOK_TOOL | media::GENERATE_IMAGE => {
            Effect::Keeps
        }
        #[cfg(feature = "media-extra")]
        crate::chat::videogen::GENERATE_VIDEO => Effect::Keeps,
        NOTES_CREATE | NOTES_APPEND | NOTES_PATCH | SCHEDULE_TASK | script_tools::RETIRE_TOOL => {
            undo
        }
        DELETE_TODO => Effect::Delete { restorable: false },
        org::MANAGE_AGENTS if !org::changes(input) => Effect::Read,
        org::MANAGE_AGENTS if input["action"] == "remove" => Effect::Delete { restorable: false },
        org::MANAGE_AGENTS => undo,
        sandbox::RUN_CODE => Effect::Code,
        #[cfg(feature = "media-extra")]
        crate::chat::animation::MAKE_ANIMATION => Effect::Code,
        webpage::BROWSER_ACT | VIDEO_EVIDENCE => match webpage::sites(input) {
            Some(_) => Effect::Act,
            None => Effect::Protected(NOT_WEB),
        },
        // Writing a candidate is free; replacing a tool the person approved is not.
        script_tools::CREATE_TOOL => {
            let written = input["name"].as_str().unwrap_or_default();
            match script_tools::load(dir, written.trim()) {
                Some(tool) if tool.status != script_tools::Status::Candidate => Effect::Authority,
                _ => Effect::Note,
            }
        }
        SAVE_SKILL | script_tools::PROMOTE_TOOL | script_tools::REQUEST_CAPABILITY => {
            Effect::Authority
        }
        #[cfg(feature = "self-improvement")]
        crate::chat::proposals::PROPOSE_CHANGE => Effect::Authority,
        _ => return None,
    })
}

/// The websites `input`'s call may act on once it is let through: the ones it names and the ones
/// this chat was allowed.
pub(in crate::chat::turn) fn sites_open(dir: &Path, chat: &str, input: &Value) -> Vec<String> {
    let allowed = grants::sites(dir, store::owner_chat(chat));
    webpage::sites(input)
        .into_iter()
        .flatten()
        .chain(allowed)
        .collect()
}

/// Where the call will really run: what the Shell connector or the launch at hand will use, not
/// what kind of chat it is. `isolated_only` then keeps it there.
pub(super) fn place(call: &Call<'_>, now: &Current) -> Place {
    let online = now.scope.network == Network::Open;
    let shell_online = online || always_online(call, now);
    match named(call.tool) {
        (Some("bash"), _) => match bash::place(&now.scope, call.dir, call.input) {
            bash::Place::Isolated => Place::Isolated,
            bash::Place::Online => Place::IsolatedOnline,
            bash::Place::Computer => Place::Host,
        },
        // The app edits files itself. Where commands are isolated in the chat's own folder, an
        // edit there can do no more than they can; one in a folder open to every chat can.
        (Some("filesystem"), _) if isolates(&now.scope, call.dir) && in_own_folder(call, now) => {
            Place::Isolated
        }
        // The person allowed exactly this, whatever runs the commands here.
        (Some("filesystem"), _) if in_allowed_folder(call, now) => Place::Isolated,
        (Some("terminal"), _) if !call.isolated => Place::Host,
        (Some("terminal"), _) if shell_online || asks_network(call.input) => Place::IsolatedOnline,
        (Some("terminal"), _) => Place::Isolated,
        (Some(computer::CONNECTOR), _) if matches!(call.target, Target::Machine { .. }) => {
            Place::Machine {
                online: now
                    .agent
                    .as_ref()
                    .and_then(|a| a.machine.as_ref())
                    .is_none_or(|m| m.network != cortex_machines::egress::MachineNetwork::None),
            }
        }
        (None, sandbox::RUN_CODE) if call.isolated && online => Place::IsolatedOnline,
        _ if call.isolated && is_native_code(call.tool) => Place::Isolated,
        _ => Place::Host,
    }
}

/// "Network for code task commands: Always on", unless Privado keeps them offline.
fn always_online(call: &Call<'_>, now: &Current) -> bool {
    bash::always_online(&now.scope, call.dir) && !crate::chat::egress::private_in(call.dir)
}

/// Whether the commands of the chat's folder are isolated here, but for one that asks to leave.
pub(super) fn isolates(scope: &SessionScope, dir: &Path) -> bool {
    bash::place(scope, dir, &Value::Null) != bash::Place::Computer
}

/// Whether a file call stays in the chat's own folder.
fn in_own_folder(call: &Call<'_>, now: &Current) -> bool {
    let (scope, tool) = (&now.scope, call.tool);
    let decision = code_auto::decision(scope, call.dir, call.chat, tool, call.input, false);
    decision == Some(reader::Decision::Run)
}

/// Whether a file call stays in a folder that the person added to the chat and lets it change.
fn in_allowed_folder(call: &Call<'_>, now: &Current) -> bool {
    use super::code_auto::locate;
    use cortex_kernel::approval::code_auto::Location;
    let roots = &now.scope.roots;
    let Some(first) = roots.first() else {
        return false;
    };
    let allowed: Vec<_> = usable(now)
        .filter(|root| root.write && root.origin == RootOrigin::AddedToChat)
        .collect();
    let is_inside = |path: &str| {
        let path = first.folder.path.join(path);
        allowed.iter().any(|root| {
            let folder = std::slice::from_ref(&root.folder.path);
            locate(folder, None, false, &path) == Location::Inside
        })
    };
    let mut paths = reader::file_paths(call.input).peekable();
    paths.peek().is_some() && paths.all(is_inside)
}

/// Whether a command of a Code folder asks to leave the isolation it has. One left running also
/// does when it asks for a network, which its isolation never has. A task's settings say where its
/// commands run, not the command.
fn leaves(call: &Call<'_>, now: &Current) -> bool {
    let networked = named(call.tool).0 == Some("terminal") && asks_network(call.input);
    runs_command(call.tool)
        && !task_commands::in_task(&now.scope)
        && (networked || asks_for_computer(call.input))
        && isolates(&now.scope, call.dir)
}

fn asks_for_computer(input: &Value) -> bool {
    input.get(bash::ON_COMPUTER) == Some(&Value::Bool(true))
}

/// Whether the app itself runs the code the model wrote, which one yes can allow in every chat
/// while it is isolated ([`sandbox::always_allowed`]).
pub(super) fn is_native_code(tool: &ChatTool) -> bool {
    #[cfg(feature = "media-extra")]
    if tool.connector_id.is_none() && tool.name == crate::chat::animation::MAKE_ANIMATION {
        return true;
    }
    tool.connector_id.is_none() && tool.name == sandbox::RUN_CODE
}

/// Whether a background command asks for a network of its own.
fn asks_network(input: &Value) -> bool {
    input.get("network").is_some_and(|v| v != false)
}

/// Whether this is a routine that may make changes, as its switch is now.
fn is_routine(call: &Call<'_>, now: &Current, presence: Presence) -> bool {
    presence != Presence::Watching
        && now
            .allow_changes
            .unwrap_or(call.mode == ApprovalMode::Autonomous)
}

/// Whether nobody watches and the person let this routine or messenger send messages and act on
/// websites, as its switch is now. "Always ask before sending messages and paying" wins.
fn by_itself(call: &Call<'_>, now: &Current, presence: Presence) -> bool {
    presence != Presence::Watching
        && now.act_outside
        && !crate::settings::always_ask_to_send(call.dir)
}

/// Whether a routine's "Allow changes" is about this call: its edits and commands, but not a
/// command left running after it, nor one on this computer in a Code folder
/// (`folder-chat-isolation`).
fn covered_by_changes(call: &Call<'_>, now: &Current) -> bool {
    let command = runs_code(call.tool);
    named(call.tool).0 != Some("terminal")
        && !(command && crate::chat::scope::shell_folder(&now.scope).is_some())
}

/// The advanced choice for every folder approved for Code, where work cannot be isolated.
fn never_asks(call: &Call<'_>, now: &Current) -> bool {
    now.code.without_isolation == code::WithoutIsolation::Never
        // One added to a chat was not approved for Code.
        && usable(now).any(|r| r.shell && r.origin != RootOrigin::AddedToChat)
        && !leaves(call, now)
}

/// Whether the chat read content from outside since the person let it work on this computer. What
/// they chose ahead of time for every folder, or for the routine, is not a yes of the chat's.
fn read_outside(call: &Call<'_>, now: &Current, presence: Presence) -> bool {
    let ahead = is_routine(call, now, presence) && covered_by_changes(call, now);
    now.outside.since(COMPUTER) && !ahead && !never_asks(call, now)
}

/// Whether the chat read anything, other than there, since the person let it act on a website or
/// machine this call uses. Evidence from a video sends its address and nothing else.
fn read_elsewhere(call: &Call<'_>, now: &Current) -> bool {
    let mut places = act_keys(call).into_iter().flatten();
    call.tool.name != VIDEO_EVIDENCE && places.any(|key| now.outside.since(&key))
}

/// The website a page tool's `input` is for, by the key of the yes to act on it; `None` where it
/// names several.
pub(in crate::chat::turn) fn page_place(input: &Value) -> Option<String> {
    match webpage::sites(input)?.as_slice() {
        [site] => Some(grants::site(site)),
        _ => None,
    }
}

/// What the person allowed for this call. Every answer is false unless a file says otherwise.
fn held(call: &Call<'_>, now: &Current, place: Place, presence: Presence) -> Held {
    let connector = named(call.tool).0;
    let in_task = task_commands::in_task(&now.scope);
    let (_, shell) = now.open;
    // Any folder the person gave the chat is one where it may edit files.
    let files = connector == Some("filesystem");
    let approved = usable(now).any(|r| r.shell || files);
    let alone = presence == Presence::Nobody;
    // A task's command left running on this computer asks each time outside Automatic, and a run
    // where nobody answers leaves none there (`permissions/session-scope`).
    let left_running = connector == Some("terminal");
    let each_time = left_running && (alone || (in_task && call.mode != ApprovalMode::Auto));
    // `run_code` of a chat without a Code folder works in no folder the person allowed.
    let loose = connector.is_none() && !approved;
    let folder = !each_time
        && !loose
        && (approved || (now.scope.global_roots && (shell || files)))
        && !folders(now, !files).is_empty();
    let routine = is_routine(call, now, presence);
    // A run that may make no changes and has nobody to ask uses nothing the chat was allowed.
    let counts = !alone || call.quiet || routine;
    let granted = |key: &str| counts && now.granted(key);
    let ahead = routine && covered_by_changes(call, now);
    // A command left running that asks for a network of its own asks each time.
    let network = (now.scope.network == Network::Open
        || (place != Place::Host
            && matches!(connector, Some("bash" | "terminal"))
            && always_online(call, now)))
        && !(left_running && asks_network(call.input));
    Held {
        folder,
        network,
        without_isolation: folder
            && (ahead || never_asks(call, now) || granted(grants::WITHOUT_ISOLATION)),
        tool: counts
            && (kept(call, now, place)
                || (is_native_code(call.tool)
                    && place == Place::Isolated
                    && sandbox::always_allowed(call.dir))),
        commands: granted(task_commands::GRANT),
        act: act_keys(call).is_some_and(|keys| keys.iter().all(|key| granted(key))),
        act_outside: by_itself(call, now, presence),
    }
}

/// The grants that together let the chat act where the call does; `None` where it acts nowhere.
pub(super) fn act_keys(call: &Call<'_>) -> Option<Vec<String>> {
    match call.target {
        Target::Machine { agent } if named(call.tool).0 == Some(computer::CONNECTOR) => {
            Some(vec![grants::machine(agent)])
        }
        _ => Some(
            webpage::sites(call.input)?
                .iter()
                .map(|s| grants::site(s))
                .collect(),
        ),
    }
}

/// The opinions that need nobody else, the strictest first: what an action in the agent's machine
/// says about itself, "Ask more often", and the agent's "ask first" list.
pub(super) fn raised(call: &Call<'_>, now: &Current, place: Place, effect: Effect) -> Vec<Raised> {
    let asks_first = |a: &agents::Agent| agents::asks_first(a, &call.tool.name);
    let stated = effect == Effect::Act
        && matches!(place, Place::Machine { .. })
        && stated(call.tool, call.input).is_some()
        && !(only_sends(call) && by_itself(call, now, who(call, now, effect).1));
    let local = matches!(effect, Effect::Code | Effect::Change { undo: false });
    let more = || local && place != Place::Isolated && now.code.ask_more_often;
    [
        (stated, Raised::Stated),
        (call.repository, Raised::Repository),
        (chosen_to_ask(call) || more(), Raised::AskMore),
        (
            call.unsaved.is_some(),
            Raised::NoRestorePoint(call.unsaved.unwrap_or(NoPoint::Failed)),
        ),
        (
            now.agent.as_ref().is_some_and(asks_first) && !kept_for_agent(call, now, place),
            Raised::AskFirst,
        ),
    ]
    .into_iter()
    .filter_map(|(asks, raised)| asks.then_some(raised))
    .collect()
}

/// Whether the person set the call's tool to "Ask" in Connections. A command left running is one of
/// the Shell's, which has the choice.
fn chosen_to_ask(call: &Call<'_>) -> bool {
    let (connector, tool) = match runs_command(call.tool) {
        true => ("bash", "run"),
        false => match call.tool.connector_id.as_deref() {
            Some(connector) => (
                super::gate_id(connector, call.target),
                call.tool.tool_name.as_str(),
            ),
            None => return false,
        },
    };
    call.host.registry().chosen_to_ask(connector, tool)
}

/// Whether the chat holds a yes for the call's tool where it runs. One for every command covers the
/// isolated ones, and never the other way round.
fn kept(call: &Call<'_>, now: &Current, place: Place) -> bool {
    if place == Place::Isolated && runs_command(call.tool) {
        return kept_for_agent(call, now, place);
    }
    let pin = pin(call);
    has_pin(call, &pin) && now.granted_as(&grant_key(call, now, place), pin.as_deref(), true)
}

/// What a yes to the call's tool is for, when it is one that can change: a connected server's, or
/// one that the assistant wrote.
pub(super) fn pin(call: &Call<'_>) -> Option<String> {
    let connector = call.tool.connector_id.as_deref()?;
    if connector == script_tools::CONNECTOR {
        return script_tools::pin(call.dir, &call.tool.tool_name);
    }
    let registry = call.host.registry();
    registry.pin(connector, &call.tool.tool_name)
}

/// Who or what a yes to the call is for, which can be another by the time it is given: the tool of a
/// connected server, or the agent of that name with all that its page says of it.
pub(super) fn about(call: &Call<'_>) -> Option<String> {
    match call.tool.name == agents::MESSAGE_AGENT {
        true => Some(handover_to(call).as_ref().map_or_else(String::new, page_of)),
        false => pin(call),
    }
}

/// The agent's id and, after it, all that its page says.
pub(in crate::chat::turn) fn page_of(agent: &agents::Agent) -> String {
    let page = serde_json::to_string(agent).unwrap_or_default();
    format!("{}\n{page}", agent.id)
}

/// The agent that the call sets to work.
fn handover_to(call: &Call<'_>) -> Option<agents::Agent> {
    let team = agents::standalone_team(call.dir);
    let named = call.input["agent"].as_str().unwrap_or_default();
    agents::by_name(&team, named).cloned()
}

/// Whether anything says what such a tool is: one that its server does not list, or a written one
/// that cannot be checked, has no yes.
fn has_pin(call: &Call<'_>, pin: &Option<String>) -> bool {
    let connector = call.tool.connector_id.as_deref().unwrap_or_default();
    pin.is_some() || !(connector.starts_with("mcp-") || connector == script_tools::CONNECTOR)
}

/// What "Always allow" on the call's card is kept under. A yes to set an agent to work is for that
/// agent.
pub(super) fn grant_key(call: &Call<'_>, now: &Current, place: Place) -> String {
    let tool = as_connector(call.tool);
    if tool.name != agents::MESSAGE_AGENT {
        return task_commands::grant_key(&tool, &now.scope, place).into();
    }
    grants::handover(&handover_to(call).map_or_else(String::new, |agent| agent.id))
}

/// Whether the chat holds a yes to its agent's "ask first" for the call's tool where it runs.
fn kept_for_agent(call: &Call<'_>, now: &Current, place: Place) -> bool {
    let (tool, pin) = (as_connector(call.tool), pin(call));
    let keys = [tool.name.clone(), task_commands::agent_key(&tool, place)];
    has_pin(call, &pin) && (keys.iter()).any(|key| now.granted_as(key, pin.as_deref(), false))
}

/// Whether all that an action in a machine says of itself is that it sends: neither that it cannot
/// be undone, nor a destructive command.
fn only_sends(call: &Call<'_>) -> bool {
    use cortex_kernel::approval::{machine_outbound, risk};
    machine_outbound(call.input) == Some(Outbound::Sends)
        && call.input.get("irreversible") != Some(&Value::Bool(true))
        && risk(call.tool, call.input).is_none()
}

/// Why an action in a machine asks for a card of its own: it says that it sends or pays, it does
/// not say what it does, or it types a destructive command.
pub(super) fn stated(tool: &ChatTool, input: &Value) -> Option<&'static str> {
    use cortex_kernel::approval::{machine_asks, risk};
    machine_asks(input).or_else(|| risk(tool, input))
}

#[cfg(test)]
mod tests;
