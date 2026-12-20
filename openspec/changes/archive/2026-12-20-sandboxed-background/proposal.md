## Why

Roadmap phase **R3** (Código), package R3.18 `task-commands-always-sandboxed`, from the manual test of R1.4 on 18/12 (`openspec/changes/r14-code-isolation`, "Out of scope").

R1.4's test found that a code task is safe only through its Shell `run`, which runs in the task's sandbox. Four gaps remain:

1. A **background command** (`terminal_start`: a dev server, a watcher) runs on this computer with the user's own access. #166 made it ask in every mode and never start unattended, which is safe but means a card for every dev server and no way for a scheduled run to start one.
2. With the **Shell off** (the default on a new profile since #161) a code task has no `run` at all, so the model falls back to background commands: the unsafe path is the only one left.
3. Settings → Privacy lists "Always allow" grants by raw names (`bash__run`, `task_commands`).
4. "Always allow" on a background command's card keeps nothing.

And a small one: a failed step's badge in the transcript says "failed" in English in every language.

## What Changes

- In a code task, a background command runs in the task's sandbox (bubblewrap): only the worktree writable, the rest of the system read-only, the home folder and other folders absent, no network. It goes through the approval mode like the task's `run`: one yes covers the task's next commands, and "Do everything" and a scheduled run start it without a card unless it is hard to undo.
- New advanced setting, "Background commands in code tasks": in the task's sandbox (default) or on this computer. On this computer, or where no sandbox can run (macOS, Windows, Linux without bubblewrap), behaviour stays as #166 left it: a card every time that says it runs outside the sandbox, no "Always allow" on it, never unattended.
- A code task always has its sandboxed `run`, whether the Shell is on or off, wherever a sandbox can run. The Shell switch in Ligações now means "commands on this computer", which a code task's sandboxed commands are not. A task's command allowed only because the Shell is off runs in the sandbox or not at all.
- "Always allow" on a sandboxed background command keeps a grant in that task's chat, like every other grant; the card of a command that asks every time offers no "Always allow".
- Settings → Privacy shows grants by plain names in five languages ("Commands in the code task", "Run commands", "Start background commands"…).
- The step badge reads "Failed", translated.

## Capabilities

### Modified Capabilities

- `permissions/session-scope`: a code task's background command runs in its sandbox; a code task has its sandboxed `run` whatever the Shell switch; grants keep what the card says.

## Impact

- Rust: `cortex-tools` (`Connector::on_in`, the registry offers and runs a connector that is on in a scope), `tools/connectors/bash/background.rs` (new: the background command under bubblewrap), `tools/connectors/bash.rs` (`on_in`), `chat/toolkit/terminal.rs` (start a prepared process), `chat/turn/engine/runner/background.rs` (new: the start gate, moved out of `runner.rs`), `chat/turn/tools.rs` and `tools/task_commands.rs` (sandbox only with the Shell off), `chat/base/approval.rs` (`Why::once_only`), `chat/toolkit/code/task_runs.rs` (the setting), `settings/schema.rs`.
- Window: `chat/approvals.ts` (no "Always allow" where it cannot apply), `chat/tool-labels.ts` (`grantLabel`), `settings/activity-log.ts`, `settings/permissions.ts` (the setting), `chat/transcript.ts` (badge); translations in pt, es, fr, de, ar.
- No new dependency, command, network destination or process-wide static. No data migration.

## Out of scope

- A port from the sandbox to this computer for a dev server. Bubblewrap's sandbox has no network, so a server started there answers only inside it; `pasta` could forward one loopback port without opening the internet, but it is not in the toolbox or on macOS/Windows. For now, a person who wants to open the server in the browser picks "on this computer" (advanced) and approves each start. Recorded as a follow-up in the plan.
- Background commands in a Podman container: the container outlives a killed `podman run` client and needs its own clean-up on stop and on quit. Where only Podman runs (no bubblewrap), a task's background command asks as today.
- Background commands in Code chats that are not tasks: unchanged (on this computer, behind the mode's gate).
