## Context

Paths are relative to `src-tauri/src/chat/` unless they start with `crates/` or `webview/`.

What exists, and what this change does with it:

| Piece | Today | Here |
|---|---|---|
| `turn/engine/verification.rs` `Evidence`, `classify`, `Finish` | Captures the worktree's Git tree when the turn starts, keeps the exit code of the last test command the model ran, classifies the ending | Extended: the app's result comes first |
| `toolkit/code/task_runs.rs` `Unverified`, `LastRun`, `record_run`, `resting` | One reason per run; `blocks()` decides Needs you or To review | Two new reasons. `LastRun` and `record_run` keep their shape |
| `toolkit/code/checkpoints.rs` `capture`, `code.rs` `changed_paths` | The tree of all files Git does not ignore, without touching the index; paths between two trees | Reused as the identity of an attempt |
| `toolkit/code/environment.rs` `TaskEnvironment.config` | `cortex.json` read from the main checkout when the task is created | Its `test` command is the check |
| `toolkit/code.rs` `tests_command` | `cortex.json`, or the usual command for the project's files | Reused to suggest a command |
| `turn/engine/runner.rs` `Runner::run` | Hooks, approval, sandbox, activity log for one tool call | The check is one such call |
| `turn/engine/finish.rs` `judge_reply`, `note`, `go_on` | Sends a turn on for another step in the same loop | Reused for the correction |
| `turn/engine/limits.rs` `TurnBudget` | Steps, money and time of the turn (R13.4a) | Unchanged ceiling; one question added |
| `turn/engine/tool_output.rs` | Long outputs (as much as the Shell connector returns) in `chat/tool-outputs/<chat>/<call>.txt`, sealed at rest | Holds the output file of the check |
| "Run checks" (`webview/pages/app/chat/chat-view.ts:549`) | Sends "Run the project checks and report the results." to the model | Unchanged. The turn it starts also ends with the app's check |
| "Tests" in the ⋯ menu (`environment::start`) | Runs `test` in the terminal, outside the sandbox, with the person's `.env` | Unchanged, and not evidence |
| `toolkit/code/deliverables.rs` | Artifacts copied into the worktree | Not used: a deliverable is not a test result |

A task can have several chats, and their turns can run at the same time in the same worktree. The task queue holds one slot per chat, not per task, so "the last to finish" does not mean "the current files".

## Goals / Non-Goals

**Goals:** a result the assistant did not choose, tied to exact files; honest words for every state; at most one correction inside the turn's limits.

**Non-Goals:** proof that the tests cover the request; protection against code written to deceive its own tests; a second board or store.

## Decisions

### D1. The criterion and the command are one fixed pair

The criterion is a sentence the app owns: "Check: the project's tests pass". Its command is `TaskEnvironment::check_command`, the first of these:

1. the `test` command of `cortex.json`, which `TaskEnvironment.config` already holds as it was in the main checkout when the task was created;
2. `TaskEnvironment.check`, copied at the same moment from the repository's own choice, `Repo.check`, which the person makes in the review (D7).

Nothing in the worktree is read for it, and no tool can write either field. `Evidence::start` copies the command when the turn starts, so a choice made during a turn applies from the next one.

With one possible criterion, "no criterion" and "no command" are the same state, shown as "No check is set up". A criterion in the person's own words belongs to R13.19a.

The approval of `cortex.json` (`Repo.approved_config`) is not required. It covers commands outside the sandbox, with the network and the person's `.env`. The check gets none of these. The command is not trusted: it runs where the model could already run the same text.

*Rejected:* a command proposed by the model (it could choose an easy one); a new key in `cortex.json` (`test` already means this); running a guessed command without asking. A guess often fails for reasons unrelated to the change, such as missing dependencies offline, and each false failure would cost a correction and a "Needs you".

### D2. When the check runs

`attempt_check.rs` (layer 2, `turn/engine`) runs after `judge_and_review` accepted a reply with no tool call, and only if all of these hold:

