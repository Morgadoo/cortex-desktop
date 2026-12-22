//! What the app knows about a tool call, for the one decision (change `automatic-scope`, D2):
//! its effect from the tool and its arguments, the place it will really run in, and what the
//! person allows now. What the model says about the call is not read, except by [`stated`], which
//! can only add a card.
//!
//! The callers ask through here from group 5 of the change on; until then only tests do.

use std::path::{Path, PathBuf};

use cortex_kernel::approval::code_auto as reader;
use cortex_kernel::approval::decide::{
    Effect, Facts, Held, Mode, Outward, Place, Presence, Raised,
};
use cortex_kernel::approval::{names_protected, sends_or_pays, Outbound, PROTECTED};
use serde_json::Value;

use super::{code_auto, reads_only, task_commands, ApprovalMode, ChatTool};
use crate::chat::computer::{self, Target};
use crate::chat::host::Host;
use crate::chat::tool_names::*;
use crate::chat::turn::scope::current::Current;
use crate::chat::{
    agents, code, deferred, grants, media, org, sandbox, script_tools, terminal, webpage,
};
use crate::tools::connectors::bash;
use crate::tools::session_scope::Network;

/// A call as its turn makes it.
pub(in crate::chat::turn) struct Call<'a> {
    pub host: &'a dyn Host,
    pub dir: &'a Path,
    pub chat: &'a str,
    pub tool: &'a ChatTool,
    pub input: &'a Value,
    pub mode: ApprovalMode,
    pub target: &'a Target,
    /// Whether the turn's restore point of the task's worktree was saved, so a delete can be put
    /// back.
    pub restore_point: bool,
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
    let (mode, presence) = who(call, now);
    Facts {
        mode,
        presence,
        effect,
        place,
        held: held(call, now, place, presence),
        raised: raised(call, now, place, effect).or(opinion),
    }
}

/// The mode and who can answer. A routine is a mode of the chat's with nobody there, and its
/// "Allow changes" counts as it is now.
fn who(call: &Call<'_>, now: &Current) -> (Mode, Presence) {
    let presence = if !call.mode.unattended() {
        Presence::Watching
    } else if super::pauses_for_approval(call.host, call.chat) {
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

/// The connector and tool a call is read as: `terminal_start` is a command like the Shell's.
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
        (None, name) => handled(name, call.input, call.dir).unwrap_or(Effect::Unknown),
    }
}

/// A command or a file call, read by the Code folder's own reader over every folder the call may
/// reach.
fn command_or_file(call: &Call<'_>, now: &Current, place: Place) -> Effect {
    let (connector, name) = named(call.tool);
    let tool = ChatTool {
        connector_id: connector.map(str::to_string),
        tool_name: name.into(),
        ..call.tool.clone()
    };
    if code_auto::names_protected(call.dir, call.chat, &tool, call.input) {
        return Effect::Protected(PROTECTED);
    }
    let roots = folders(call.dir, now, connector != Some("filesystem"));
    let scratch = code_auto::scratch(call.dir, call.chat);
    let isolated = place == Place::Isolated;
    let locate = |path: &Path| code_auto::locate(&roots, scratch.as_deref(), isolated, path);
    let on_main = || roots.first().is_none_or(|root| code_auto::on_main(root));
    match reader::effect(&tool, call.input, isolated, locate, on_main) {
        Some(Effect::Delete { restorable }) => Effect::Delete {
            restorable: restorable && call.restore_point,
        },
        Some(effect) => effect,
        None => Effect::Unknown,
    }
}

