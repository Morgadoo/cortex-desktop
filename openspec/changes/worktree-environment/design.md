# Design: worktree-environment

## Context

On `master` at `5332185` (R3.1, R3.2 and R3.7 merged):

- `toolkit/code/tasks.rs → create_task(config, worktrees, code_folders, repo_id, title)` makes the branch, the worktree under `<app local data>/worktrees/<repo>-<id8>/<slug>`, the conversation and the task, and rolls back on failure. `archive_task` removes the worktree (R3.1's safe removal), `restore_task` brings it back. `Repo` and `CodeTask` are stored in `chat/repos.json` and `chat/repos/<repo>/tasks/<task>.json`.
- `toolkit/terminal.rs → Terminals::start(conversation, dir, command)` runs a background command through `sh -c` (`cmd /C` on Windows) in its own process group; the user starts them from the Terminal panel (`chat_terminal_start`), the model with `terminal_start` (`turn/engine/runner.rs`, which asks for approval as for any command).
- `turn/scope.rs → scope_for` gives a task's chat its worktree (read, write, shell; `RootOrigin::Worktree`). `tools/connectors/filesystem.rs` resolves every path canonical against the scope's roots and refuses the app's own folders (`app_directories`), except the worktrees folder (`Protected.open`).
- `turn/tools.rs → execute`: a call that names the app's data folder (`names_protected`) always asks, and is refused in unattended runs.
- `toolkit/code.rs → prompt(dir)` puts the first of `AGENTS.md`, `CLAUDE.md`, `.github/copilot-instructions.md`, `VIBE.md` it can read in the system prompt, with a plain read that follows links.
- The `bash` connector and the external agent CLIs (`models/acp.rs`, `models/agent_cli.rs`) run on the computer in the chat's folder, with no file sandbox until R6.9.

## Goals / Non-Goals

**Goals:** a validated repository configuration; ignored files copied for a task where the processes the user starts get them and the model does not; setup run only after the user approved the exact commands; ports per task that never collide, with the environment variables; ▶ Executar and Testes in the task's header.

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

Read from the **main checkout's** root (the repository record's path) when a task's worktree is made or restored, never from the worktree, which the model edits. Refused, with a message the header shows ("cortex.json was not used: …"), when: the file is over 64 KiB or not UTF-8; it is not a JSON object of this shape (unknown key, wrong type); a command is empty, over 2 000 characters, or holds a character that could make it read differently from what runs: a control character (a line break included), a line or paragraph separator, any space but U+0020, a format character (Unicode Cf: the bidirectional overrides and isolates U+202A–202E and U+2066–2069, zero-width spaces and joiners U+200B–200F, U+2060–206F, the BOM, tag characters) or an invisible filler (Hangul fillers, variation selectors); more than 20 setup commands; more than 10 ports, or a port name that is not `[A-Za-z][A-Za-z0-9_]{0,31}`, or two names equal ignoring case; more than 50 env files, or an env path that is empty, absolute, has a drive or a backslash, a `.` or `..` part, a `.git` part, a glob character, or over 255 characters. A refused file leaves the task without configuration (it is still created, with one port). A missing file is no configuration and no message.

The configuration's **hash** is the SHA-256 of its normalised JSON (re-serialised after parsing), so a change in whitespace does not ask again but any change to a command, port or file does.

### D2. `.worktreeinclude`

Read from the main checkout's root, up to 64 KiB. Lines in gitignore style: blank lines and `#` comments skipped; `!` negates; a trailing `/` matches a directory (and so everything under it); a leading `/` or a `/` inside anchors the pattern at the root; otherwise the pattern matches a name at any depth. `*`, `?`, `[…]` and `**` as in gitignore (`glob::Pattern` with `require_literal_separator`). The last pattern that matches a path decides.

