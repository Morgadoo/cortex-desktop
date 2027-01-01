//! Where a Shell command runs: isolated, for a code task and for a chat in a Code folder, or on
//! this computer. One answer for the approval, which asks first, and for the connector, which
//! runs the command there or not at all.

use std::path::Path;

use serde_json::{json, Value};

use super::isolation::Backends;
use crate::tools::session_scope::{Network, RootOrigin, ScopedRoot, SessionScope};

/// The input key the chat sets on a command that was decided as isolated (change
/// `code-run-in-worktree`): it runs isolated or not at all, never on the host.
pub(crate) const ISOLATED_ONLY: &str = "isolated_only";

/// The input key with which the app gives a program and its arguments instead of a command line,
/// where a shell cannot carry them. `command` then says the same for people to read. Neither key
/// is taken from who calls the tool (`turn::tools::keep_offered`).
pub(crate) const SCRIPT: &str = "script";

/// The input key with which the model asks for a command of a Code folder to run on this computer
/// (change `folder-chat-isolation`), for what isolation leaves out: the network, the home folder
/// and changes to the repository's Git. The person is asked first.
pub(crate) const ON_COMPUTER: &str = "on_computer";

/// [`ON_COMPUTER`] as the tools that run commands describe it to the model.
pub(crate) fn on_computer_property() -> Value {
    json!({
        "type": "boolean",
        "description": "Run directly on this computer instead of isolated, with the network, the \
            home folder and Git. Only when the command needs that: the user is asked first."
    })
}

/// Where a command runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// Isolated, with no network.
    Isolated,
    /// Isolated, with the network the person opened for code.
    Online,
    /// On this computer, with the person's own access to it.
    Computer,
}

/// Where the command `input` describes will run in `scope`. Blocks the first time (it asks Podman
/// for its version).
pub(crate) fn place(scope: &SessionScope, config_dir: &Path, input: &Value) -> Place {
    let isolated = work_root(scope).is_some_and(|root| {
        !asks_for_computer(root, input) && Backends::for_folder(config_dir, &root.folder.path).any()
    });
    if !isolated {
        Place::Computer
    } else if online(scope, config_dir) {
        Place::Online
    } else {
        Place::Isolated
    }
}

/// Whether the commands of `scope` may use the network: the session's rule, or always when the
/// user chose so in the code tasks' settings, which say nothing of a folder added to a chat.
/// Never with Privado on.
pub(super) fn online(scope: &SessionScope, config_dir: &Path) -> bool {
    (scope.network == Network::Open || always_online(scope, config_dir))
        && !crate::chat::egress::private_in(config_dir)
}

/// "Network for code task commands: Always on", where it counts.
pub(crate) fn always_online(scope: &SessionScope, config_dir: &Path) -> bool {
    added_folder(scope).is_none()
        && crate::chat::code::load_settings(config_dir).shell_network
            == crate::chat::code::ShellNetwork::Always
}

/// The folder added to a chat that its commands work in and can change, when it is that one.
pub(crate) fn added_folder(scope: &SessionScope) -> Option<&Path> {
    work_root(scope)
        .filter(|root| root.write && root.origin == RootOrigin::AddedToChat)
        .map(|root| root.folder.path.as_path())
}

/// The folder that the commands of `scope` work in and can change, whatever it is to the chat.
pub(crate) fn changed_folder(scope: &SessionScope) -> Option<&Path> {
    work_root(scope)
        .filter(|root| root.write)
        .map(|root| root.folder.path.as_path())
}

/// Whether a code task's commands in `scope` run isolated and offline.
#[cfg(test)]
pub(crate) fn task_sandboxed(scope: &SessionScope, config_dir: &Path) -> bool {
    place(scope, config_dir, &Value::Null) == Place::Isolated
}

/// Whether a sandbox for code tasks can run here at all (bubblewrap or Podman).
pub(crate) fn sandbox_available() -> bool {
    Backends::detect().any()
}

/// Whether a call the approval already placed is a command on this computer.
pub(crate) fn on_this_computer(connector_id: &str, tool_name: &str, input: &Value) -> bool {
    (connector_id, tool_name) == ("bash", "run")
        && input.get(ISOLATED_ONLY) != Some(&Value::Bool(true))
}

