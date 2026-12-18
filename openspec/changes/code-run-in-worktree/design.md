## Context

A code task's chat has a `SessionScope` whose only shell root is the task's worktree (`RootOrigin::Worktree`, R1.4/R3.2). Two tools can run code there:

- **`bash.run`** (the Shell connector, R6.9). It runs in the worktree, in a fresh rootless Podman container: the user's image, else the agent workbench's when built, else a plain Fedora 44 pinned by digest. Where Podman is missing it uses bubblewrap with the host's system read-only, and it falls back to the host only when neither works. Its policy is `Ask`.
- **`run_code`** (`chat/toolkit/sandbox.rs`). It runs Python, JavaScript or shell in the chat's own workspace (`chat/sandbox/<conversation>`), under bubblewrap or the workbench. It never sees the worktree. "Always allow" on it is one switch for every chat's isolated runs.

R3.5's ▶ Executar/Testes are the user's own: commands from `cortex.json` (read from the main checkout, approved by exact text) that run in the task's terminal. The model does not start them.

In the audit (U2-06), Haiku 5.5 used `run_code` and tested a pasted copy. On this PC `podman run fedora:44 python3` prints `command not found`, so even `run` could not have run the Python tests without the workbench.

## Goals / Non-Goals

**Goals:** "Run the tests" in a code task runs the project's code in its worktree, isolated as R6.9 isolates it. It works without the 5 GB workbench, asks once per task rather than once per command, and keeps everything that matters asking. The review shows every line that changed.

**Non-Goals:** U2-14 (edits asking after reading command output, which is the untrusted-content gate), the `write_file` card's raw JSON, a toolchain image, isolation on macOS and Windows.

## What a developer expects

Claude Code runs its commands in the folder it was started in. Its sandbox lets them write that folder and a temporary one, refuses writes elsewhere (the home folder), asks before a new network destination, and auto-allows sandboxed commands, so the sandbox replaces most prompts (https://code.claude.com/docs/en/sandboxing, read 18/12). Codex's default "workspace-write" mode works the same way: it writes the workspace, the network is off, and there is no prompt per command. Its security page now redirects to another host, so this was not re-read for this change. The audit's own note was: "Claude Code: os testes correm na pasta real."

Both share one idea: **one place where code runs (the repository), one isolation, and the isolation is what makes asking unnecessary.** Cortex had two places, and the obvious tool used the wrong one.

## Decisions

### D1. `run_code` in a code task is `run`
In a session with a worktree shell root, `Runner::run_code` converts the call and sends it through `tools::execute` with the offered `bash__run` tool. The approval, the agent's "ask first" policy, the Auto check, the untrusted-content gate, the hooks around the call, the audit, the isolation and the output are therefore those of `run`, with no second path to keep in step. On Unix the program goes to its interpreter on standard input through a here-document with a random quoted delimiter (`python3 - <<'CORTEX_<uuid>'`): nothing in it is expanded, the model cannot end it early, and the card shows the code as written. On Windows `cmd` has no here-document, so the program goes as an argument (`script` argv). The time limit is the connector's (120 s at most). If the Shell connector is off in that chat, the model is told so; code never falls back to the chat's workspace, which would recreate the trap.

*Alternatives.* (a) Mount the worktree in `run_code`'s own sandbox. That gives a second isolation of the same folder with different rules: `run_code`'s bubblewrap binds `/` read-only, which shows the home folder. (b) Stop offering `run_code` in tasks. That relies on the model, and models reach for `run_code` by habit (the audit shows it). Routing is invisible to the model and correct either way.

The coding session's prompt now says to run tests and programs with `run`, in the folder itself and never on a copy. When `cortex.json` names a test command, the prompt names it too. The file is read as R3.5 reads it (a plain file only, at most 64 KiB, validated) and only its first line is used. It is a hint for the model and is never run by the app.

### D2. This computer's programs when the only image has none
In `isolation::prepare`, before Podman, a command runs under bubblewrap with this computer's programs when all of these hold:
- the setting "Programas dos comandos das tarefas" is at its default (`computer`);
- no image is named;
- the workbench image is not built (`task_shell::workbench_built`, one `podman image exists`);
- the command is offline;
- bubblewrap works.

These rules are exactly R6.9's D4: `/usr`, `/etc`, `/bin`, `/lib*`, `/opt` and `/nix/store` read-only; the worktree and `<cache>/task-shell` writable; the `.git` file read-only; tmpfs on `/tmp` and `/run`; no home folder, no `/run/user` socket, no network namespace; `env_clear` with R6.9's environment. The first result in a worktree says once that this happened and how to get a container instead. In every other case nothing changes: a named image, the workbench, the network on (bubblewrap has no network), or the setting at `image`.

*Security trade-off.* The plain container adds Podman's default seccomp filter, a separate root filesystem (the host's `/usr` and `/etc` are not visible) and an SELinux `container_t` label. Under bubblewrap the command shares the host kernel with no seccomp filter and can read the host's system folders, which hold programs and world-readable configuration, not the user's data. What the sandbox must stop is the same on both backends: writes outside the worktree and cache, the home folder, sockets, the network and the app's secrets. The plain image cannot run Python or Node.js at all, so "more isolation" there means the tests do not run. Claude Code and Codex make the same trade with lighter mechanisms that leave the whole disk readable. The owner's rule applies: the recommended default plus a setting for the other answer (advanced, five languages).