Candidates are what git ignores in the main checkout: `git ls-files -z --others --ignored --exclude-standard --directory`. A file entry is copied when the patterns include it. A directory entry (git lists an ignored folder once, so `node_modules/` is never walked by default) is walked only when the patterns include the directory itself or an anchored pattern starts inside it; its files are then matched one by one. Like Claude Code and Codex, only ignored files are copied: a tracked file is already in the worktree.

`env` entries in `cortex.json` are explicit paths: copied when the file exists and git does not track it.

Limits for both: regular files only (a symbolic link is skipped, and a directory walk does not follow links), whose canonical path is inside the repository; at most 2 000 files, 20 MiB each, 200 MiB in all; what is skipped is logged, not fatal.

### D3. Where copied files live, and who gets them

The copy goes to `<app local data>/task-files/<task id>/<path>` (the folder made `0700`, files `0600` on Unix) and **only there**: nothing is put in the worktree, neither the file nor a link, on any system. The worktree is where the model reads, writes and runs shell commands with no file sandbox (until R6.9), so nothing secret may be in it.

The copies reach the processes **the user starts** (setup / Preparar, ▶ Executar, Testes, and a command the user types in the Terminal panel) through their environment, built by `environment::user_env` when the process starts:

- the variables of each copied env file, read as dotenv (`environment/dotenv.rs`): the files `cortex.json`'s `env` names and every copied file named `.env` or `.env.<something>`, in order, a later file winning. `KEY=VALUE` lines; blank lines and `#` comments skipped; an optional `export `; `'single'` quotes taken as written, `"double"` quotes with `\n`, `\t`, `\"`, `\\` and continuing over lines; unquoted values cut at ` #` and trimmed; no `${VAR}` expansion; names `[A-Za-z_][A-Za-z0-9_]*`; values with a NUL skipped; 1 000 variables a file at most. Names that change what a shell, a loader or an interpreter runs, or where it looks, are dropped and logged by name, never by value: `PATH`, `HOME`, `SHELL`, `IFS`, `ENV`, `BASH_ENV`, `SHELLOPTS`, `BASHOPTS`, `PS4`, `PROMPT_COMMAND`, `ZDOTDIR`, `NODE_OPTIONS`, `NODE_PATH`, `PYTHONSTARTUP`, `PYTHONPATH`, `PYTHONHOME`, `PERL5OPT`, `PERL5LIB`, `RUBYOPT`, `RUBYLIB`, `JAVA_TOOL_OPTIONS`, `_JAVA_OPTIONS`, `COMSPEC`, `PATHEXT`, and every `LD_*`, `DYLD_*`, `GIT_*`, `BASH_FUNC_*` and `CORTEX_*` (compared ignoring case);
- `CORTEX_ENV_DIR`: the task's folder of copies, for a project that needs a file rather than variables (a key file, a local JSON);
- the ports (D6), which win over a file's `PORT`.

A dotenv library in the project (`dotenv`, `python-dotenv`, Vite) does not override variables already set, so a server that expected `./.env` gets the same values.

Those processes are **private** (`CommandView.private`): the user sees their output in the Terminal panel, but the model's `terminal_read` and `terminal_stop` refuse them ("the user started that command with this task's local settings…; ask the user for what you need from it"), through `Terminals::for_model`. A test the model changed to `printenv` thus prints the keys only to the user. A command the user types in a task chat's Terminal panel is private too; in any other chat it stays readable, as before. Sending such output to the model is left to the user (copying it into a message); no button does it yet.

The processes **the model starts** get none of this: `terminal_start` gets the ports only (`environment::process_env`), `bash` gets nothing of the task, and neither gets `CORTEX_ENV_DIR`. The model's tools are told the files exist by name ("not in its folder; ask the user for any value you need"), never their folder or content.

The file tools resolve every path canonical; `task-files` is in the app's local data, which they refuse for every chat (`app_directories`; `task-files` is not under the open `worktrees` folder). On archive `task-files/<task id>` is deleted; restore copies again from the main checkout.

### D4. The deny list

