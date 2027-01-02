//! What a chat may use at this moment, read again for each call (change `automatic-scope`): the
//! folders, the agent and its rules, the network and the "Always allow" grants. The turn's own
//! scope, worked out once, may only narrow it, so taking something back counts at the next call.

use std::path::Path;

use cortex_tools::exposure::outside::Outside;

use super::{allow_changes, keep_here, scope_of};
use crate::chat::agents::Agent;
use crate::chat::code::{self, TaskSettings};
use crate::chat::host::Host;
use crate::chat::scheduled_runs::ScheduledRuns;
use crate::chat::turn::state_cache::TurnStateCache;
use crate::chat::{grants, store};
use crate::tools::allowed_folder::AllowedFolder;
use crate::tools::session_scope::{Network, ScopedRoot, SessionScope};

pub(in crate::chat::turn) struct Current {
    pub scope: SessionScope,
    /// The agent the call's own chat runs as.
    pub agent: Option<Agent>,
    /// A routine's "Allow changes"; `None` for a chat that no routine started.
    pub allow_changes: Option<bool>,
    /// "Send messages and act on websites" of the routine or messenger whose turn this is.
    pub act_outside: bool,
    /// The routine's person has not said yet whether it may do that by itself, as it did.
    pub needs_choice: bool,
    /// How the person set up code to run.
    pub code: TaskSettings,
    /// The folders open to every chat, and whether commands may start in them.
    pub open: (Vec<AllowedFolder>, bool),
    /// What the chat and its workers read from outside, and what the person allowed knowing it.
    pub outside: Outside,
    grants: Vec<grants::Grant>,
}

impl Current {
    /// Whether the chat holds the grant `key`: a tool's name or one of the keys in `grants`.
    pub(in crate::chat::turn) fn granted(&self, key: &str) -> bool {
        self.grants.iter().any(|g| g.tool == key)
    }

    /// The grant `key`, a tool's, for the tool as it is now: `pin` for a connected server's.
    /// `always`: only one given with "Always allow", which counts in every mode.
    pub(in crate::chat::turn) fn granted_as(
        &self,
        key: &str,
        pin: Option<&str>,
        always: bool,
    ) -> bool {
        let mut grants = self.grants.iter();
        grants.any(|g| g.tool == key && g.pin.as_deref() == pin && !(always && g.automatic))
    }
}

/// The instructions of the routines whose work `chat` does, the one that runs in it and the one that
/// started it, and whether the person saved them.
pub(in crate::chat::turn) fn instructions(
    host: &dyn Host,
    dir: &Path,
    chat: &str,
) -> Vec<(String, bool)> {
    let owner = store::owner_chat(chat);
    let cache = host.chat_state().part::<TurnStateCache>();
    let state = cache.at(dir);
    let running = host.chat_state().part::<ScheduledRuns>().task_in(owner);
    let started = (*state.workplace(owner))
        .as_ref()
        .and_then(|c| c.task_id.clone());
    let tasks = state.tasks();
    let of_chat = tasks
        .iter()
        .filter(|t| [&running, &started].contains(&&Some(t.id.clone())));
    of_chat
        .map(|t| (t.prompt.clone(), t.saved_by_person))
        .collect()
}

/// What `chat` may use now, within `turn`'s scope. A worker has its parent's folders, routine and
/// grants, and its own agent. A chat that cannot be read has no folders. Every call reads this, so
/// no program is started for it and a file that did not change is not parsed again.
pub(in crate::chat::turn) fn current(
    host: &dyn Host,
    dir: &Path,
    chat: &str,
    turn: &SessionScope,
) -> Current {
    let cache = host.chat_state().part::<TurnStateCache>();
    let runs = host.chat_state().part::<ScheduledRuns>();
    let state = cache.at(dir);
    let owner = store::owner_chat(chat);
    let parent = state.workplace(owner);
    let agent_of = |chat: &store::Workplace| {
        let id = chat.agent_id.as_deref()?;
        state.agents().iter().find(|a| a.id == id).cloned()
    };
    let parents_agent = parent.as_ref().as_ref().and_then(agent_of);
    let task_of = |id: &str| {
        let known = state.tasks().iter().find(|t| t.id == id).cloned();
        known.or_else(|| crate::chat::tasks::saved(dir, id))
    };
    let task = (parent.as_ref().as_ref()).and_then(|c| task_of(c.task_id.as_deref()?));
    // A follow-up works in a chat that is not its routine's own.
    // An agent set to work is part of the run that did it: it may change no more, and is asked
    // about what it sends itself.
    let run = host.run_chat(owner);
    let in_run = runs.task_in(&run);
    let running = match &in_run {
        Some(id) => task_of(id),
        None => task.clone(),
    };
    let grants: Vec<_> = grants::list(dir)
        .into_iter()
        .filter(|g| g.conversation == owner)
        .collect();
    let mut scope = match parent.as_ref() {
        Some(chat) => {
            let mut now = scope_of(
                chat,
                parents_agent.as_ref(),
                task.as_ref(),
                &host.code_folders(),
                turn.runtime,
                turn.hidden.clone(),
            );
            // The person let the chat they are in change a folder, not what runs in it by itself.
            if !runs.unattended(owner) {
                allow_changes(&mut now, &grants);
            }
            narrowed(turn, &now)
        }
        None => SessionScope {
            roots: Vec::new(),
            network: Network::Off,
            ..turn.clone()
        },
    };
    keep_here(&mut scope, dir);
    Current {
        scope,
        agent: if owner == chat {
            parents_agent
        } else {
            state.workplace(chat).as_ref().as_ref().and_then(agent_of)
        },
        act_outside: match runs.message(owner) {
            Some(messenger) => messenger.act_outside,
            None => {
                run == owner
                    && running
                        .as_ref()
                        .is_some_and(|t| t.act_outside == Some(true))
            }
        },
        needs_choice: (running.as_ref()).is_some_and(|t| t.needs_choice(dir)),
        // A routine that was deleted allows nothing more, as one whose switch was turned off.
        allow_changes: (running.map(|t| t.allow_changes)).or(in_run.map(|_| false)),
        code: code::load_settings(dir),
        open: crate::settings::open_folders(dir),
        outside: host.registry().outside(owner),
        grants,
    }
}

/// What both allow: a folder the turn had and the chat still has, with the lesser access. The
/// chat's own folder that is off, or replaced, since the turn began stays its folder and is refused:
/// without one, its commands would follow the rules of an ordinary chat.
fn narrowed(turn: &SessionScope, now: &SessionScope) -> SessionScope {
    let still = |root: &ScopedRoot| {
        let same = |n: &&ScopedRoot| n.folder.path == root.folder.path && n.origin == root.origin;
        let off = |n: &&ScopedRoot| root.shell && n.shell && n.folder.check().is_err();
        let mut roots = now.roots.iter();
        let same = roots.find(same).or_else(|| now.roots.iter().find(off))?;
        Some(ScopedRoot {
            write: root.write && same.write,
            shell: root.shell && same.shell,
            origin: root.origin,
            folder: AllowedFolder {
                path: root.folder.path.clone(),
                ..same.folder.clone()
            },
        })
    };
    SessionScope {
        roots: turn.roots.iter().filter_map(still).collect(),
        global_roots: turn.global_roots && now.global_roots,
        network: if turn.network == Network::Open && now.network == Network::Open {
            Network::Open
        } else {
            Network::Off
        },
        ..turn.clone()
    }
}