### D3. One approval per task, in the existing grants
In `tools::execute_with`, a call is *task-sandboxed* when all of these hold:
- it is the Shell connector's `run`;
- the scope is a code task's;
- the session's network is off and the "always on" setting is not chosen;
- Podman or bubblewrap is present (`bash::task_sandboxed`).

For such a call:
- **The card says so.** `Why::task` adds reason kind `task`. The card's line reads: "This runs in the task's sandbox: only the task's folder can change, and there is no network. Allowing it lets the task's next commands run without asking; you can take it back in Settings → Privacy & permissions."
- **Any yes is kept.** "Continuar" and "Permitir sempre" both grant the task's chat the pseudo-tool `task_commands` in `chat/grants.json` through `grants::grant`. That writes the R6.11 `grant` entry to the activity log, and the grant is listed and revoked with the others. "Permitir sempre" also keeps its usual grant of `bash__run`. "Recusar" keeps nothing.
- **Scheduled runs (with `ux-unattended-trust`).** A task's `run_code` goes through `tools::execute_with`, so it gets that change's gates as `run` does. In a run set to pause, the first sandboxed command waits on the task card, and the yes is the same `task_commands` grant that covers the run's later commands. In a run set to refuse, the command is refused with no card. What is hard to undo is refused even in a pausing run (R6.4). The test `a_pausing_scheduled_task_asks_once_and_its_grant_covers_later_runs` checks both.
- **Next calls in the same chat run without a card** when they are still task-sandboxed and nothing asks in every mode (`always_asks`, the Decisor). The untrusted-content gate's question is answered for them (`context.confirmed`), since an offline sandboxed command can send nothing. A hidden-text gate still asks.
- **Isolated or not at all.** The call carries `isolated_only: true`. If no backend can run it at that moment (for example, Podman fails to pull the image and bubblewrap is missing), the connector refuses instead of running it on the host. A model that sets the key itself only makes its own command stricter.

Still asking on every call:
- a command with the network on (the agent allows it, or the setting);
- a command that would run on the host (no backend);
- a recursive delete, a history rewrite or the app's own data (the kernel's `risk`);
- what the Decisor raises.

`run_code` in a task gets all of this through D1. The old `run_code` "Always allow" (every chat) is not touched.

Why a separate grant name rather than `bash__run`: "Permitir sempre" on `run` means every command in that chat, the network-on ones included. The task's yes means only the commands its sandbox makes safe, and the name keeps the two apart in the Privacy list.

