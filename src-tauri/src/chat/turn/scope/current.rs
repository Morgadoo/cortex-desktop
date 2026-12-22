//! What a chat may use at this moment, read again for each call (change `automatic-scope`): the
//! folders, the agent and its rules, the network and the "Always allow" grants. The turn's own
//! scope, worked out once, may only narrow it, so taking something back counts at the next call.
//! The decision's callers read it from group 5 of the change on; until then only tests do.

use std::path::Path;

use super::scope_for;
use crate::chat::agents::{self, Agent};
use crate::chat::host::Host;
use crate::chat::{grants, store};
use crate::tools::session_scope::{Network, ScopedRoot, SessionScope};

pub(in crate::chat::turn) struct Current {
    pub scope: SessionScope,
    /// The agent the call's own chat runs as.
    pub agent: Option<Agent>,
    /// A routine's "Allow changes"; `None` for a chat that no routine started.
    pub allow_changes: Option<bool>,
    grants: Vec<String>,
}

impl Current {
    /// Whether the chat holds the grant `key`: a tool's name or one of the keys in `grants`.
    pub fn granted(&self, key: &str) -> bool {
        self.grants.iter().any(|g| g == key)
    }
}

/// What `chat` may use now, within `turn`'s scope. A worker has its parent's folders, routine and
/// grants, and its own agent. A chat that cannot be read has no folders.
pub(in crate::chat::turn) fn current(
    host: &dyn Host,
    dir: &Path,
    chat: &str,
    turn: &SessionScope,
) -> Current {
    let owner = store::owner_chat(chat);
    let parent = store::load_conversation(dir, owner).ok();
    let own = if owner == chat {
        None
    } else {
        store::load_conversation(dir, chat).ok()
    };
    let agent_of =
        |c: &store::Conversation| c.agent_id.as_deref().and_then(|id| agents::find(dir, id));
    let parents_agent = parent.as_ref().and_then(agent_of);
    let task = parent
        .as_ref()
        .and_then(|c| c.task_id.clone())
        .and_then(|id| {
            crate::chat::tasks::load(dir)
                .into_iter()
                .find(|t| t.id == id)
        });
    let scope = match &parent {
        Some(conversation) => narrowed(
            turn,
            &scope_for(
                conversation,
                parents_agent.as_ref(),
                task.as_ref(),
                &host.code_folders(),
                turn.runtime,
                turn.hidden.clone(),
            ),
        ),
        None => SessionScope {
            roots: Vec::new(),
            network: Network::Off,
            ..turn.clone()
        },
    };
    Current {
        scope,
        agent: if owner == chat {
            parents_agent
        } else {
            own.as_ref().and_then(agent_of)
        },
        allow_changes: task.map(|t| t.allow_changes),
        grants: grants::list(dir)
            .into_iter()
            .filter(|g| g.conversation == owner)
            .map(|g| g.tool)
            .collect(),
    }
}

/// What both allow: a folder the turn had and the chat still has, with the lesser access.
fn narrowed(turn: &SessionScope, now: &SessionScope) -> SessionScope {
    let still = |root: &ScopedRoot| {
        let same = now
            .roots
            .iter()
            .find(|n| n.path == root.path && n.origin == root.origin)?;
        Some(ScopedRoot {
            write: root.write && same.write,
            shell: root.shell && same.shell,
            ..root.clone()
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
