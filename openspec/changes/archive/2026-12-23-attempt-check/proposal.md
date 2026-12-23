## Why

R13.7b (phase R13, review of 19 December §5, item 10; first part of R13.30). A code task now says when tests failed or did not run (`verified-outcome`, R13.7a), but the evidence is weak in four ways:

- The model chooses which test command counts. Running one passing test after an edit counts as proof of the whole change.
- A pass that came before later edits still counts, because the result is not tied to the files it judged.
- Editing a test until it passes counts as success.
- The review shows none of it: only one sentence on the task's badge.

## What Changes

- **The app runs the check.** When a turn of a code task changed source files and gave its answer, the app runs the project's own test command once, through the same tool path, sandbox and approvals as the assistant's commands.
- **The command is fixed beforehand.** It is the `test` command of `cortex.json` in the main checkout, copied when the task is created, or a usual command the person chose with one click. The assistant cannot set it.
- **The result belongs to exact files.** It is kept on the task with the Git tree it judged. If the files change afterwards, the review says that the result no longer covers them. A late result cannot replace one for the current files.
- **One correction.** If the check fails, the assistant gets the end of the output and one more try inside the same turn and its limits. The app then checks once more.
- **Changed tests are not a win.** If the tests or their settings changed since the task began, a pass is shown as a pass to look at, with the files named.
- **The review shows it.** Changes gets one line with what was checked and the result. Its details hold the command, exit code, changed test files and output file.

## Capabilities

### New Capabilities

- `code/attempt-check`: the fixed check, its result for exact files, the single correction and what the review shows.

### Modified Capabilities

- `code/tasks`: the app's check comes before the assistant's own test runs as evidence, and changed tests never count as verified.

## Impact

- Kernel: `verify.rs` (which files judge a change).
- App: new `chat/turn/engine/attempt_check.rs` and `chat/toolkit/code/attempt_check.rs`, with small changes to `verification.rs`, `steps.rs`, `limits.rs`, `task_runs.rs`, `tasks.rs`, `environment.rs`, `workspace.rs`, `bash.rs`, `run_end.rs` and `code_commands.rs`.
- Interface: one section in Changes, two new status sentences, five translations.
- Data: optional fields on the existing task and repository records. No new store, dependency, network call or permission.

Linux is the target (owner decision of 22 December). macOS and Windows keep compiling. Without Podman or Bubblewrap they show that the check did not run; checking that in the app is deferred.

## Size

M, in five commits. Task group 4 (choosing a usual command with one click) can be dropped without changing the others. Without it, only repositories whose `cortex.json` has a `test` command are checked.

## Out of scope

- Comparing attempts, choosing a winner and evidence per variant (R13.30, R13.12, R13.21).
- Running the original tests against changed code in a separate copy, as `repo_eval.py` does (R13.21, which must choose without a person).
- Goals written in words, and judging whether the tests cover the request (R13.19a, R13.19). Visual goals (R13.37).
- Checking work done by external agent programs, headless runs (`-p --code`) and Code folders that are not tasks. They keep the R13.7a behaviour.
- Blocking a commit, pull request or merge on the result.
- Telling an old failure from a new one by also running the check on the starting commit.