- the chat belongs to an active code task run by Cortex's own engine, and a command is fixed;
- the turn changed source files (`edit_of`), or ran a test command, or continues a turn a limit stopped;
- the turn is not on its last step, was not stopped, and no guidance from the person is waiting;
- no passed check already covers the same tree and command.

The answer is saved first, so closing the app during a long check loses nothing. A question that changes nothing starts no check. "Run checks" does, because the model runs the tests in that turn.

If the turn ends at a limit, no check runs. `Finish::Limited` keeps its meaning and Continue its place.

**The wait is visible.** The turn has not ended, so the task stays "Working" and the composer keeps Stop. Under the answer, a notice says "Running the project's tests to check this work. Stop ends them.", followed by the running command as an ordinary step with its time, through the existing `ToolStart` and `ToolEnd` events. Neither stays in the saved chat: the model did not make that call, and the result is in the review.

**A message sent meanwhile** joins the turn at once, as at any other step: the running check is stopped, nothing is recorded, the assistant answers the message and the check runs again when it has finished. Waiting up to ten minutes to deliver it would be worse, and the message usually changes the files. A message queued for later (Alt+Enter) waits for the end of the turn, check included.

*Rejected:* counting the model's own run of the same command. It would save time, but parallel calls in the batch and later edits make the judged files uncertain. One command run by the app is simpler to explain.

### D3. The command runs on the existing path

The check is a `ToolCall` for `bash__run` with `command`, `timeout` and `isolated_only: true`, passed to the `Runner` that `run_calls` already builds; building it moves to one shared method. The call therefore meets the same things as the model's own:

- the agent's allowed tools and "ask first" rule, the person's hooks, the confidential-content refusal and the activity log;
- the task's single yes for sandboxed commands (`task_commands`), or a card if it was not given. With the network on, each check asks, as any command does;
- in a routine that may not make changes, a refusal.

`isolated_only` means that the command runs in Podman or Bubblewrap, or not at all. Before the call, `sandbox_available()` is asked, so nobody gets a card for a command that cannot run.

**Proved with Bubblewrap** in a task worktree, through the real connector, in Automatic with every card declined (`turn/engine/attempt_check/tests/real_tests.rs`):

| Command | Card | Result |
|---|---|---|
| `npm test`, tests passing or failing | none | Passed or Failed |
| `npm test`, its runner not installed | none | exit code 127: a program is missing |
| `cargo test`, tests passing or failing | none | Passed or Failed |
| `cargo test`, a dependency not in the cache | none | exit code 101, recognised as a missing package |

The time limit is ten minutes, or what is left of a time limit that stops the turn, if less. `bash.rs` gets `is_timeout`, next to the sentence it recognises, so the engine does not repeat the text. Stopping the turn stops the command.

This change adds no approval rule. When R13.8a replaces the decision behind `tools::execute`, the check follows it. Only the call's `isolated_only` must keep its meaning, as that proposal also requires.

### D4. The result belongs to a tree

`CodeTask.check: Option<AttemptCheck>` (`toolkit/code/attempt_check.rs`, layer 1), beside `last_run`:

```rust
pub struct AttemptCheck {
    pub command: String,
    pub tree: String,             // the files it judged
    pub outcome: CheckOutcome,    // Passed, Failed, TimedOut, FilesMoved, NoSandbox, NotAllowed, NotFound, Error
    pub exit_code: Option<i32>,
    pub corrected: bool,          // after the one correction
    pub judging: Vec<String>,     // test files and settings changed since the task began, at most 20
    pub judging_total: u32,
    pub output: Option<String>,   // id of the output file
    pub conversation_id: String,
    pub run: String,              // the same id as in the activity log
    pub at: DateTime<Utc>,
    pub seconds: u32,
}
```

It is not inside `LastRun`, because the next turn replaces `LastRun`, even one that only answers a question.

The tree is captured before and after the command. If a file of the first tree changed or disappeared, or a new source file appeared, the outcome is `FilesMoved` and does not count, whatever the exit code. Other new files, such as a report the tests wrote, are allowed, and so is a lockfile the command brought up to date. The second tree is then the one kept.

