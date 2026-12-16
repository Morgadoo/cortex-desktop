# Design: session-scope-permissions

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

**Where roots come from.** `FilesystemConnector` and `BashConnector` are built from the account settings at startup (`src-tauri/src/tools.rs:71-72`) and rebuilt when settings are saved (`tools/commands.rs:306-320`, `on_settings_saved`). Each holds `allowed_roots: RwLock<Vec<PathBuf>>` (`tools/connectors/filesystem.rs:23`, `bash.rs:29`) filled from `filesystem_allowed_roots` (`settings.rs:25,51`; `bash.rs:103-111`). `FilesystemCore::resolve_within_roots` (`filesystem.rs:77-…`) sanitises the path, resolves a relative one against the first root, canonicalises it (or its parent for a new file), and accepts it only if it starts with a canonical root and is not under a protected app folder. `BashConnector::resolve_workdir` (`bash.rs:54-100`) does the same for the command's working directory.

**Who writes the global list.** Four places in the interface, all by loading the settings, pushing a path and saving:
- `chat/send.ts:36-47`: after `chat_create_worktree`, the new worktree folder.
- `chat/home-view.ts:209-220` (`pickWorkdir`): the Code folder, **and** it switches on `filesystem_write_enabled` and `bash_enabled` for the whole account.
- `chat/composer/pickers.ts:12-19` (`grantFolder`, from the + menu's "Add a folder…", `plus-menu.ts:82`).
- `pages/tasks.ts:155-161`: a scheduled task's watched folder.

Report 02 names only the first two; report 08 names only the first.

**How calls reach a connector.** A chat turn builds `CallContext { conversation, whole, .. }` (`src-tauri/src/chat/turn/tools.rs:278`) and calls `registry.dispatch_with_transport` (`crates/cortex-tools/src/registry/dispatch.rs:54`). The `Connector` trait (`registry/connector.rs:148`) has `invoke(&self, tool_name, input)`: **no call context reaches the connector**, so a connector cannot know which chat is calling. `readiness()` is also context-free.

**Name clash.** `cortex-tools` already has `exposure::Scope` (`exposure.rs:249`: `Run`, `Conversation`, `Session`), used to key what a conversation has been exposed to. The report's `Scope { roots, network, runtime }` is a different thing; this design names it `SessionScope`.

**Other per-session inputs that exist.** A conversation has `workdir` (`crates/cortex-store/src/store.rs:77`), set once when the chat is created from `TurnRequest.workdir` (`turn/engine.rs:480-492`). An agent has `code_network` (`automation/agents.rs:82`), applied to `run_code` through `sandbox::agent_env` (`engine/runner.rs:469-471`). The terminal tool runs in the conversation's folder (`engine/runner.rs:356-358`). A scheduled task's `Frequency::NewFiles { folder }` (`automation/tasks.rs:46`) reads files from that folder.

## Goals / Non-Goals

**Goals:**
- A folder given to one chat, task or worktree is usable only there.
- No path to the global list except the user adding a folder in Settings → Permissions.
- One type that R3 and R6 extend, instead of a second permission model.

**Non-Goals:**
- Sandboxing shell commands (R3), network allow-lists (R6), app capabilities (R5/R6).

## Decisions

### D1. `SessionScope` in `cortex-tools`, passed in `CallContext`

New module `crates/cortex-tools/src/session_scope.rs` (crate, no Tauri, used by both the app's connectors and the chat engine):

```rust
pub struct SessionScope {
    /// Folders this session may use, beyond the ones open to every chat.
    pub roots: Vec<ScopedRoot>,
    /// Whether the folders open to every chat (Settings → Permissions) apply too.
    pub global_roots: bool,
    pub network: Network,
    pub runtime: Runtime,
}
pub struct ScopedRoot { pub path: PathBuf, pub write: bool, pub shell: bool, pub origin: RootOrigin }
pub enum RootOrigin { ChatFolder, Worktree, AddedToChat, TaskFolder }
pub enum Network { Open, Off }          // R1: only run_code reads it
pub enum Runtime { Sandbox, Workbench } // R1: recorded; R3/R6 add Container and Machine
impl SessionScope { pub fn global() -> Self /* no own roots, global_roots: true, Open, Sandbox */ }
```

`CallContext` (`registry.rs:29`) gains `scope: Option<&'a SessionScope>`; `None` means `SessionScope::global()`, which is exactly today's behaviour, so callers outside chat turns (settings pages testing a connector, the local API, MCP resource indexing) keep working unchanged.

The `Connector` trait gains two defaulted methods:

```rust
async fn invoke_in(&self, tool: &str, input: Value, scope: &SessionScope) -> Result<Value, ToolError> { self.invoke(tool, input).await }
fn readiness_in(&self, scope: &SessionScope) -> Readiness { self.readiness() }
```

`dispatch_with_transport`, `invoke_once_retrying` and `invoke_read_only` call `invoke_in` with the context's scope. Only `FilesystemConnector` and `BashConnector` override them; MCP, email and browser connectors are unaffected.

*Rejected:* a registry-side map `conversation id → roots` that connectors look up. Connectors would need the conversation id anyway, the map would be a second source of truth beside the conversation file, and scheduled runs and agents (keyed by run, not conversation) would need a third key. Passing the computed scope with the call keeps one computation per turn and nothing to keep in sync.

*Rejected:* one connector instance per session. Connectors hold HTTP clients and state; rebuilding them per chat is costly and breaks the single registry the approval gate and exposure tracker rely on.

### D2. Resolving paths against a scope

`FilesystemCore::resolve_within_roots` and `BashConnector::resolve_workdir` take the root list as an argument instead of reading `self.allowed_roots`. The list is `scope.roots` (with their `write`/`shell` flags) followed by the global roots when `scope.global_roots`. Write tools require a root with `write` (session roots) or the global `filesystem_write_enabled` (global roots); the shell requires `shell` (session roots) or `bash_enabled` (global roots). A relative path resolves against the session's first root if it has one (its Code folder), else the first global root. Canonicalisation, symlink handling, the protected-folder check and Windows prefix handling stay as they are.

`readiness_in` reports ready when the session has a usable root even if the global list is empty, so a Code chat gets file tools without any global folder.

### D3. Computing the scope for a turn

New module `src-tauri/src/chat/turn/scope.rs` (layer 2, `turn/`): `scope_for(conversation, agent, task) -> SessionScope`, called once in `run` (`turn/engine.rs`) and stored in `TurnSteps`, then lent to every `CallContext` the turn builds.
- Conversation `workdir` → `ScopedRoot { write: true, shell: true, origin: ChatFolder or Worktree }` (what `pickWorkdir` gave the whole account before, now given to this chat only).
- Conversation `folders` (new `Vec<String>` on `Conversation`, filled by "Add a folder…") → read-only roots, `origin: AddedToChat`.
- A scheduled run's task with `NewFiles { folder }` → read-only root, `origin: TaskFolder`.
- Agent `code_network: false` → `Network::Off`; otherwise `Open`. `run_code` reads `scope.network` instead of looking the agent up (`runner.rs:469-471`).
- `runtime` mirrors what `run_code` uses today (`bench(host)` → `Workbench`, else `Sandbox`).
- `global_roots: true` for every session in R1. R6 sets it to `false` for agents with a machine.

### D4. No more writes to the global list from chats

- `send.ts`: after `chat_create_worktree`, the worktree becomes the chat's `workdir` only.
- `home-view.ts` `pickWorkdir`: after R0.7's confirmation, the folder is added to `code_folders` (a new account setting: folders approved for Code chats on this computer; not readable by any chat by itself) and remembered as the default Code folder; it no longer touches `filesystem_allowed_roots`, `filesystem_write_enabled` or `bash_enabled`.
- `pickers.ts` `grantFolder` → a new backend command `chat_add_chat_folder(conversation_id)` that opens the native folder picker itself and appends the result to that conversation's `folders`. For a chat not yet sent, the composer keeps the picked path and sends it as `folders` in `chat_send`, where it is accepted only if it was picked through the native dialog in this app session (the backend remembers paths returned by `pick_directory` in `ChatState`).
- `tasks.ts`: the watched folder stays in the task only.
- A unit test reads the interface sources and fails if `filesystem_allowed_roots` is assigned or pushed anywhere except `settings/permissions.ts`, so the leak cannot come back unnoticed.

### D5. The backend validates a chat's folder

`chat_send` with a new conversation and a `workdir` accepts it only if, after canonicalisation, it is inside a folder in `code_folders`, or `git worktree list --porcelain` run in such a folder lists it. `chat_create_worktree(dir, …)` refuses a `dir` that is not inside `code_folders`. `.git` folders are refused (R0.6). A refused folder is an error shown as a toast; the chat is not created.

### Platforms

Path checks reuse the existing canonicalisation, which already handles Windows `\\?\` prefixes (`filesystem.rs`, `Prefix`) and macOS `/private` symlinks. `git worktree list` behaves the same on all three. The native folder picker is `tauri-plugin-dialog` on all three.

## Security

**Threats and what stops them:**
1. *Injected instructions in chat A ask for chat B's files.* B's folder is in B's scope only; A's file tools resolve against A's roots plus the global list and refuse the path (`AccessDenied`).
2. *Path tricks* (`..`, absolute paths, symlinks out of a root, Windows device paths). Unchanged canonicalise-then-`starts_with` check, now applied per scope; the protected app folders stay refused inside any root.
3. *The interface (or a script injected into it) names an arbitrary folder as a chat's workdir.* D5: the backend accepts only approved Code folders, their worktrees, or folders the native picker returned in this session. Today the same page can rewrite the global list through `saveAppSettings`; that path remains for Settings → Permissions and is not widened.
4. *Leaks into the global list.* D4 removes the four writers and adds the source test; the Rust test `creating_a_worktree_leaves_global_roots_unchanged` checks the backend side.
5. *Shell commands reaching outside the folder.* Not solved here: a command runs on the host with the folder as working directory and can `cd` elsewhere. It still needs approval under the chat's approval mode as today, and smart-approve still flags commands that touch the app's own files. R3 confines it in a container (C1). The proposal says so in "Out of scope".
6. *Network from code an agent runs.* `Network::Off` for agents without `code_network`, as today, now read from the scope.

**What stays approved and what stays denied:**
- Folders in the global list stay readable by every chat, with the global write and shell switches as today.
- A chat's Code folder or worktree gets read, write and shell for that chat only; other chats get nothing from it.
- A folder added from the composer is read-only for that chat.
- Tool policies (allow, ask, deny per tool), approval modes, "Always allow" (kept per conversation in `ChatState.allowed`) and the exposure tracker are unchanged.
- Calls without a scope (outside chat turns) behave exactly as today.

**How worktree roots stop leaking:** a worktree's path is only ever stored as that conversation's `workdir`; no code path writes it to settings; the source test and the Rust test guard both sides.

## How it is tested

Rust:
- `cortex-tools/src/session_scope.rs`: `global_scope_matches_todays_behaviour`.
- `tools/connectors/filesystem/tests.rs`: `session_a_cannot_read_session_b_root`; `global_roots_apply_to_every_session`; `a_session_root_without_write_refuses_writes`; `a_symlink_out_of_a_session_root_is_refused`; `protected_folders_stay_refused_inside_a_session_root`.
- `bash.rs` tests: `the_shell_needs_a_shell_root`; `workdir_outside_the_session_is_refused`.
- `turn/engine/turn_tests.rs`: `two_chats_with_different_folders_do_not_see_each_other` (two `TestHost` turns, each asks the scripted model to read the other's file; both get an access error); `an_agent_without_code_network_runs_code_offline`.
- `chat/commands` or `toolkit/code/tests.rs` (temporary repositories): `creating_a_worktree_leaves_global_roots_unchanged`; `a_worktree_of_an_approved_folder_is_accepted`; `an_unapproved_workdir_is_refused`.

Interface: `core/roots-writers.test.ts` (`only the permissions page writes the global folder list`); `chat/composer` logic for pending folders where it is pure.

In the running app (Linux, macOS, Windows): open two Code chats on two different folders and ask each to list the other's folder (refused); create a worktree chat and check Settings → Permissions is unchanged; add a folder from + in one chat and check another chat cannot read it; run `/security-review` on the branch and attach the result to the PR.

## Implementation notes

Changes to the decisions above, made while implementing:

- D1: the trait also gains `invoke_read_only_in` (scheduled read-only runs keep their scope) and `tools_in` (a Code chat is offered `fs_write` and the shell when its own folder allows them, though the account's switches are off); the registry gains `all_manifests_in(scope)`, which the turn uses to list its tools.
- D3: the chat's `workdir` becomes a root only if it passes the D5 check again when the turn starts (inside `code_folders`, or a worktree git lists for one). A conversation that got its folder another way (an imported Claude Code or Codex session, a file edited by hand) gets no access from it. The terminal tool starts in the scope's shell folder, not in the raw `workdir`. A sub-agent worker inherits its parent chat's `workdir` and `folders`, so it keeps the parent's scope.
- D3: `network` is `Open` only for an agent with `code_network`; every other chat's `run_code` is offline, as it already was (`run_in` with no agent environment has no network). `SessionScope::global()` keeps `Open`, as no connector reads it.
- D4: `chat_add_chat_folder(conversation_id, dir)` takes a folder the page got from `pick_directory`, and accepts it only if that picker returned it in this run (`PickedFolders` in `ChatState`); one mechanism for both the open chat and the pending one.
- D4/D5: `code_folders` is written only by `chat_approve_code_folder(dir)`, which requires a folder just returned by the picker (or the repository of a picked `.git` folder); `save_app_settings` keeps the stored list whatever the page sends, so a script in the page cannot approve a folder.
- Files an agent attaches to `message_agent` (`read_shared`) are read through the Filesystem connector in the sender's scope, with the file tools' rules; before, any absolute path was read.
- Threat 3 also covers a scheduled task's watched folder: `chat_save_task` accepts a new or changed `NewFiles` folder only if the picker returned it in this run.

## Risks / Trade-offs

- [A user relied on "Add a folder…" opening a folder to every chat] → the Settings page offers the global list with a hint pointing to it; the composer toast says "this chat".
- [Old worktree paths already in the owner's global list] → left as they are (no migration rule); the owner removes them in Settings.
- [A connector added later forgets `invoke_in`] → the default calls `invoke`, which uses only global roots, so it fails closed for session folders rather than open.
- [`git worktree list` is slow on huge repositories] → it runs once per new chat with a workdir, not per turn.

## Migration Plan

None. `code_folders` starts empty; the first Code folder chosen after this change goes through R0.7's confirmation and is added there.

## Open Questions

None that change the approach. R0.7's dialog text must say the folder is for this chat; that text belongs to R0.7 and is updated here if R0.7 merges first.
