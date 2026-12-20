## 1. Diagnosis

- [x] 1.1 Read every failed Cortex run of the pilot step by step, beside the reference harness's run of the same task; classify and count the causes (`design.md` §1)
- [x] 1.2 Fix the held-out sets by seed before reading any of their runs: 10 Terminal-Bench and 6 DeepSWE tasks; a second set of 10 Terminal-Bench tasks for the second round
- [x] 1.3 Reproduce the server that dies with the run outside the benchmark (a logging server on a pipe whose reader exits)

## 2. The turn loop

- [x] 2.1 `cortex-kernel/finish.rs`: `FinishGuard`, `announces`, `append_note`; `engine/finish.rs`: the notes, the check, `Retries`
- [x] 2.2 `cortex-kernel/clearing.rs` and `Conversation.cleared_upto`: tool results cut in batches; `context::request_messages` takes the point
- [x] 2.3 `TurnRequest.unwatched` set by the headless code run: the prompt section, seven attempts, a retry after a reply cut short, no safety side-call in a container
- [x] 2.4 The line of notes in the coding rules
- [x] 2.5 Tests: the guard's verdicts; whole turns that announce, reply empty, check once and are cut short; the cut point holds between cuts and never reaches the last eight results

## 3. Tools

- [x] 3.1 `run`: 2 minutes by default and 30 at most, the output's end on a timeout, a job left in the background stopped and said
- [x] 3.2 `fs_write` creates a new file's folders inside the allowed folders only
- [x] 3.3 `terminal_start` in a container run writes to a file and outlives the run
- [x] 3.4 Tests: timeout output, a job left behind, new folders and the links that must not be followed, a detached command read and stopped

## 4. The agent as a developer

- [x] 4.1 Measure in the trajectories what a developer's tools would have saved (`design.md` §4)
- [x] 4.2 `cortex-kernel/view.rs`: the plain view of command, read, edit, write and search reports, at request time
- [x] 4.3 The usual test command in the session prompt; the changed files in the check
- [x] 4.4 `--without plain-view,done-check` on a headless run, and in the Harbor adapter
- [x] 4.5 Tests: each report's view, unknown JSON untouched, the stored report kept, the test command by project kind

## 4b. Later rounds

- [x] 4b.1 `cortex-kernel/verify.rs`: the count of file changes since the last test run; the reminder, the line in the check and the gate in `engine/finish.rs`; `--without test-gate`
- [x] 4b.2 `Retries::worth_a_try`: every provider failure but a refusal or a 4xx is tried again in a headless run, twelve attempts
- [x] 4b.3 The check asks for one use from start to end
- [x] 4b.4 `engine/review.rs`: the task read against the diff by one call that sees nothing else; `--without review`
- [x] 4b.5 `cortex-kernel/clock.rs` and `engine/time.rs`: the run's time said at two marks, late, the checks skipped late, the last step at 94 %; `time_limit=task` in the Harbor adapter
- [x] 4b.8 `FinishGuard::worked`: announcements counted in a row
- [x] 4b.9 The end of long earlier thinking in a request: built, measured on the pilot sets at two thresholds, removed (`design.md`, Decisions)
- [x] 4b.6 The benchmark meter: the model's own thinking setting, earlier reasoning sent back, rate limits waited out for every harness
- [x] 4b.7 Tests: a test run told from other commands, the gate once, a failure that passes, the review's request and findings, the clock's marks and two whole turns with a limit

## 4c. Cost

- [x] 4c.1 `cortex-kernel/clearing.rs`: only tool results count toward the cut; the meter logs where a request's input goes
- [x] 4c.2 `fs_edit` with `edits`, all or none; the read-once and one-call rules in the coding prompt, inside its length limit
- [x] 4c.3 `cortex-kernel/context.rs` (`fold_point`, `fold_prompt`, the task kept first), `engine/fold.rs` (`fold_context`, the offer, the app's own fold), `engine/compaction.rs` (streamed, tried again); `--fold-at`, `--without fold`
- [x] 4c.4 The review streamed and behind `--review`
- [x] 4c.5 Tests: the cut counts results only; an edit list in order, all or none; a fold cuts at a step and keeps the newest; the task still whole and first after a fold; the model's moment and notes; the app's own fold; the review's list reaches the check

## 5. Measurement

- [x] 5.1 Round 1 on the first held-out set: base harness, this change, the reference harness
- [x] 5.2 Round 2 on the second held-out set and on DeepSWE's
- [x] 5.3 The diagnosed tasks again, reported apart
- [x] 5.4 Everything again on the corrected meter, with the reference harness at both of its settings; a fresh sample of 30 Terminal-Bench and 15 DeepSWE tasks
- [x] 5.5 Numbers, noise and spend in `design.md` §3
- [x] 5.6 Cost a DeepSWE task against the reference harness: tokens, calls, cache, time, and where a request's input goes (`design.md` §3.4)
- [x] 5.7 Each cost change against round 9 on the DeepSWE pilot and held-out sets, by cost a solved task
- [x] 5.8 The run without the check before the end, on both pilot sets
- [ ] 5.9 The runs without the test watch and the plain view (stopped by the gateway's quota)
- [x] 5.10 The final harness on the fresh samples, twice, and on the Terminal-Bench pilot: with gpt-6-luna (`design.md` §3.5); the GLM run is left for later
- [x] 5.11 The review on and off, a full round each with gpt-6-luna: no gain, it stays behind `--review`
- [x] 5.12 A rule that sends a run back to work when its own summary says it is not done: built, measured with gpt-6-luna, dropped

## 6. Checks

- [x] 6.1 No new user-facing string (nothing to translate)
- [x] 6.2 CONTRIBUTING "Before you push", `check-network.py`, `measure-plan.py --check`, `LC_ALL=C generate-types.sh --check`, `generate-commands.py --check`, `openspec validate harness-uplift-1 --strict`
- [x] 6.3 Plan rows R13.4 and R13.7