`cortex-tools`: `SessionScope` gains `hidden: Vec<PathBuf>`: files this session's tools may not read, write, edit or list. `turn/scope.rs → scope_for` fills it, for a chat of an active task and for its sub-agent workers (which carry the chat's `code_task_id`), with the copies in `task-files/<task id>` (`CodeTask.environment.hidden`). Every other session's list is empty and nothing changes for it. It is defence in depth behind D3: the copies are already outside every root and inside the protected app data.

`tools/connectors/filesystem.rs`:

- `fs_read`, `fs_write`, `fs_edit` (and `fs_search` with a `root`): before the root checks, a path is refused when it is a hidden file by any of: its path as given (joined to the first root), its canonical path, the hidden file's canonical path, or, on Unix, the same device and inode as the hidden file (a hard link). So a link to a copy, or a hard link to it, made in the worktree by a shell command, is refused too. The refusal names the file and never shows the content.
- `fs_search`: the walk skips hidden files by the same test, by name and by content.
- The `fs_read` and `fs_search` descriptions name the hidden files (file names only, not their folder), so the model knows they exist and does not keep trying.

The R1.4 roots and the canonical checks are unchanged; the deny list only takes away.

**Shell commands.** There is no shell guard for these files: a test on the command's text (the name `.env`) is easy to get past (`cat .e''nv`, `cat .en?`, `tar c . | base64`), so it would promise what it cannot keep. What protects the copies from the shell is D3: they are not in the worktree and the model's commands get neither their values nor their folder. The shell runs on the computer without a sandbox until R6.9, so a command can still read any file the user can, `task-files` included, if it finds the path; this is the residual risk below.

**External agent CLIs** (`acp.rs`, `agent_cli.rs`) run in the worktree with their own file tools, outside the deny list. With nothing secret in the worktree and no task variables in their environment, they are in the same place as the shell.

### D4b. Project instruction files

`toolkit/code.rs → prompt(dir)` reads an instruction file only when it is a regular file of the chat's folder itself: its folder's canonical path must be the folder's own (so no linked folder on the way, such as `.github -> /etc`); on Unix the file is then opened once with `O_NOFOLLOW | O_NONBLOCK` and the open handle is checked and read: a regular file (not a FIFO), with one link only (a hard link to a secret, such as a task's copy, has two), at most 1 MiB. No gap is left between the check and the read. On Windows the path is checked (not a link, canonical path unchanged) and then read. Otherwise it is skipped and the next one in the list is tried. This applies to every Code chat's folder, not only to task worktrees: before, a repository that tracked `AGENTS.md -> ~/.ssh/id_ed25519` put the key in the system prompt.

### D5. Setup approval

`Repo` gains `approved_config: Option<String>`: the hash (D1) of the configuration the user last approved. A task's configuration is approved when its hash equals it. Approval is per repository: once approved, the next tasks of the same configuration set up without asking; a changed `cortex.json` has a new hash and asks again, for the next task and for an older task whose hash no longer matches.

`chat_task_approve(task_id, config_hash)`: the page passes the hash of the configuration it showed; the backend approves only when that equals the hash it computes again from the task's stored configuration, so the user approves exactly the text in the dialog. Whether a task is approved, and so whether `chat_task_command` starts anything, is also decided on the hash computed again from the commands that would run, never on the hash stored beside them.

The approval covers the command text, not the code it runs: the model can change `package.json`, a `Makefile` or a test before the user presses ▶ Executar or Testes. The dialog says so. The dialog lists every command that will run (`setup`, `run`, `test`), monospaced, as stored with the task; the model has no tool that approves.

Approval is needed for **every** command from `cortex.json`: setup, ▶ Executar and Testes, since they all come from the repository. Setup starts by itself only when the task is created and its configuration is already approved; otherwise the header shows "Preparar" and the first click opens the dialog.

### D6. Ports per task

