# Design: worktree-environment

## Context

On `master` at `5332185` (R3.1, R3.2 and R3.7 merged):

- `toolkit/code/tasks.rs → create_task(config, worktrees, code_folders, repo_id, title)` makes the branch, the worktree under `<app local data>/worktrees/<repo>-<id8>/<slug>`, the conversation and the task, and rolls back on failure. `archive_task` removes the worktree (R3.1's safe removal), `restore_task` brings it back. `Repo` and `CodeTask` are stored in `chat/repos.json` and `chat/repos/<repo>/tasks/<task>.json`.
- `toolkit/terminal.rs → Terminals::start(conversation, dir, command)` runs a background command through `sh -c` (`cmd /C` on Windows) in its own process group; the user starts them from the Terminal panel (`chat_terminal_start`), the model with `terminal_start` (`turn/engine/runner.rs`, which asks for approval as for any command).
- `turn/scope.rs → scope_for` gives a task's chat its worktree (read, write, shell; `RootOrigin::Worktree`). `tools/connectors/filesystem.rs` resolves every path canonical against the scope's roots and refuses the app's own folders (`app_directories`), except the worktrees folder (`Protected.open`).
- `turn/tools.rs → execute`: a call that names the app's data folder (`names_protected`) always asks, and is refused in unattended runs.

## Goals / Non-Goals

**Goals:** a validated repository configuration; ignored files copied into a task's worktree where the processes see them and the model does not; setup run only after the user approved the exact commands; ports per task that never collide, with the environment variables; ▶ Executar and Testes in the task's header.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. `cortex.json` (`toolkit/code/environment.rs`, layer 1)

```json
{
  "setup": ["npm ci", "npm run db:migrate"],
  "run": "npm run dev -- --port $PORT",
  "test": "npm test",
  "ports": ["web", "api"],
  "env": [".env", "api/.env.local"]
}
```

```rust
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RepoConfig {
    pub setup: Vec<String>,   // default []
    pub run: Option<String>,
    pub test: Option<String>,
    pub ports: Vec<String>,   // default []
    pub env: Vec<String>,     // default []
}
```

Read from the **main checkout's** root (the repository record's path) when a task's worktree is made or restored, never from the worktree, which the model edits. Refused, with a message the header shows ("cortex.json was not used: …"), when: the file is over 64 KiB or not UTF-8; it is not a JSON object of this shape (unknown key, wrong type); a command is empty, over 2 000 characters or holds a control character (a line break included: what the dialog shows is what runs); more than 20 setup commands; more than 10 ports, or a port name that is not `[A-Za-z][A-Za-z0-9_]{0,31}`, or two names equal ignoring case; more than 50 env files, or an env path that is empty, absolute, has a drive or a backslash, a `.` or `..` part, a `.git` part, a glob character, or over 255 characters. A refused file leaves the task without configuration (it is still created, with one port). A missing file is no configuration and no message.

The configuration's **hash** is the SHA-256 of its normalised JSON (re-serialised after parsing), so a change in whitespace does not ask again but any change to a command, port or file does.

### D2. `.worktreeinclude`

Read from the main checkout's root, up to 64 KiB. Lines in gitignore style: blank lines and `#` comments skipped; `!` negates; a trailing `/` matches a directory (and so everything under it); a leading `/` or a `/` inside anchors the pattern at the root; otherwise the pattern matches a name at any depth. `*`, `?`, `[…]` and `**` as in gitignore (`glob::Pattern` with `require_literal_separator`). The last pattern that matches a path decides.

Candidates are what git ignores in the main checkout: `git ls-files -z --others --ignored --exclude-standard --directory`. A file entry is copied when the patterns include it. A directory entry (git lists an ignored folder once, so `node_modules/` is never walked by default) is walked only when the patterns include the directory itself or an anchored pattern starts inside it; its files are then matched one by one. Like Claude Code and Codex, only ignored files are copied: a tracked file is already in the worktree.

`env` entries in `cortex.json` are explicit paths: copied when the file exists and git does not track it.

Limits for both: regular files only (a symbolic link is skipped, and a directory walk does not follow links), whose canonical path is inside the repository; at most 2 000 files, 20 MiB each, 200 MiB in all; what is skipped is logged, not fatal.

### D3. Where copied files live

The copy goes to `<app local data>/task-files/<task id>/<path>` (the folder made `0700`, files `0600` on Unix), and the worktree gets a **symbolic link** at `<path>` pointing to it. The task's processes (a dev server's dotenv, a test runner) follow the link and read the file. The file tools resolve every path canonical, so the link resolves into the app's local data folder, which they refuse (`app_directories`; `task-files` is not under the open `worktrees` folder). That protection holds for every chat, including one whose folders open to every chat (Settings → Permissions) happen to contain the worktrees folder.

