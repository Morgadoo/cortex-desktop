One commit per group. Keep new code in the two `attempt_check.rs` files: `runner.rs` and `tasks.rs` are close to the 800-line limit of `scripts/measure-plan.py`.

## 1. The result and the files it judged

- [x] 1.1 Add `cortex_kernel::verify::judges(path)`. Test each family of D5 and near misses (`src/latest.ts`, `contest.py`, `testing_utils/mod.rs`).
- [x] 1.2 Add `toolkit/code/attempt_check.rs`: `AttemptCheck`, `CheckOutcome`, `CodeTask.check`, the changed test files since `base_commit`, `is_current` and `record_check`. Test with real repositories: new, changed, deleted and renamed test; Rust test module; test changed in an earlier commit; script named in the command; commit after a pass; edit after a pass; generated output; a tree Git no longer has.
- [x] 1.3 Test `record_check`: older failure after a current pass, older pass after a current failure, neither current, two writers at once. Make `save_task` take the same lock and keep the saved `check`; test a `record_run` that read the task before the check was recorded.
- [x] 1.4 Add `TaskEnvironment.check`, filled from `cortex.json` when the task is created. Test that a changed worktree copy has no effect.

## 2. The check at the end of a turn

- [x] 2.1 Move the building of `Runner` in `run_calls` to a shared method with no change in behaviour.
- [x] 2.2 Add `turn/engine/attempt_check.rs` and call it from `call_model` after `judge_and_review`. Add `is_timeout` to `bash.rs`. Save the output with `save_tool_output` and delete the file of a replaced result.
- [x] 2.3 Test with a scripted model and a fake Shell connector that counts runs: each condition of D2, one existing grant, a declined card, no sandbox (no card, no run), a hook that blocks, a routine that may not make changes, exit codes 0, 1, 126 and 127, 125 from a container, a timeout, files moved during the check, a new report file, a stop during the check, and an answer saved before it.
- [x] 2.4 Show the wait: notice, running step, Stop, and guidance that stops the check. Test each.
- [x] 2.5 With Bubblewrap, test real `npm test` and `cargo test` checks in a task worktree in Automatic: no card, a pass, a failure, and dependencies missing offline. Skip with a message, not a pass, where it cannot run.

## 3. Verdict and correction

- [x] 3.1 Add `Unverified::TestsChanged` and `CheckIncomplete`, and use the check first in `Evidence::finish`. Replace comparisons with `NoTest` in `run_end.rs` and `code-status.ts` by the blocking rule. Test the table of D7, the routine status and the badges.
- [x] 3.2 Add the correction and `TurnBudget::has_room`. Test: failed then passed; failed twice (exactly two checks and one note); cost limit in Stop mode during the correction (no later model call, first result kept); threshold already passed in Warn mode; step limit; no correction after "Run checks"; totals of the turn include the correction.
- [x] 3.3 Test the four acceptance cases as whole turns: evidence complete, one correction under the same ceiling, weakened test not verified, older answer not shown.

## 4. A usual command, chosen once

- [x] 4.1 Add `Repo.check` and the command `chat_task_check_use` with the text shown. Suggest from the main checkout only. Test accept, changed suggestion, next task of the repository, and a `cortex.json` that has a command.

## 5. The review

- [x] 5.1 Return the result, whether it is current and the suggestion with `Changes`. Add `chat_task_check_output` for the saved output of that task only. Regenerate types and commands.
- [x] 5.2 Read `docs/design-system.md`. Add `webview/pages/app/chat/attempt-check.ts` with the section of D8, using `badge`, `button` and `details`. Keep the mapping from state to words free of DOM and test every row, including that only a current pass with untouched tests gives a success badge.
- [x] 5.3 Run `npm run i18n:catalog`, translate into pt (tu), es, fr, de and ar, and run `npm run check:i18n`.
- [x] 5.4 Add an `attempt-check` journey with the stand-in model, which CI runs without a key: a failed check with one correction, then a pass; an edit that makes it out of date; a weakened test. Show the wait in the real app with a slow command. Check keyboard, focus, 360 px and Arabic. Take before and after images in light and dark with synthetic data.

## 6. Close

- [x] 6.1 Update the plan row R13.7b, `track.md` and `docs/architecture.md`. Record the macOS and Windows checks as deferred by the owner decision of 22 December.
- [x] 6.2 Run `scripts/openspec.sh validate --all --strict` and the checks in CONTRIBUTING.md under "Before you push", including the `code-offline` and `parallel` journeys. The `code` journey needs a real model and was not run.