/// The folder the session's commands work in, and the only one they can change when isolated: a
/// code task's worktree, the Code folder of a chat, or the folder the person lets it change.
pub(super) fn work_root(scope: &SessionScope) -> Option<&ScopedRoot> {
    scope
        .roots
        .iter()
        .find(|root| root.shell && root.origin != RootOrigin::TaskFolder)
}

/// The code task's worktree, when the session is a code task's (R3.2).
pub(super) fn task_root(scope: &SessionScope) -> Option<&ScopedRoot> {
    work_root(scope).filter(|root| root.origin == RootOrigin::Worktree)
}

/// Whether the command asks to run on this computer. A code task's never does: its settings say
/// where its commands run.
pub(super) fn asks_for_computer(root: &ScopedRoot, input: &Value) -> bool {
    root.origin != RootOrigin::Worktree && input.get(ON_COMPUTER) == Some(&Value::Bool(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope(path: &Path, origin: RootOrigin) -> SessionScope {
        SessionScope {
            roots: vec![ScopedRoot {
                folder: path.into(),
                write: true,
                shell: true,
                origin,
            }],
            network: Network::Off,
            ..SessionScope::global()
        }
    }

    #[test]
    fn the_network_of_code_tasks_is_not_for_a_folder_added_to_a_chat() {
        let (data, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut code = crate::chat::code::load_settings(data.path());
        code.shell_network = crate::chat::code::ShellNetwork::Always;
        crate::chat::code::save_settings(data.path(), code).unwrap();
        let on = |origin| online(&scope(folder.path(), origin), data.path());
        assert!(on(RootOrigin::ChatFolder) && on(RootOrigin::Worktree));
        assert!(!on(RootOrigin::AddedToChat));
    }

    #[test]
    fn isolated_commands_have_no_network_with_privado_on() {
        let folder = tempfile::tempdir().unwrap();
        let data = crate::chat::egress::private_folder(false);
        let mut code = crate::chat::code::load_settings(data.path());
        code.shell_network = crate::chat::code::ShellNetwork::Always;
        crate::chat::code::save_settings(data.path(), code).unwrap();
        let mut scope = scope(folder.path(), RootOrigin::Worktree);
        for network in [Network::Off, Network::Open] {
            scope.network = network;
            assert!(!online(&scope, data.path()));
            assert_ne!(place(&scope, data.path(), &Value::Null), Place::Online);
        }
        crate::chat::egress::set_private(data.path(), false);
        assert!(online(&scope, data.path()));
    }

    #[test]
    fn a_folder_is_isolated_unless_its_command_asks_or_the_apps_data_is_in_it() {
        let (data, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let at =
            |root: &Path, origin, input: Value| place(&scope(root, origin), data.path(), &input);
        let asking = || json!({ (ON_COMPUTER): true });
        let expected = if sandbox_available() {
            Place::Isolated
        } else {
            Place::Computer
        };
        let (chat, task) = (RootOrigin::ChatFolder, RootOrigin::Worktree);
        if sandbox_available() {
            let mut online = scope(folder.path(), chat);
            online.network = Network::Open;
            assert_eq!(place(&online, data.path(), &Value::Null), Place::Online);
        }
        assert_eq!(at(folder.path(), chat, Value::Null), expected);
        assert_eq!(at(folder.path(), chat, asking()), Place::Computer);
        // A task's settings say where its commands run, not the command.
        assert_eq!(at(folder.path(), task, asking()), expected);
        let inside = data.path().join("chat");
        std::fs::create_dir(&inside).unwrap();
        assert_eq!(
            place(&scope(data.path(), chat), &inside, &Value::Null),
            Place::Computer
        );
        // One the person lets the chat change is as its own; one it only reads has no commands.
        let added = RootOrigin::AddedToChat;
        assert_eq!(at(folder.path(), added, Value::Null), expected);
        assert_eq!(at(folder.path(), added, asking()), Place::Computer);
        let mut reading = scope(folder.path(), added);
        (reading.roots[0].write, reading.roots[0].shell) = (false, false);
        assert_eq!(place(&reading, data.path(), &Value::Null), Place::Computer);
        assert_eq!(
            place(&SessionScope::global(), data.path(), &Value::Null),
            Place::Computer
        );
    }
}