### D4. The review shows every changed file
`workspace::diff_against` appends, for each untracked file listed (the panel's "Por confirmar" and restore-point modes), `git diff --no-index -- /dev/null <file>`. Exit code 1 means a difference. A file of 512 KiB or less is shown whole as additions; a link shows its target, never the content it points to; a binary file gets git's one line. This stops at the panel's 400 KB cap. `ChangedFile` gains `from`, the path before a rename, from `--name-status -M`. Deleted files already had their content in `git diff`.

In the page (`changes.ts`):
- a new file renders through `reviewDiff` (line comments work) without "Reverter bloco", which has no committed side; "Reverter ficheiro" deletes it;
- a rename shows "Renamed from {0}." and its diff, or "Same content.";
- the status chip shows a translated word instead of `modified`/`untracked`.

**What tools make stays out.** A test run writes bytecode and caches into the folder it runs in. Without a filter, the review would list `__pycache__/*.pyc` as new files, and "Confirmar tudo" would commit them. The first check in the app showed exactly that. There are two layers:
- **Fewer files at the source.** The task environment (`task_shell::environment(worktree)`, both backends) sets `PYTHONDONTWRITEBYTECODE=1`. It also moves the pytest, mypy and Ruff caches to a folder of the task's own, `/cache/tasks/<repo>-<task>/`, outside the worktree, through `PYTEST_ADDOPTS=-o cache_dir=…`, `MYPY_CACHE_DIR` and `RUFF_CACHE_DIR`. The package caches (pip, npm, Cargo, Go) were already in `/cache`. `CARGO_TARGET_DIR` is left alone: scripts expect `target/`, and Rust repositories ignore it.
- **The review sets the rest apart** (`code/generated.rs`). An untracked file that `.gitignore` covers is already hidden by `--exclude-standard`. Of the rest, a file is "generated" when it has a well-known name (`.DS_Store`, `.coverage`, `*.pyc`, `*.pyo`), or when it sits under a well-known tool folder (`__pycache__`, `.pytest_cache`, `.mypy_cache`, `.ruff_cache`, `.hypothesis`, `.tox`, `.nox`, `.venv`, `node_modules`, `.next`, `.turbo`, `.parcel-cache`, `.gradle`) or under any folder that holds a `CACHEDIR.TAG`. Cargo's `target` writes such a tag, so a source folder that happens to be called `target` still shows. Generated files leave `files` and the diff for `Changes::generated`. The page shows one line, "N ficheiros gerados ignorados", which opens on their list. `commit` unstages new generated files after `git add -A`, so they are not committed either. Files that `.gitignore` covers are not counted: a `.env` is not "generated", and git already hides them.

### D5. Layers and files
- `chat/turn/tools/task_commands.rs` (layer `turn`): `GRANT`, `granted_here`, `grant_here`, `sandboxed`, `task_granted`, `isolated_only`, `from_run_code`. `tools.rs` moved its tests to `tools/tests.rs` to stay under 800 lines.
- `chat/base/approval.rs` (layer `base`): `Why::task`.
- `chat/toolkit/code/{task_runs,workspace}.rs`, `code.rs` (layer `toolkit`): the setting, the diff, the prompt.
- `tools/connectors/bash{,/isolation}.rs` (app crate, outside `chat`): `task_sandboxed`, `ISOLATED_ONLY`, D2.
- `chat/toolkit/code/generated.rs` (layer `toolkit`): `is_generated`, `split`.
- `cortex-machines/src/task_shell.rs` (core crate): `workbench_built`, and `environment(worktree)` with the tool caches.
- No new process-wide static.

## Approval and sandboxing

Summarised from D2 and D3. A code task's command and `run_code`:
- run in the task's worktree under Podman or bubblewrap, writing only the worktree and a cache, with no home folder, socket or network unless the network is on;
- ask once per task for that sandbox;
- ask every time otherwise.

Grants are per chat, recorded, revocable and kept on disk (`chat/grants.json`). Plan mode and scheduled runs refuse as before: `refused_unasked` comes before any grant.

## Risks / Trade-offs

- D2 trades the container's seccomp filter and separate root for this computer's programs (see D2). The setting gives back the container.
- A task's grant lasts until revoked, as other grants do. A worktree that later gets the network on (setting or agent) asks again for each command, because the grant only covers offline sandboxed calls.
- An offline sandboxed command's output can still bring untrusted text into the chat, such as a file in the repository written by someone else. The edit gate keeps treating command output as `shell` (U2-14 is out of scope).
- The here-document goes through `sh -c`, so a program longer than Linux's 128 KiB argument limit fails with an error the model sees. Programs of that size are rare.
- macOS and Windows have no task sandbox, so every command asks there, as before.

## Verification in the app

Run on 2026-12-18 on a private Xvfb with a fresh home, Claude Haiku 5.5, mode "Edita sozinho", a throwaway Python repository whose `soma` returned `a - b` and whose unittest failed, and a task "corrige o teste".

- **Approvals: 2, before 5.** The first command asked once with the task line; "Continuar" kept `task_commands` in `grants.json`. After that, every command ran without asking: `python3 -m unittest -v` before the fix, after it, and in the next turn. The second approval was the `edit_file` of `calc.py`, which asks because the chat read shell output (U2-14's taint, out of scope here). A follow-up turn that wrote a new test file asked once for the `write_file`, for the same reason, and none for its test run.
- **Where the tests ran.** In the task's worktree under bubblewrap with this computer's Python (D2): the plain image has no Python, no workbench was built, and the network was off. The run failed with `AssertionError: -1 != 5`, the edit was made, and the run passed. No `cortex-task-*` container was made.
- **The review.** "Alterações" listed `calc.py` (Modificado), `test_negativos.py` (Novo ficheiro, all 18 lines as additions, with no "Reverter bloco"), and the three `__pycache__/*.pyc` that Python wrote (Novo ficheiro, with the binary note). The app check found two problems, now fixed. First, a binary new file showed only its header: its diff is the single line `Binary files … differ`, which `splitDiff` now skips so that the note shows. Second, with long new files in "Todos os ficheiros" the first card was squeezed: `.diff-file` is now `flex-shrink: 0`.