`CodeTask.environment.ports: Vec<PortLease { name, port }>`: one per name in `ports`, or a single unnamed one. Range **24000–24999**: below the ephemeral ranges (Linux 32768–60999, Windows and macOS 49152–65535) and clear of the usual dev ports (3000, 5173, 8000, 8080). Reserving (`environment::reserve`) holds a lock on `chat/repos/ports.lock` from choosing until the task is saved, skips every port held by another active task and every port a bind to `127.0.0.1` refuses (something else listens), and takes the lowest free ones. None left: task creation (or restore) fails and rolls back with "No free ports are left for a new task; archive a task first."

Archive clears the leases (released); restore reserves again. A chat that joins an existing worktree (R3.2 `join_task`) gets a lease too.

Port variables: `PORT` and `CORTEX_PORT` = the first port; `CORTEX_PORT_<NAME>` (upper case) for each named one. `Terminals::start` gains an `env` argument. The processes the user starts get them with the env files' variables (D3); the model's `terminal_start` gets the port variables only, so its servers do not collide either. The `bash` tool is not given them (short commands; a server belongs in the terminal).

### D7. Commands

In `commands/code_commands.rs`, thin, `pub(crate)`:

- `chat_task_environment(conversation_id) -> Option<TaskEnvironmentView>`: for a chat of an active task, its configuration (or the problem), hash, whether approved, ports and their variables, hidden file names, setup state. `None` for other chats.
- `chat_task_approve(task_id, config_hash)`.
- `chat_task_command(conversation_id, command: TaskCommand)`, `TaskCommand = Setup | Run | Test`: refuses when unapproved or not configured; starts the command in the conversation's terminal in the worktree with the environment of a process the user starts (D3); returns the terminal id. Setup joins its commands with `&&` and marks the task's setup as started.
- `chat_task_create` additionally starts the setup when the configuration is already approved (still one call for the page).

`TaskEnvironment` is stored in the task (`#[serde(default)]`): `config`, `config_hash`, `problem`, `ports`, `hidden` (relative paths of the copies), `files` (the folder of copies), `setup: SetupState { None, Waiting, Started }`.

### D8. The interface

`chat/task-environment.ts` (new): loads `chat_task_environment` for a task's chat and builds the entries of the run group R3.4 reserved in the Code header's ⋯ menu (`this.runItems` in `renderCodeHeader`): "Preparar" while setup waits, "Executar" and "Testes" when configured (tooltips show the command). A click without approval opens the approval dialog: the repository's commands in a monospaced list, the ports, the copied files (given to these commands as variables, kept outside the task's folder and away from the assistant), the note that approval covers the commands and not the code they run, "Aprovar e executar" / "Cancelar". After a start the Terminal panel opens. `chat/terminal.ts` shows the task's ports (`PORT=24000 · CORTEX_PORT_API=24001`) under its title. `chat-view.ts` fills `runItems` with them. A refused `cortex.json` gets a "cortex.json" entry whose tooltip and toast give the message. CSS on tokens only. All strings in the catalogue and in pt ("tu"), es, fr, de, ar.

### Platforms

The same on all three: copies only in the app's data (D3), variables in the processes' environment. Linux and macOS: inode test for hard links (D4). Windows: no inode test (the standard library has no stable file id there), `cmd /C` for commands. The port probe and the range work on all three.

## Security note (T4)

