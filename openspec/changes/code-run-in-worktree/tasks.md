# Tasks: code-run-in-worktree

## 1. run_code in the worktree (D1)

- [x] 1.1 `tools/task_commands.rs`: `from_run_code` (quoted here-document with a random delimiter; argv on Windows; the connector's time limit)
- [x] 1.2 `Runner::run_code`: in a task, through `tools::execute` with `bash__run` (agent policy, Auto check); refused when the Shell connector is off
- [x] 1.3 The coding prompt: run tests with `run` in the folder; `cortex.json`'s test command
- [x] 1.4 Tests: the conversion; through the real connector and bubblewrap, a failing test, `run_code` fixing `calc.py` in the worktree, writes outside refused, the test passing

## 2. This computer's programs (D2)

- [x] 2.1 `task_shell::workbench_built`; `isolation::prepare` runs offline commands under bubblewrap first when the only image is the plain one; one-time notice
- [x] 2.2 `TaskSettings::shell_programs` (`computer` default, `image`), schema entry `task-commands-programs`, the row in Ferramentas, generated types

## 3. One approval per task (D3)

- [x] 3.1 `bash::task_sandboxed`, `ISOLATED_ONLY` (refuse the host fallback)
- [x] 3.2 `execute_with`: the `task_commands` grant, `Why::task` and reason kind `task`, the gate's question answered for sandboxed calls
- [x] 3.3 The card's line in `approval-reasons.ts`
- [x] 3.4 Tests: three runs ask once, grant and audit entry; a recursive delete, the network on and another task ask; Refuse keeps nothing; the card's line

## 4. The review (D4)

- [x] 4.1 `diff_against`: untracked files' `git diff --no-index`; `ChangedFile::from`
- [x] 4.2 `changes.ts`: a new file's diff without "Reverter bloco", "Renamed from", translated status
- [x] 4.3 Test: new, deleted and renamed files in the diff
- [x] 4.4 `code/generated.rs`: generated files set apart from the review and the commit; the one-line note; test
- [x] 4.5 `task_shell::environment(worktree)`: `PYTHONDONTWRITEBYTECODE=1` and per-task pytest, mypy and Ruff caches; test

## 5. Strings

- [x] 5.1 `node scripts/ui-strings.mjs`; pt (tu), es, fr, de, ar

## 6. Checks and the app

- [x] 6.1 The app on a private Xvfb: a code task "corrige o teste" on a throwaway Python repository: approvals counted, tests in the worktree, the diff with a new file; screenshots
- [x] 6.2 CONTRIBUTING "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `openspec validate code-run-in-worktree --strict`
- [x] 6.3 `terminal::tests::runs_in_the_background_and_stops`: wait for the background child's end instead of checking once (it failed under a full parallel run)