**Current or not** is computed when the review opens, never stored: the result is current if the task's command is the same and no path differs between `tree` and a fresh `capture`, apart from output that `generated.rs` already recognises. A commit changes no file, so it keeps the result. A tree Git no longer has counts as not current.

**Late results.** `record_check` reads the task again, decides and writes under one file lock. It is the only writer of `check`: `save_task` takes the same lock and keeps the saved value. Otherwise `record_run` of another chat, which reads the task, runs Git and then saves it, could put an old result back. A result for the current files always replaces the saved one. A result for other files replaces it only if the saved one is not current either and is not newer. The engine records the check itself, before the turn ends.

### D5. Changed tests

`cortex_kernel::verify::judges(path)` is a pure function over the path:

- **tests:** folders named `test`, `tests`, `__tests__`, `spec`, `specs`, `testdata`, `fixtures`, `__snapshots__`; files such as `test_x.py`, `x_test.go`, `x.test.ts`, `x.spec.ts`, `XTest.java`, `x.snap`;
- **settings that decide how tests run:** `conftest.py`, `pytest.ini`, `tox.ini`, `setup.cfg`, `pyproject.toml`, `package.json`, `Cargo.toml`, `.cargo/`, `Makefile`, `justfile`, and the configuration files of Jest, Vitest, Mocha, Karma and Playwright.

A path named in the command itself (`./run_tests.sh`) counts as a setting. For Rust, a changed `.rs` file counts as a test if its text from the first `#[cfg(test)]` differs.

The comparison is between the task's `base_commit` and the judged tree, not the start of the turn. Otherwise one turn could weaken a test and the next one win with it. A **new** test file does not count, since it takes nothing away. A changed, deleted or renamed one does, and so does any change to a setting.

This never fails the check: many good changes must update a test. A pass becomes `Unverified::TestsChanged`, which does not block: the task goes To review with the reason, and the review lists the files. The app does not say who changed them, because it cannot know. The same rule applies when the only evidence is the model's own passing run.

*What is taken from `repo_eval.py`:* the idea that files which judge are not the candidate's to decide, and a shorter list. *What is not:* restoring them and judging a rebuilt tree. That needs a second checkout with its dependencies and would fail every change that rightly updates a test. R13.21 needs it, because there no person looks before the choice.

### D6. One correction

It starts only if all of these hold:

- the check **failed**: its exit code is not 0, 126 or 127 (a program is missing), nor 125 in a container (Podman itself failed);
- the turn changed source files, or continues one that a limit stopped;
- this turn had no correction yet.

The request-only `note` carries the command, the exit code and the end of the output, marked as program output and not instructions. It says that the failure may be older than the change, to fix only what the change broke, and not to change tests to make them pass. `go_on` gives the next step of the same loop, so:

- the step counter, cost, time, monthly budget and workers' shared budget continue. Nothing is reset;
- the time of the check counts as time of the turn;
- `TurnBudget::has_room` must be true: the turn has not reached its configured cost, time or steps, even if the setting is to warn and continue. The app does not start extra work past a number the person chose. A correction that crosses it later follows the person's setting, like any other step.

When the model answers again, the app checks once more with `corrected: true`. A second failure ends the turn as `TestsFailed`, "Needs you". There is no third check in a turn. If a limit stops the correction, the turn ends as limited and the first result stays, shown as not current if files changed.

**Packages missing offline.** The sandbox has no network. A failure reads as "not available" only when the runner itself says so before any test starts (`cortex_kernel::verify::missing_package`): Cargo cannot get a dependency and could not connect, npm or npx cannot fetch a program, or Python has no module for `python -m`. Exit code 127 covers `npm test` without `node_modules`. The limit: a test file that cannot import a package fails like any other test, because the same message appears when the change itself imports a wrong name.

Declined, timed-out, unisolated and missing-program checks start no correction: the assistant cannot fix them by editing.

### D7. What the evidence decides

`Evidence::finish` keeps its order: an empty answer, a tool call written as text and an announcement come first. Then:

| Check | Ending | Status |
|---|---|---|
| Passed, tests untouched | `Verified` | To review |
| Passed, tests changed | `Unverified::TestsChanged` (new) | To review, with the reason |
| Failed | `Unverified::TestsFailed` | Needs you |
| Timed out, files moved, no sandbox, not allowed, program missing, error | `Unverified::CheckIncomplete` (new) | To review, with the reason |
| None ran | As today, with D5 on a passing run | As today |

A failed check counts even in a turn that changed nothing, such as "Run checks". `blocks()` stays the one place that separates the two groups. The places that name `NoTest` instead of asking it (`run_end.rs` `status_of`, `code-status.ts` lines 59 and 102) must use the same rule.

**A usual command, chosen once.** Without a command, the backend offers `tests_command` of the *main checkout*. "Use this check" sends back the text shown. The backend works it out again, refuses a different one and saves it in `Repo.check` and in this task. There is no free text field: another command goes in `cortex.json`.

### D8. What the person sees

One section at the top of Changes, for tasks only, built with `badge`, `button` and the native `details` already used there. There is no new factory, dialog, page or board column.

Always visible: the criterion, a badge and one sentence.

| State | Badge | Sentence |
|---|---|---|
| Passed | Passed (success) | The project's tests passed on these files. |
| Passed after a correction | Passed (success) | The project's tests passed on these files after one correction. |
| Passed, tests changed | Look first (warning) | The tests passed, but the tests or their settings changed too. Look at those files first. |
| Failed | Failed (danger) | The project's tests are failing. |
| Failed after the correction | Failed (danger) | The project's tests are still failing after one correction. |
| Timed out | Not finished (warning) | The tests took too long and were stopped. |
| Files moved | Not finished (warning) | Files changed while the tests ran, so the result does not count. |
| No sandbox | Not checked (neutral) | The tests did not run: this computer cannot isolate them. |
| Not allowed | Not checked (neutral) | The tests did not run because they were not allowed. |
| Program or package missing | Not checked (neutral) | The tests did not run: a program or package they need is not available. |
| Error | Not checked (neutral) | The tests could not start. |
| No result yet | Not checked (neutral) | These changes have not been checked. |
| No command | Not checked (neutral) | No check is set up for this project. |
| Not current | Out of date (warning) | Files changed after this check. It does not cover the changes below. |

The words "Check:" keep the criterion from reading as the result ("The project's tests pass — Failed"). The pull request bar beside it said "No checks yet" for a task without a pull request, which contradicted a pass; it now says "No pull request yet".

"Out of date" wins over every other result: an old pass never shows a success badge.

Under **Details**, closed at first: the command, exit code, time and date, changed test files, and "Show output", which reads the output file. This is the "file of the attempt" in the plan. The files the attempt changed are listed below in the same dialog. A failed check opens Details by itself, and Details then says: "This check cannot tell old failures from new ones. These tests may have been failing before this task." The result never says who caused a failure. No global setting is needed.

The output is shown as plain text and never translated. It passes through the same masking of vault secrets as any command's output. A new check deletes the file of the one it replaces.

## Risks / Trade-offs

- **Slow test suites.** A turn that changes code now waits for the tests, up to ten minutes and twice after a failure. The notice says so and Stop works. The person can choose a faster `test` command.
- **Failures that are not the change's fault.** Tests that already failed, or that need the network or `.env`, fail here too. The first costs one correction and "Needs you". The proposal leaves the comparison with the starting commit out; if this is frequent, that is the next step.
- **A test that proves nothing.** Exit code 0 is what counts, so `test: "true"` passes. The command is visible and the assistant did not choose it.
- **Tests this list does not know.** A script that `npm test` calls, or tests in an unusual folder, can change without being named. The diff still shows them.
- **Notes on good work.** Many good changes edit an existing test or `package.json`, and will show "Look first". It is a note, not a stop, and it names the files.
- **Parallel branches.** `feat/harness-uplift-2` also changes `finish.rs`, `steps.rs` and `turn_parts.rs`. The check lives in its own file and touches `steps.rs` in two places.