| Threat | How it is handled |
|---|---|
| The model reads a copied `.env` with the file tools and sends it to the provider | The copy is never in the worktree; it is in the app's local data, which the file tools refuse for every chat (D3). The task's chats and their workers also carry a deny list checked on the path as given, canonical, the target and the inode (D4). Refusals name the file, never its content. |
| The model lists or searches for secrets (`fs_search` by name or content) | Nothing secret is under the roots; search also skips hidden files by the same test (D4). |
| A symbolic link, hard link or `..` path to the secret | `..` is refused before the OS sees the path; links resolve canonical into the protected folder or match the deny list by target and inode (D4). Tests cover each. |
| The model reads the file, or its values, with a shell command or `terminal_start` | The file is not in the worktree, and the model's commands get neither the variables nor `CORTEX_ENV_DIR` (D3). There is no text guard on commands: one is easy to get past and would claim more than it does (D4). **Residual:** the shell runs on the computer without a sandbox until R6.9, so a command can read any file the user can, `task-files` included, if it finds the path. |
| The model edits the code a user-started process runs (`"test": "printenv"`) and reads its output | Those processes are private: `terminal_read` and `terminal_stop` refuse them for the model (D3). **Residual:** the edited code still runs with the keys, and could send them over the network or write them where the model reads; the dialog says the approval covers the commands, not the code (D5). R6.9 adds the sandbox. |
| An env file sets `PATH`, `LD_PRELOAD`, `NODE_OPTIONS` or the like, to change what the approved commands run | Such names are dropped and logged by name (D3). |
| An external agent CLI reads the secret with its own tools | It runs in the worktree, where there is nothing secret, with no task variables (D4). Same residual as the shell. |
| A repository's `AGENTS.md` (or another instruction file) is a link, or a hard link, to a secret, put in the system prompt on every turn | Instruction files are read only when they are regular files of the folder itself with one link, opened once without following links and checked on the open file, for every Code chat (D4b). |
| A repository (or a pull request branch) ships a hostile `cortex.json` that runs code on setup | Nothing from `cortex.json` runs before the user approves the exact command text, per repository; any change to it asks again (D5). |
| The dialog shows a command that is not what runs (a bidirectional override, a zero-width or other invisible character) | Such characters make `cortex.json` refused (D1). |
| The stored approval is reused for different commands | Approval is checked on the hash computed again from the commands that would run (D5). |
| The model edits `cortex.json` in its worktree so the next ▶ Executar runs its command | Commands come from the main checkout's file, stored with the task when the worktree was made and approved by hash; the worktree's copy is never read (D1, D5). A change in the main checkout changes the hash and asks again. |
| A hostile `.worktreeinclude` or `env` entry copies files from outside the repository (`../../.ssh/id_rsa`, an absolute path, a link to `~/.aws`) | Paths with `..`, absolute paths and drives are refused; only regular files whose canonical path is inside the repository and that git lists as ignored (or, for `env`, untracked) are copied; links are not followed (D1, D2). Size and count limits stop a copy from filling the disk. |
| Two tasks' servers collide, so the user tests the wrong code | Ports are unique across active tasks under a lock, probed on the computer, persisted, released on archive (D6). |
| Secrets end up in prompts, logs or traces | The copy is done by the backend; variables are read only when a user's process starts and are passed only to it; only names are logged and shown. |
| Copied secrets outlive the task | `task-files/<task id>` is deleted on archive; copies are `0600` in a `0700` folder on Unix. |
| A network call the user did not set up | None: git, file copies and a local port probe only. |

T4 checklist: actions go through the one approval gate (D5 dialog for commands, the tool gate for the shell); permissions are per session (`SessionScope.hidden`, never the global settings); `cortex.json`, `.worktreeinclude` and instruction files are untrusted input; secrets stay out of the worktree, prompts and logs; no network call; `/security-review` is run on the branch before the PR.

## Risks / Trade-offs

- **The shell and external agent CLIs run without a sandbox** (D4): they can read any file the user can, the app's `task-files` included, if they find the path. The model is not given the path. The container of R6.9 closes this.
- **A process the user starts holds the secrets** and runs code the model may have changed (D3, D5); its output is kept from the model, but what the code does is not. The dialog says so; R6.9 adds the sandbox.
- **The model cannot read the output of Run or Tests** in a task chat, so it cannot fix a failing test from it by itself; the user copies what it needs.
- **A project that reads `./.env` itself, not the environment,** does not find it in the worktree; it gets the same values as variables, or the file under `CORTEX_ENV_DIR`.
- **`.worktreeinclude` does not look inside an ignored folder** unless a pattern points into it; `node_modules/**/.env` would not be found. Deliberate: walking every ignored folder is slow.
- **Ports probed at reservation** can be taken later by another program; the dev server then reports the port in use, as without Cortex.