Git ignores the link as it ignored the file. On archive the worktree goes with its links and `task-files/<task id>` is deleted; restore copies again from the main checkout.

Windows: a file symbolic link needs Developer Mode or the right to make links. When making the link fails, the file is copied into the worktree itself and is protected by the deny list only (D4), which covers the task's own chats but not a chat that reaches the worktrees folder through the folders open to every chat. Linux and macOS always link.

### D4. The deny list

`cortex-tools`: `SessionScope` gains `hidden: Vec<PathBuf>`: files this session's tools may not read, write, edit or list, though they are inside its roots. `turn/scope.rs → scope_for` fills it, for a chat of an active task, with `<worktree>/<path>` for each copied file (`CodeTask.environment.hidden`). Every other session's list is empty and nothing changes for it.

`tools/connectors/filesystem.rs`:

- `fs_read`, `fs_write`, `fs_edit` (and `fs_search` with a `root`): after the existing checks (`..` refused by `sanitize_user_path`, canonical path, roots, protected folders), a path is refused when it is a hidden file by any of: its path as given (joined to the first root), its canonical path, the hidden file's canonical path (the copy in `task-files`, or itself on Windows), or, on Unix, the same device and inode as the hidden file's target (a hard link). The refusal says the file exists and is kept from tools; it never shows the content. So `.env`, `./.env`, `sub/../.env` (refused already as `..`), a link `x -> .env` the model made, and a hard link to the copy are all refused.
- `fs_search`: the walk skips hidden files by the same test, by name and by content, so they are not listed.
- The `fs_read` and `fs_search` descriptions name the hidden files ("kept from you: .env; they exist for the task's commands"), so the model knows they exist and does not keep trying.

The R1.4 roots and the canonical checks are unchanged; the deny list only takes away.

**Shell commands.** `bash` and `terminal_start` run in the worktree and could `cat .env`; until the container of R6.9 there is no file-level sandbox for them. A shell (or any non read-only) call whose text names a hidden file (its path or its file name, the same substring test as `names_protected`) is guarded: it asks the user in every mode, with the reason "it names a file with this task's local settings, such as keys", and is refused in an unattended or autonomous run. `turn/tools.rs → execute` and the `terminal_start` path in `runner.rs` apply it.

### D5. Setup approval

`Repo` gains `approved_config: Option<String>`: the hash (D1) of the configuration the user last approved. A task's configuration is approved when its hash equals it. Approval is per repository: once approved, the next tasks of the same configuration set up without asking; a changed `cortex.json` has a new hash and asks again, for the next task and for an older task whose hash no longer matches.

`chat_task_approve(task_id, config_hash)`: the page passes the hash of the configuration it showed; the backend approves only when that equals the task's, so the user approves exactly the text in the dialog. The dialog lists every command that will run (`setup`, `run`, `test`), monospaced, as stored with the task; the model has no tool that approves.

Approval is needed for **every** command from `cortex.json`: setup, ▶ Executar and Testes, since they all come from the repository. Setup starts by itself only when the task is created and its configuration is already approved; otherwise the header shows "Preparar" and the first click opens the dialog.

### D6. Ports per task

`CodeTask.environment.ports: Vec<PortLease { name, port }>`: one per name in `ports`, or a single unnamed one. Range **24000–24999**: below the ephemeral ranges (Linux 32768–60999, Windows and macOS 49152–65535) and clear of the usual dev ports (3000, 5173, 8000, 8080). Reserving (`environment::reserve`) holds a lock on `chat/repos/ports.lock` from choosing until the task is saved, skips every port held by another active task and every port a bind to `127.0.0.1` refuses (something else listens), and takes the lowest free ones. None left: task creation (or restore) fails and rolls back with "No free ports are left for a new task; archive a task first."

Archive clears the leases (released); restore reserves again. A chat that joins an existing worktree (R3.2 `join_task`) gets a lease too.

Environment for the task's processes: `PORT` and `CORTEX_PORT` = the first port; `CORTEX_PORT_<NAME>` (upper case) for each named one. `Terminals::start` gains an `env` argument; `chat_terminal_start`, `terminal_start` (the model's), setup, ▶ Executar and Testes all pass the task's environment. The `bash` tool is not given them (short commands; a server belongs in the terminal).

### D7. Commands

In `commands/code_commands.rs`, thin, `pub(crate)`:

- `chat_task_environment(conversation_id) -> Option<TaskEnvironmentView>`: for a chat of an active task, its configuration (or the problem), hash, whether approved, ports and their variables, hidden file names, setup state. `None` for other chats.
- `chat_task_approve(task_id, config_hash)`.
- `chat_task_command(conversation_id, command: TaskCommand)`, `TaskCommand = Setup | Run | Test`: refuses when unapproved or not configured; starts the command in the conversation's terminal in the worktree with the task's environment; returns the terminal id. Setup joins its commands with `&&` and marks the task's setup as started.
- `chat_task_create` additionally starts the setup when the configuration is already approved (still one call for the page).

`TaskEnvironment` is stored in the task (`#[serde(default)]`): `config`, `config_hash`, `problem`, `ports`, `hidden` (relative paths), `setup: SetupState { None, Waiting, Started }`.

### D8. The interface

`chat/task-environment.ts` (new): loads `chat_task_environment` for a task's chat and builds the header items: "Preparar" while setup waits (accent), "▶ Executar" and "Testes" when configured (titles show the command). A click without approval opens the approval dialog: the repository's commands in a monospaced list, the ports, the hidden files, "Aprovar e executar" / "Cancelar". After a start the Terminal panel opens. `chat/terminal.ts` shows the task's ports (`PORT=24000 · CORTEX_PORT_API=24001`) under its title. `chat-view.ts` adds the items in the `code` header group. A refused `cortex.json` shows its message in the header item's tooltip and in the dialog. CSS on tokens only. All strings in the catalogue and in pt ("tu"), es, fr, de, ar.

### Platforms

Linux and macOS: symbolic links (D3), inode test for hard links (D4). Windows: link or copy (D3), no inode test (the standard library has no stable file id there), `cmd /C` for commands. The port probe and the range work on all three.

## Security note (T4)

| Threat | How it is handled |
|---|---|
| The model reads a copied `.env` with the file tools and sends it to the provider | The real file is in the app's local data, which the file tools refuse for every chat (D3); the task's chats also carry a deny list checked on the path as given, canonical, the target and the inode (D4). Refusals name the file, never its content. |
| The model lists or searches for secrets (`fs_search` by name or content) | Search skips hidden files by the same test (D4); content search already skips symbolic links. |
| A symbolic link, hard link or `..` path to the secret | `..` is refused before the OS sees the path; links resolve canonical into the protected folder or match the deny list by target and inode (D4). Tests cover each. |
| The model reads the file with a shell command | No file sandbox for the shell before R6.9. A command naming a hidden file always asks the user, in every mode, with the reason shown; unattended runs refuse it (D4). Documented as a residual risk. |
| A repository (or a pull request branch) ships a hostile `cortex.json` that runs code on setup | Nothing from `cortex.json` runs before the user approves the exact command text, per repository; any change to it asks again (D5). |
| The model edits `cortex.json` in its worktree so the next ▶ Executar runs its command | Commands come from the main checkout's file, stored with the task when the worktree was made and approved by hash; the worktree's copy is never read (D1, D5). A change in the main checkout changes the hash and asks again. |
| A hostile `.worktreeinclude` or `env` entry copies files from outside the repository (`../../.ssh/id_rsa`, an absolute path, a link to `~/.aws`) | Paths with `..`, absolute paths and drives are refused; only regular files whose canonical path is inside the repository and that git lists as ignored (or, for `env`, untracked) are copied; links are not followed (D1, D2). Size and count limits stop a copy from filling the disk. |
| Two tasks' servers collide, so the user tests the wrong code | Ports are unique across active tasks under a lock, probed on the computer, persisted, released on archive (D6). |
| Secrets end up in prompts, logs or traces | The copy is done by the backend without reading the content into any message; only names are logged and shown. Terminal output that a process prints is out of scope (proposal). |
| Copied secrets outlive the task | `task-files/<task id>` is deleted on archive; copies are `0600` in a `0700` folder on Unix. |
| A network call the user did not set up | None: git, file copies and a local port probe only. |

T4 checklist: actions go through the one approval gate (D5 dialog for commands, the tool gate for the shell); permissions are per session (`SessionScope.hidden`, never the global settings); `cortex.json` and `.worktreeinclude` are untrusted input; secrets stay out of prompts and logs; no network call; `/security-review` is run on the branch before the PR.

## Risks / Trade-offs

- **The shell can still read secrets after approval** (D4); the container of R6.9 closes this.
- **Windows without link rights** protects copies only in the task's own chats (D3).
- **`.worktreeinclude` does not look inside an ignored folder** unless a pattern points into it; `node_modules/**/.env` would not be found. Deliberate: walking every ignored folder is slow.
- **The substring guard for shell commands over-asks** (a command mentioning `process.env` names `.env`). Asking more is the safe side.
- **Ports probed at reservation** can be taken later by another program; the dev server then reports the port in use, as without Cortex.
