# Tasks: worktree-environment

## 1. Configuration and copies (`toolkit/code/environment.rs`)

- [x] 1.1 `RepoConfig`, `read_config` with validation and the hash; `TaskEnvironment`, `PortLease`, `SetupState`, `TaskCommand` (ts-rs) (design D1, D7)
- [x] 1.2 `.worktreeinclude` patterns and the candidates from git; `env` entries; copy into `task-files/<task>` only, nothing in the worktree (design D2, D3)
- [x] 1.3 Port reservation under a lock, with the probe and the range; the process environment (design D6)
- [x] 1.4 `tasks.rs`: prepare on create, restore and join; release and delete the copies on archive; `Repo.approved_config`, `approve`, `is_approved` (design D5, D6)

## 2. The deny list (design D4)

- [x] 2.1 `SessionScope.hidden`; `scope_for` fills it for a task's chat
- [x] 2.2 File connector: refuse hidden files (as given, canonical, target, inode) in read, write, edit and search roots; skip them in search; name them in the descriptions
- [x] 2.3 No text guard on shell commands (design D4); the copies are outside the worktree and the model's commands get neither their values nor their folder
- [x] 2.4 Sub-agent workers carry their chat's `code_task_id`, so they get the same deny list
- [x] 2.5 Instruction files in the prompt: only a regular file of the folder, no link on the way (design D4b)

## 3. Terminal and commands (design D6, D7)

- [x] 3.1 `Terminals::start` takes the environment; the processes the user starts get the env files' variables (dotenv), `CORTEX_ENV_DIR` and the ports; the model's `terminal_start` gets the ports only
- [x] 3.2 Commands `chat_task_environment`, `chat_task_approve`, `chat_task_command`; `chat_task_create` starts an approved setup; regenerate commands and types

## 4. Tests

- [x] 4.1 `cortex.json`: a valid file parses; unknown keys, wrong types, bad commands, bad port names, bad env paths and oversized files are refused; the hash ignores whitespace and changes with a command
- [x] 4.2 `.worktreeinclude`: negation, anchoring, directory patterns, `**`; only ignored files copied; a link out of the repository is not copied
- [x] 4.3 Ports: unique across tasks, persisted in the task file, released on archive, reserved again on restore, exhaustion fails and leaves nothing behind
- [x] 4.4 Deny list: `fs_read`, `fs_write`, `fs_edit` and `fs_search` (name and content) cannot reach a copied `.env`, through `./`, `..`, a symbolic link or a hard link; other files still work
- [x] 4.5 Setup approval: required, approved by hash, asked again after `cortex.json` changes; a wrong hash does not approve
- [x] 4.6 Two tasks' terminal processes get different `PORT` values; Run and the user's terminal see the `.env` values, the model's command sees neither them, `CORTEX_ENV_DIR` nor a `.env` file
- [x] 4.7 Dotenv parsing: comments, `export`, quotes, escapes, multi-line values, bad names; a file's `PORT` does not win over the task's
- [x] 4.8 Commands with bidirectional, zero-width or other invisible characters are refused; approval follows the hash computed again from the stored commands
- [x] 4.9 An instruction file that is a link (to a file outside the folder, to `.env`) or behind a linked folder, a hard link or a FIFO is not put in the prompt; it is opened once with `O_NOFOLLOW` and checked on the open file
- [x] 4.10 The model's `terminal_read` and `terminal_stop` refuse the user's Run, Tests and typed commands of a task chat; the user's panel shows them
- [x] 4.11 Env files cannot set `PATH`, `LD_*`, `NODE_OPTIONS` and the other blocked names

## 5. The interface (design D8)

- [x] 5.1 New `chat/task-environment.ts`: the entries of the header's ⋯ menu run group (R3.4's `runItems`), approval dialog (with the note that approval covers the commands, not the code they run); `chat-view.ts` wiring; `terminal.ts` shows the ports; CSS on tokens
- [x] 5.2 Run `node scripts/ui-strings.mjs`; translate into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository with `cortex.json` and a small server on `$PORT`: approve, create two tasks, run both, see different ports; ask the model to read `.env` and see it refused; screenshots (done on Linux in Portuguese with claude-haiku-5-5: the approval dialog listed setup, run, test, the ports and `.env`; setup printed in the terminal; the two tasks' `python3 -m http.server $PORT` listened on 24000 and 24001, both answering; Testes printed "tests ok on port 24001"; `fs_read .env` was refused with the "exists … kept from tools" message and the model said it could not read it. Two fixes came from it: `chat_task_command` is async, since spawning a process needs the runtime (the sync command crashed the app), and the header's crumbs clip instead of overlapping the new buttons. After the security review, repeated with a fresh HOME and a repository whose tracked `AGENTS.md` links to its `.env`: the worktrees held no `.env` (only the copies in `task-files`, `0600`); the dialog showed the new notes; ▶ Executar printed the `.env` value and both servers answered on 24000 and 24001; Testes printed "secret set: True"; the user's terminal saw the value; the model's `fs_read .env`, search, `env | grep DEMO` and `cat .env` found nothing, its `fs_read AGENTS.md` was refused, it had no project instructions in its prompt, and no stored file of the test HOME outside `task-files` holds the value. After the rebase on R3.3, R3.4 and R3.6: Preparar, Executar and Testes appear in the header's ⋯ menu run group; the two tasks' servers answered on 24000 and 24001; Testes printed in the user's panel; the model could not read the user's Run or Tests output (it has no way to name them, and `terminal_read` refuses them, as the unit tests check); no stored file holds the value)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate worktree-environment --strict`; all pass