/// The folders a command, or a file call, may reach: the chat's own first, then the ones open to
/// every chat, where the account allows it.
fn folders(dir: &Path, now: &Current, command: bool) -> Vec<PathBuf> {
    let own = now.scope.roots.iter().filter(|r| !command || r.shell);
    let mut roots: Vec<PathBuf> = own.map(|r| r.path.clone()).collect();
    let (open, shell) = crate::settings::open_folders(dir);
    if now.scope.global_roots && !task_commands::in_task(&now.scope) && (shell || !command) {
        roots.extend(open);
    }
    roots
        .into_iter()
        .filter_map(|r| r.canonicalize().ok())
        .collect()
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
        computer::CONNECTOR if matches!(place, Place::Machine { .. }) => return Effect::Act,
        // On the person's own screen a click can do anything.
        computer::CONNECTOR => return Effect::Unknown,
        "browser" if name == "fetch" => return Effect::Act,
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

/// What a tool's name says it does to others, the strictest first.
fn by_name(name: &str) -> Option<Effect> {
    let lower = name.to_ascii_lowercase();
    let deletes = ["delete", "remove", "unlink", "rmdir"];
    match sends_or_pays(name) {
        Some(Outbound::Pays) => Some(Effect::Outside(Outward::Pay)),
        Some(Outbound::Sends) if lower.contains("publish") => {
            Some(Effect::Outside(Outward::Publish))
        }
        _ if deletes.iter().any(|w| lower.contains(w)) => {
            Some(Effect::Delete { restorable: false })
        }
        Some(Outbound::Sends) => Some(Effect::Outside(Outward::Send)),
        None => None,
    }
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
        // Their turns' own calls are decided one by one.
        DELEGATE | agents::MESSAGE_AGENT => Effect::Read,
        deferred::FIND_TOOLS
        | "unload_tools"
        | "context_status"
        | "fold_context"
        | crate::chat::engine::READ_TOOL_OUTPUT
        | super::ASK_USER
        | terminal::READ
        | webpage::BROWSER_VIEW
        | script_tools::RUN_SCRIPT => Effect::Read,
        REMEMBER | FORGET | KNOWLEDGE_WRITE | PROPOSE_DECISION | UPDATE_PLAN | CANVAS
        | ADD_TODO | COMPLETE_TODO | UPDATE_TODO | PROPOSE_TODOS => Effect::Note,
        agents::NOTEBOOK_TOOL | media::GENERATE_IMAGE | terminal::STOP => Effect::Note,
        #[cfg(feature = "media-extra")]
        crate::chat::videogen::GENERATE_VIDEO => Effect::Note,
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
        webpage::BROWSER_ACT | VIDEO_EVIDENCE => match sites(input) {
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

/// Every site a call names, for the card and the grants; `None` when an address is missing or is
/// not `http` or `https`, which nothing opens.
pub(in crate::chat::turn) fn sites(input: &Value) -> Option<Vec<String>> {
    let steps = input["steps"].as_array().into_iter().flatten();
    let next = steps.filter_map(|s| s.get("goto"));
    let mut sites = Vec::new();
    for address in std::iter::once(&input["url"]).chain(next) {
        let url = url::Url::parse(address.as_str()?.trim()).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        let host = url.host_str()?.to_ascii_lowercase();
        if !sites.contains(&host) {
            sites.push(host);
        }
    }
    Some(sites)
}

/// Where the call will really run. `isolated_only` then keeps it there.
fn place(call: &Call<'_>, now: &Current) -> Place {
    let scope = &now.scope;
    let settings = code::load_settings(call.dir);
    let in_task = task_commands::in_task(scope);
    let sandbox = bash::Backends::detect_for(call.dir).any();
    let task = |online: bool| match (sandbox, online) {
        (false, _) => Place::Host,
        (true, true) => Place::IsolatedOnline,
        (true, false) => Place::Isolated,
    };
    let online = scope.network == Network::Open;
    let shell_online = online || settings.shell_network == code::ShellNetwork::Always;
    match named(call.tool) {
        (Some("bash"), _) if in_task => task(shell_online),
        (Some("filesystem"), _) if in_task => task(false),
        (Some("terminal"), _)
            if in_task && settings.background != code::TaskBackground::Computer =>
        {
            task(shell_online || asks_network(call.input))
        }
        (Some(computer::CONNECTOR), _) if matches!(call.target, Target::Machine { .. }) => {
            Place::Machine {
                online: now
                    .agent
                    .as_ref()
                    .and_then(|a| a.machine.as_ref())
                    .is_none_or(|m| m.network != cortex_machines::egress::MachineNetwork::None),
            }
        }
        // Outside a task `run_code` has a sandbox of its own; in one it is the Shell's.
        (None, sandbox::RUN_CODE) if in_task => task(shell_online),
        (None, sandbox::RUN_CODE) if sandbox::isolated(&Default::default(), call.dir) => {
            if online {
                Place::IsolatedOnline
            } else {
                Place::Isolated
            }
        }
        #[cfg(feature = "media-extra")]
        (None, crate::chat::animation::MAKE_ANIMATION) if sandbox::render::isolated(call.dir) => {
            Place::Isolated
        }
        _ => Place::Host,
    }
}

/// Whether a background command asks for a network of its own.
fn asks_network(input: &Value) -> bool {
    input.get("network").is_some_and(|v| v != false)
}

/// What the person allowed for this call. Every answer is false unless a file says otherwise.
fn held(call: &Call<'_>, now: &Current, place: Place, presence: Presence) -> Held {
    let connector = named(call.tool).0;
    let in_task = task_commands::in_task(&now.scope);
    let (_, shell) = crate::settings::open_folders(call.dir);
    let approved = now.scope.roots.iter().any(|r| r.shell);
    // A task's command left running on this computer asks each time (`permissions/session-scope`).
    let each_time = in_task && connector == Some("terminal");
    // `run_code` of a chat without a Code folder works in no folder the person allowed.
    let loose = connector.is_none() && !approved;
    let folder = !each_time
        && !loose
        && (approved || (now.scope.global_roots && shell))
        && !folders(call.dir, now, true).is_empty();
    let routine = presence != Presence::Watching && now.allow_changes == Some(true);
    let network = now.scope.network == Network::Open
        || (in_task && code::load_settings(call.dir).shell_network == code::ShellNetwork::Always);
    Held {
        folder,
        network,
        without_isolation: folder && (routine || now.granted(grants::WITHOUT_ISOLATION)),
        tool: now.granted(&call.tool.name)
            || (connector.is_none()
                && call.tool.name == sandbox::RUN_CODE
                && place == Place::Isolated
                && sandbox::always_allowed(call.dir)),
        commands: now.granted(task_commands::GRANT),
        act: match call.target {
            Target::Machine { agent } if connector == Some(computer::CONNECTOR) => {
                now.granted(&grants::machine(agent))
            }
            _ => sites(call.input)
                .is_some_and(|s| s.iter().all(|site| now.granted(&grants::site(site)))),
        },
        act_outside: routine && !crate::settings::always_ask_to_send(call.dir),
    }
}

/// The opinions that need nobody else: the agent's "ask first" list, "Ask more often", and what
/// an action in the agent's machine says about itself.
fn raised(call: &Call<'_>, now: &Current, place: Place, effect: Effect) -> Option<Raised> {
    let name = &call.tool.name;
    if now
        .agent
        .as_ref()
        .is_some_and(|a| agents::asks_first(a, name))
        && !now.granted(name)
    {
        return Some(Raised::AskFirst);
    }
    if effect == Effect::Act && matches!(place, Place::Machine { .. }) && stated(call.input) {
        return Some(Raised::Stated);
    }
    let local = matches!(effect, Effect::Code | Effect::Change { undo: false });
    (local && place == Place::Host && code::load_settings(call.dir).ask_more_often)
        .then_some(Raised::AskMore)
}

/// Whether an action says that it sends or pays, or does not say what it does.
fn stated(input: &Value) -> bool {
    cortex_kernel::approval::machine_asks(input).is_some()
}

mod tests;
