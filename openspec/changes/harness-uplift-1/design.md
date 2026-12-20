## Context

Package `harness-uplift-1` (R13, parts of R13.4 and R13.7). The pilot of `harness-bench` ran Cortex's code agent headless, inside each task's container, with GLM-5.3-Flash (reasoning effort high), and Pi with the Oppi plugin, the leaderboard's first, on the same tasks and machine. Cortex solved 5 of 10 Terminal-Bench 2.1 tasks against Oppi's 8, and none of 10 DeepSWE v1.1 tasks. The owner's request for this package: the harness must carry a weak model, taking off it the effort it cannot make alone.

Everything below comes from reading runs, not from guessing: the pilot's (34 Cortex runs with at least three steps, 1,341 tool steps), the reference harness's on the same tasks, and this package's own. No task's solution or hidden tests were read, and nothing in the code names a task or a benchmark.

## 1. Diagnosis

### 1.1 Where the failed runs went wrong

Each failed Cortex run was read step by step, beside Oppi's run of the same task where there was one. A run can show more than one cause.

| # | Cause | Runs | What it looked like |
|---|---|---|---|
| A | **The turn ended by accident.** A reply with no tool call was taken as the answer: empty, or one line announcing the next step. | 10 | Pilot: cobol-modernization ("Now the crucial test: …:"), etree (2 calls, empty answer, 31 output tokens), fastapi ("Let me trace the dispatch path…:"), dasel and returns in the second DeepSWE run (20 and 30 steps, no edit), tomlkit (13 calls, empty). Held-out, base harness: make-doom-for-mips (empty), tune-mjcf (4 calls, "Now let me test larger timesteps…"), crack-7z-hash (empty). One more passed by luck (cancel-async-tasks). In the raw stream log, 41 of 1,338 replies stopped without a call; about one in six of those was empty or an announcement. In DeepSWE such a stop also means nothing was committed. |
| D | **Infrastructure**, not the harness: the meter unreachable through Podman's shared network, the gateway answering 503 or limiting requests, a stream that hung. | 18 | Eleven runs of the pilot's second Terminal-Bench round, seven of its DeepSWE runs. A harness cannot solve these, but it can survive more of them: the base harness gave up after 6 seconds of a failing provider, and a reply cut short after 20 minutes of work ended two runs of expr-try-catch-errors. |
| C | **The request was not done to the letter.** | 4 | kv-store-grpc (a field named `val` where the task says `value`), log-summary-date-ranges (rows the task lists left out as optional), cancel-async-tasks (an edge case reasoned away), configure-git-webserver (no sshd). All ended with a confident summary. |
| B | **A server died with the run.** | 2 | configure-git-webserver, twice: "Web server returned HTTP 000". Reproduced outside the benchmark: a server whose output is on a pipe stays alive when the reader exits, and fails at its next line of log. |
| E | **The model lost what it had read.** Only the eight most recent tool results went in full. | 2 | expr-try-catch-errors: 75 file reads, the same ranges up to five times, no edit in 105 steps and 24 minutes; context swinging between 19k and 51k tokens with few cache hits; 15k to 28k tokens of thinking a step, since reasoning is not sent back. The second run of the same task made its first edit at step 68. |
| F | **Near misses.** The work was done and tested, and a few hidden tests still failed. | 3 | dasel (142 of 146), etree (48 of 52), httpx-streaming (107 of 108). Oppi's run of dasel missed the same four. Not a harness fault that these logs can name. |

Smaller losses seen on the way, each a few steps per run: `fs_write` refused a file in a folder that did not exist (three failed calls in each pypi-server run); `run` stopped a command after 30 seconds, 2 minutes at most, and returned none of its output; `server &` inside `run` held the call until the limit and then failed it; in a container run every command cost an extra model call for a safety check whose answer is always yes (about 45 % of all calls).

### 1.2 Compared with the reference harness and with a stronger model

Oppi gives the model four tools (read, bash, edit, write), a prompt of about 230 tokens, and plain-text results. It suffers cause A too (its fastapi run ended on an empty reply) and misses the same hidden tests on dasel. What it does not have is B (its bash output goes to a file), the 30-second limit (300 seconds by default) or E. So the gap in the pilot was not a matter of how many tools the model had.

The other agent's reference runs with Opus in Cortex all ended in the first minutes on an unreachable meter (cause D), so there is no trajectory of a stronger model to compare step by step. What can be said from the published table is that the same harness changes move a strong model less: the weak model's failures here are mostly failures to keep going and to check, which a strong model does unprompted.

### 1.3 What the trajectories say about developer tools

See section 4 («O agente como um programador»).

## 2. What was built

In the shared turn loop and tools, so a code task in the app gets the same; what only makes sense with nobody watching is behind the headless run (`TurnRequest.unwatched`, set by `cortex-desktop -p --code` only).

| # | Support | For | Where it applies |
|---|---|---|---|
| S1 | **Finish guard.** A reply with no tool call that is empty or ends announcing a step gets a note with the next request (not saved) and the turn goes on; each note is worded apart from the last; three a turn. | A | Coding sessions, in the app and headless (`cortex-kernel/finish.rs`, `engine/finish.rs`) |
| S2 | **Check before the end.** The first reply that claims the work is done gets one check, saved in the conversation: the task again, what to hold against it, the changed files. A line or two is first asked about (the next call, or the summary) and does not spend the check; six notes a turn. | A, C | Headless runs |
| S3 | **Tool results cut in batches.** Nothing is cut until the request passes 40 % of the window (8k to 64k tokens); then the oldest go together, down to half, from a point kept with the conversation. | E | Every chat (`cortex-kernel/clearing.rs`) |
| S4 | **A line of notes before each tool call**, in the coding rules. | E | Coding sessions |
| S5 | **Commands get time and keep their output**: 2 minutes by default, 30 at most; the end of the output when stopped; a job left in the background no longer holds the call. | smaller losses | Every use of `run` |
| S6 | **`fs_write` creates a new file's folders**, checked against the allowed folders as the path will be. | smaller losses | Every use of `fs_write` |
| S7 | **Background commands outlive a container run**: their output goes to a file. | B | `--unattended-container` |
| S8 | **Surviving the provider**: seven attempts with a capped wait, also after part of a reply streamed; no safety side-call where every answer is yes; the prompt says nobody is watching and that the task's wording wins. | D, C | Headless runs |
| S9 | **Plain view of tool results** (section 4). | cost, reading | Every chat |
| S10 | **The usual test command** in the session prompt, from the files at the repository's root. | section 4 | Coding sessions |
| S11 | **Test watch.** The file changes since a command last ran tests are counted; every six without a test run the next request says so, with the project's test command; the end check says where the tests stand; a summary that comes with untested changes is sent back once. | F, tests late or never | Reminder: coding sessions with a known test command. Gate: headless runs (`cortex-kernel/verify.rs`) |
| S12 | **Any provider failure that may pass is waited out**: twelve attempts, and in a headless run every failure except a refusal or a 4xx (the gateway's "Model is not available" came with HTTP 200 inside the stream and ended runs). | D | Headless runs; the app keeps three attempts and its own reading |
| S13 | **One real use from start to end** asked for in the end check, the way the task will use what was built. | C (a server up that answers 404) | Headless runs |
| S14 | **Review of the diff against the task.** At the first summary one model call sees only the task and `git diff` since the run began, and lists what the task asks for that the changes do not do; findings join the check. | C, F | Headless runs in a git repository (`engine/review.rs`) |
| S16 | **The run's clock.** A run with `--time-limit` is told the minutes left at 75 % and at 88 % of its time, and nothing before; no diff review past 75 %, no further check near the end, and the next step is the last at 94 %. The Harbor adapter passes the task's own limit (`time_limit=task`). | runs stopped by the task's time limit mid-work | Headless runs with a limit (`cortex-kernel/clock.rs`, `engine/time.rs`) |
| S17 | **Announcements counted in a row.** A model that takes the note and works gets its notes again; six in a row (three in the app) still end the turn, forty a turn at most. | A (runs ended on "Let me …:" after 50 to 130 calls) | Coding sessions (`cortex-kernel/finish.rs`) |
| S18 | **Only tool results count toward the cut of old results** (S3's budget counted the model's own thinking and calls too, so past about 50k tokens of context a result was cut on 21 to 31 % of steps, each cut a cache miss and often a re-read). | cost: 20 of 42 logged cache misses followed a cut | Every chat (`cortex-kernel/clearing.rs`) |
| S19 | **Several edits in one call.** `fs_edit` takes `edits`, a list applied in order, all or none; a miss names the edit and leaves the file as it was. Two rules in the coding prompt: read a file to be worked on whole, once; put all the changes to one file in one call. | cost: 33 edit calls a task against the reference harness's 17, 44 looks at a file already seen against 18 | Every use of `fs_edit`; coding sessions |
| S20 | **A long turn folds its earlier steps into a note, at a moment the model chooses.** Past 75 % of the room (the window, 200k tokens at most) the model is told once that it can call `fold_context` with what it wants kept, when the part it is on is done; a fifth of the room later the app folds by itself. The steps before the newest 15 % become a note under fixed headings (done, files, found out, decisions, left to do) with the model's own notes below it; the task's text stays whole and first. The summary call is streamed; a fold that fails is tried again later, three times a turn. | cost: no summary ever ran inside a one-message run (one request carried 916k tokens) | Every turn with tools (`cortex-kernel/context.rs`, `engine/fold.rs`, `engine/compaction.rs`); `--fold-at`, `--without fold` |
| S21 | **The review (S14) is streamed, and asked for with `--review`.** | S14's call was lost more often than it arrived (below) | Headless runs |
| S15 | **500 steps instead of 200** for benchmark runs, as an option of the Harbor adapter (`max_turns`), not a new default. | runs cut at the step limit | The benchmark kit |

### Decisions

- **The guard decides in the kernel, the wording is the app's.** `FinishGuard::judge` is a pure function of the reply's text and whether tools were used; it is tested without a model.
- **A note is not saved; the check is.** A note corrects one reply and would be noise afterwards. The check must stay in view while the model works through it, and a person opening the conversation later sees why the run went on.
- **Chats are left alone.** Outside a coding session every reply is the answer, as before: a person is there, and a colon at the end of an answer is ordinary.
- **The check is headless only for now.** In the app it would cost a step on every turn of a person who is watching. The owner's rule for a doubt (a default and an advanced setting) is kept for the package that brings the check to the app's code tasks, with R13.7's "Terminado com dúvidas".
- **The cut point is stored** (`Conversation.cleared_upto`, absent from older files). Recomputing it each step would move it and break the provider's cache; an edit or a regeneration pulls it back.
- **A job left behind by `run` is stopped, and the result says so.** Leaving it would look like success and fail later, at its next line of output, with nobody to see it. The model is told how to leave one running; in a container run `terminal_start` does.
- **New folders are resolved before they exist.** `fs_write` resolves the deepest existing folder, links included, and checks the allowed folders against the final path, so no folder is made outside them or through a link.
- **The plain view is made at request time.** The conversation keeps the tool's JSON report, which the window draws from; only a result too long to keep whole is stored as text.
- **The test watch states a fact and does not block.** It counts changes and test runs from the tool calls themselves; the gate fires once, and a model that answers that the tests cannot run here ends the run. A known runner or a script named as a test counts; an install does not.
- **The review sees none of the work.** A model that has worked 150 steps on a task reads its own summary as proof. The reviewing call gets the task and the diff only, so it reads them as a second person would; it reports, and the working model decides. One call, about the size of the diff.
- **The clock speaks late.** Its first version named the limit in the prompt and at the half. Runs told at the start that they had ninety minutes for a task that takes fifteen produced 1.9 times the output tokens for the same result (DeepSWE pilot, 7/10 against 8/10). A deadline is said when it matters: at three quarters and near the end.
- **Earlier thinking is carried whole: the cut was built, measured and removed.** Carrying only the end of long thinking from earlier steps halved the input tokens of short tasks (Terminal-Bench pilot: 1,044k to 478k a task, 27/30 both) but on long coding tasks the model worked out again what it had already concluded: 1.5 to 2 times the model calls and output tokens on the DeepSWE pilot at both thresholds tried (2,400 and 12,000 characters), with no more tasks solved, while the same harness without the cut, run again in the same hours, stayed where it was. What a long thought holds is the plan, and its end alone does not carry it. A summary of the thought, made once, is the version worth trying next (§5).
- **The fold's moment is the model's, its form is the app's.** A person compacts at a natural break, and the owner asked for the same: the model is told the context is filling and folds when the part it is on is done, with its own notes; the app only folds by itself if the model lets a further fifth of the room go by. The note's headings are fixed, the newest steps stay whole, and the task is sent again as it was written, so a fold cannot lose a requirement.
- **75 % by default, 60 % for a run that must be cheap.** At 60 % runs cost least and solved fewer tasks in both attempts (18 of 32 against 21 of 32 with no fold); at 75 % they solved as many as without (11 of 16) at two thirds of the cost a solved task (§3.4). A fold below a third of the room is refused: with replies that carry 20 to 36 thousand tokens of thinking it frees too little to pay for its summary.
- **A model call that may think for a minute is streamed.** On the path from a task container to the gateway a connection silent for about 40 seconds is dropped, and the gateway itself answers 504 after 90. The first four folds were lost that way, and so was the review of S14 since round 5: 5 of 9 review calls in round 9's DeepSWE pilot ended in a 504. Both calls now stream.
- **The review is off unless asked for.** Once it always arrived it added a sixth more model calls and no solved task (10 of 16 at $0.99 a solved task, against 21 of 32 at $0.79 where it was mostly lost; with the fold, 4 of 7 with it and 5 of 9 without, cut short by the gateway's quota). Too few trials to drop it, enough not to make every run pay for it: `--review` turns it on, and the decision waits for a full round.
- **Batched edits are all or none.** An edit list applied in part would leave the file in a state the model has not seen; the error names the edit that missed and says that none was applied.
- **Time is told, not enforced on commands.** The clock states the minutes left and what they ask for; it does not cut a command's own timeout to the time left. That would need the step's call arguments rewritten in a function already at its size limit, and the note names the rule ("give no command more time than is left"). If runs still die inside one long command, the cut belongs in the `run` tool.
- **Thinking is not lowered near the deadline.** The owner's gateway offers this model two settings only, unbounded and almost none, and the app has no effort entry for it. A provider effort table is the place for that, in a later package.
- **No change in the provider layer for effort or reasoning.** Checked against the owner's gateway directly: Cortex sends no effort unless the model's catalog entry supports one and the speed asks for it, and it sends earlier reasoning back as the thinking part the reply came in, which the gateway takes (a headless run without the meter: done in 6 calls, no 422). The fault was in the benchmark meter (§3.1).
- **Safety of the app is unchanged.** Automático asks where it asked. The skipped safety side-call, the detached background commands and "everything allowed" are all behind `--unattended-container`, which refuses to start outside a container.

## 3. Measurement

### 3.1 How it was measured, and the fault found in the meter

Harbor 0.29 runs each task in its own Podman container; both harnesses reach the model (GLM-5.3-Flash on the owner's gateway) through `e2e/harness-bench/meter.py`, which counts tokens and cost per trial. Terminal-Bench 2.1 and DeepSWE v1.1, scored by each task's own verifier (in DeepSWE every new test must pass and no old one may break). Three kinds of task set, reported apart: the **pilot** sets (10 + 10 tasks) whose failed runs were read to design the supports; **held-out** sets, fixed by seed before any of their runs was read (10 Terminal-Bench tasks for round 1, another 10 for round 2 on, 6 DeepSWE); and a **fresh** sample (30 Terminal-Bench and 15 DeepSWE tasks, seed 20261220), of which only totals, endings and time-limit counts were looked at until the last harness had run on it. Runs lost to the machine (Podman not answering, container setup timing out) are left out of a rate and counted beside it.

Half way through, the reference harness scored 3 of 13 on DeepSWE where the public table gives it 64 %. The cause was the meter, not either harness:

- it forced `reasoning_effort: high` on every request, and on this gateway any effort value cuts the model's thinking to a few dozen tokens a call (the same prompt: 11,238 and 18,526 reasoning tokens with no field, 35 and 52 with `high`, 46 and 68 with `max`);
- it dropped the reasoning of earlier steps, which the gateway refuses in the usual field and takes as a thinking part.

So rounds 1 to 5 were first measured on a model that barely thought. The meter now has `--effort default` and `--keep-reasoning`, and waits out the gateway's rate limits for every harness (with ten trials at once, 138 of 551 calls in ten minutes were refused, and the reference harness dies on the third refusal). Everything was run again on it (§3.3). The app itself has neither fault: it sends no effort for this model and sends reasoning back in the form the gateway takes (a headless run straight to the gateway: done in 6 calls, no refusal).

The reference harness sends `reasoning_effort: high` and caps output at 32,768 tokens itself, as on the public table. With its effort removed the model thinks without limit and four of its five DeepSWE pilot losses ended on an empty reply after exactly 32,768 tokens of thinking; raising the cap did not help it. It is therefore reported at both settings, its own (effort `high`, reasoning kept) and the corrected meter's, and compared at the better one.

### 3.2 On the first meter (a model that barely thinks)

Kept because the rounds were designed on these numbers, and because they show what the supports do for a model that does not plan.

| Set | Cortex before | Round 1 | Round 2 | Round 3 | Reference harness |
|---|---|---|---|---|---|
| Terminal-Bench pilot, 10 tasks × 3 (diagnosed) | 18/30 | | | 25/30 | 23/30 |
| Terminal-Bench held-out 1, 10 × 1 | 6/10 | 7/10 | | | 4/10 |
| Terminal-Bench held-out 2, 10 × 1 | 4/10 | | 5/10 | 5/10 | 5/10 |
| DeepSWE pilot (diagnosed) | 0/12 | | | 3/8 | 3/13 |
| DeepSWE held-out, 6 × 1 | 0/3 (3 lost to rate limits) | | 2/6 | | 1/6 |

Round 1: finish guard, check before the end, result clearing, command time, `fs_write` folders, detached background commands, provider retries. Round 2: plain view, the brief-reply question, changed files in the check, the test command. Round 3: the test watch. On one task read closely, the review of round 5 took an attempt from 86 to 138 of 146 hidden tests, still not a pass.

### 3.3 On the corrected meter

Solved of scored, one attempt a task unless ×n is said. "Reference" is the reference harness at the corrected meter's setting / at its own (`high`); it is compared at the better of the two.

| Set | Cortex before | Round 5 | Round 9 | Reference (meter) / (own) |
|---|---|---|---|---|
| Terminal-Bench pilot (diagnosed), 10 tasks | 8/10 | 27/30 (×3) | 9/10 | 17/29 (×3) / 25/29 (×3) |
| Terminal-Bench held-out 2, 10 tasks | 7/10 | 6/10 | 6/10 | 4/10 / 5/10 |
| Terminal-Bench fresh, 30 tasks | | 22/30 | not run | 14, 17, 15 of 29 / 17, 14 of 29 |
| DeepSWE pilot (diagnosed), 10 tasks | 11/30 (×3) | 8/10, and 5/10 run again | 6/10 | 5/11 / 6/10 |
| DeepSWE held-out, 6 tasks | 1/6 | 0/6 | 3/6 | 3/6 / 2/6 |
| DeepSWE fresh, 15 tasks | | 8/15 | not run | 9, 10 of 15 and 6 of 14 / 10, 9 of 15 |

Round 5 is rounds 1 to 3 plus the review, the wider retries and the one real use; round 9 adds the late clock and the announcements counted in a row. Rounds 6 to 8 tried the early clock and the cut of earlier thinking and were dropped (Decisions).

What the table says, and what it does not:

- **Terminal-Bench: ahead.** On the fresh sample, which no design decision saw, round 5 solved 22 of 30 against the reference harness's best of 17 of 29. On the pilot the reference harness at its own setting is level (25 of 29 against 27 of 30).
- **DeepSWE: level on the pilot and the held-out set, behind on the fresh sample at round 5** (8 of 15 against 10 of 15) at 2.4 times the cost a task ($1.08 against $0.45). That gap is what §3.4 worked on. The later rounds were not run on the fresh sample: the gateway's monthly quota ran out first (below).
- **Noise.** The same harness on the same ten DeepSWE tasks gave 8 of 10 and 5 of 10 on two days, and the reference harness 9, 10 and 6 on the fresh fifteen. A difference of two tasks in sixteen is inside that; only the cost figures, which move by a factor, and the two-attempt rows are firm.
- **With and without.** Leaving out the check before the end changed nothing measurable on the pilot sets (Terminal-Bench 9 of 10 with and without; DeepSWE 6 of 10 with and without, at $0.54 against $0.96 a task, one attempt). Leaving out the review: Terminal-Bench 8 of 9. The runs without the test watch and without the plain view were not made (the quota). So the gain of rounds 1 to 3 over the base harness is measured as a whole (§3.2) and not per support on the corrected meter.

### 3.4 Cost: where the tokens went, and what each change did

On the fresh DeepSWE sample a Cortex task (round 5) took 194 model calls, 21.1M input tokens of which 83 % cached, 141k output tokens, 42 minutes and $1.08; the reference harness 114 calls, 10.6M input (84 % cached, median 94 %), 104k output, 22 minutes and $0.45. Output is 6 % of Cortex's bill; the rest is input, half of it uncached. A late request's input is 60 % the model's earlier thinking, 21 % its tool calls, 16 % tool results and 2 % the system prompt and tool schemas (the reference harness: 45, 17, 35 and 1.5). Two causes account for the difference:

- **1.7 times the calls.** Beside the reference harness's runs of the same tasks (pilot and held-out, a task): 132 tool calls against 78, of which 44 looks at a file already seen against 18, 33 change calls against 17, 19 test runs against 14, 41 calls before the first change against 23.
- **Twice the cache misses** (one call in 6 to 7 against one in 12 to 14): 20 of 42 logged misses came straight after old tool results were cut (S18's fault); the rest is the gateway's own rate, the same for both.

Each change against round 9, DeepSWE pilot + held-out (16 tasks), same meter, all on 19 and 20 December at a machine load of 25 to 85 (no run timed out):

| Change | Solved | $ a task | $ a solved task | Calls | Cache hit | Kept |
|---|---|---|---|---|---|---|
| Round 9 | 9/16 | 0.81 | 1.44 | 138 | 85 % | |
| S18: only results count toward the cut | 8/16 | 0.52 | 1.04 | 112 | 94 % | yes |
| + S19: batched edits, read once (two attempts) | 21/32 | 0.52 | 0.79 | 98 | 93 % | yes |
| + S20 at 60 % (two attempts) | 18/32 | 0.29 | 0.52 | 97 | 87 % | as `--fold-at 60` |
| + S20 at 75 % | 11/16 | 0.37 | 0.54 | 91 | 88 % | yes, the default |
| + S19 and the review always arriving, no fold | 10/16 | 0.62 | 0.99 | 113 | 93 % | behind `--review` |
| S20 at 75 % with the review (cut by the quota) | 4/7 | 0.32 | 0.56 | 88 | 86 % | |
| S20 at 75 % without it (cut by the quota) | 5/9 | 0.25 | 0.50 | 74 | 86 % | |
| Reference harness (meter) | 8/17 | 0.26 | 0.56 | 69 | 93 % | |
| Reference harness (own setting) | 8/16 | 0.21 | 0.42 | 75 | 93 % | |

- S18 is free: the pass rate is inside the noise and a solved task costs 28 % less.
- S19 was measured as one round. The counts say which half did the work: edit calls fell from 33 to 17 a task (16.8 of the 17.5 carried a list) and reads of a file already read through the read tool from 7.3 to 3.2. The rules' wording was shortened afterwards to fit their length test; the shorter wording has not been measured.
- S20 takes the input of a task from 11.9M tokens to about 5M. Without it one long task swings the mean (round 11's two attempts: $0.67 and $0.85 a solved task); with it the tail is gone. Every pilot run at 60 % folded (19 folds in 10 runs, none failed); at 75 %, 4 of the first 7.
- With S18 to S20 a solved DeepSWE task costs what it costs the reference harness ($0.54 against $0.56 and $0.42), with 11 of 16 solved against 8 of 16 and 8 of 17, on tasks whose failures were read for the design. The fresh sample is the test that has not been made.

**What goes where.** Default: S18, S19, S20 at 75 %. A setting ("pensar mais / poupar"): the fold's mark, 60 % for the cheaper run; the review. Dropped: the cut of earlier thinking and the early clock (measured, harmful).

**Spend.** $283.91 on the meter for the whole package, $53 of it after the restart of 19 December. The owner's gateway plan ran out of its monthly allowance at 00:22 on 20 December; trials it interrupted are counted as lost to the machine, not as failures.



### 3.5 A second model: gpt-6-luna

The gateway's allowance for GLM-5.3-Flash ran out before the final harness reached the fresh samples, so they were run on another cheap model, gpt-6-luna, on its own meter: high reasoning effort for every harness (with no effort field it stopped after 16 and 31 calls on two trial tasks), prices of $0.10, $0.01 and $0.50 a million tokens taken from third-party listings, so the dollar columns are indicative. These numbers are not comparable with the GLM tables above. Two attempts a task, 20 December, machine load 30 to 65.

| Set (gpt-6-luna) | Harness | Solved | $ a task | $ a solved task | Calls | Cache hit |
|---|---|---|---|---|---|---|
| DeepSWE pilot + held-out, 16 tasks | Round 9 | 8/32 | 0.20 | 0.82 | 98 | 65 % |
| | Final (S18 to S20) | 9/32 | 0.04 | 0.14 | 63 | 97 % |
| | Final with `--review` | 8/32 | 0.03 | 0.12 | 46 | 96 % |
| | Reference harness | 5/31 | 0.01 | 0.07 | 32 | 96 % |
| DeepSWE fresh, 15 tasks | Final | 6/30 | 0.04 | 0.22 | 63 | 97 % |
| | Reference harness | 5/29 | 0.01 | 0.08 | 38 | 96 % |
| Terminal-Bench fresh, 30 tasks | Final | 23/59 | 0.01 | 0.04 | 24 | 95 % |
| | Reference harness | 22/53 | 0.01 | 0.02 | 19 | 94 % |
| Terminal-Bench pilot, 10 tasks | Final | 17/20 | under 0.01 | under 0.01 | 11 | 89 % |
| | Reference harness | 15/20 | under 0.01 | under 0.01 | 8 | 74 % |

- **The cost work carries over to a second model.** Round 9 keeps only 65 % of its input cached on this model (S18's fault) and costs five times the final harness a task, for the same tasks solved.
- **On the fresh samples the final harness and the reference harness are level** in tasks solved (DeepSWE 20 % against 17 %, Terminal-Bench 39 % against 42 %), and the reference harness is cheaper a solved task: it makes 38 calls and sends 0.6M input tokens a DeepSWE task where Cortex makes 63 and sends 2.7M. With this model runs last 5 to 15 minutes and the fold never has anything to fold.
- **The review stays off**: 8 of 32 with it, 9 of 32 without, as on GLM.
- **What this model does that GLM did not**: in 5 of 32 Cortex runs on the pilot and held-out tasks no hidden test passes, against 1 of 31 for the reference harness. The model explores for 40 to 55 tool calls, changes no file, writes that the feature is not implemented (usually naming the `main` branch the task mentions and the checkout lacks) and the run ends. A rule that sent such a run back to work when its summary's last line said `Status: not done`, twice at most, was built and measured: 8 of 32 against 9 of 32 without it. The runs sent back said "not done" again. It was dropped and is not in this change.

## 4. O agente como um programador: que ferramentas um programador usa e o que o agente ganhou com cada uma

The owner's idea: treat the agent as a developer, and give it what a developer relies on (the agent-computer interface; SWE-agent's lint-on-edit is the known example). It was weighed against the trajectories, not taken on faith: for each aid, what the logs show the weak model lost for lack of it.

**What the logs say** (34 base-harness runs, 1,341 tool steps, plus the pilot's `analyze.py` over 43 attempts of each harness):

- Half the steps are exploration, and almost all of it goes through the shell: 383 `grep`/`cat`/`sed` commands against 12 uses of the search tool and 172 of the read tool. The model already has, and uses, a developer's way to find a symbol.
- What it read was not what a developer sees. A file came as one JSON string with `\n`, `\t` and `\"` for its lines, tabs and quotes, after an echo of the command; about 18 % of all tool-result characters were wrapping. One run says it in its own words ("fs_read truncates oddly") and falls back to `cat`.
- Tests ran late or never: 98 test runs in 13 DeepSWE attempts against the reference harness's 200; two attempts with forty edits and none; four attempts one to four hidden tests short.
- Syntax errors met after an edit: none in 1,341 steps. Edits that failed: 20, all recovered at the next step. Layout discovery (`ls`, `find`, `tree`): 4 % of commands. Git: 26 commands, all correct.
- The harness that scores best gives the model four tools and a 230-token prompt (1,014 tokens in its first request; Cortex sends 3,071 with ten tools). More tools is not what separates them.

**The aids, ranked by what the agent gained** (measured where a run with and without exists, see §3; otherwise the expected gain from the counts above):

| # | A developer has | The agent got | Gain |
|---|---|---|---|
| 1 | The habit of running the tests, and a test runner one keystroke away | The project's test command in the prompt (found from its files); the count of file changes since the last test run, said as a fact every six changes, in the end check, and once when the summary comes untested; "read the tests first, run them after each change" in the rules | Not measured apart on the corrected meter (the run without it was not made). On the first meter round 3, which added it, took the Terminal-Bench pilot from the base's 18 to 25 of 30. Test runs a DeepSWE task: 19, against the reference harness's 14 |
| 2 | An editor that shows code as code, a terminal that shows output as output | The plain view: files as their lines, commands as exit code and output, searches as `path:line: text`, edits as the changed lines numbered; no JSON, no echo | About 18 % fewer tool-result characters, by count; the run without it was not made on the corrected meter |
| 3 | `git status` before saying "done" | The changed and new files listed in the end check | Part of the check (§3); not measured apart |
| 4 | A notebook beside the keyboard | One line of notes before each tool call (assistant text is never cut), and results cut in batches instead of one a step | Inferred: the run that read 75 files and wrote nothing is the case; no run without it |
| 6 | An editor's multi-cursor and find-and-replace | Several edits to a file in one call, all or none (S19) | Measured (§3.4): 16 fewer calls a task; with the read-once rule, a solved task from $1.04 to $0.79 and 21 of 32 against 8 of 16 |
| 7 | A memory that keeps the gist and drops the transcript | The fold (S20): the model chooses a break, says what to keep, and goes on from a note and its newest steps | Measured (§3.4): the same tasks solved at two thirds of the cost |
| 5 | A terminal that does not hang or lose output | 2 to 30 minutes for a command, the output's end kept on a timeout, background jobs that neither hold the call nor die with the run | Measured in round 1 with the rest (§3); 39 timeouts and 2 to 3 dead servers in the pilot |

**Not built, and why:**

| A developer has | Why not now | Later |
|---|---|---|
| Code intelligence (go to definition, references, outline; LSP) | The model finds symbols with `grep` in one step and the logs show no wrong file or missed definition; a language server per language is not in the task containers nor in the app, and the workspace has no parser dependency. High cost, no failure it would have fixed | A package of its own if a wrong-file failure ever shows; start with the outline (tree-sitter) only |
| Diagnostics on every edit (compiler, linter) | Zero syntax errors after an edit in 1,341 steps; the test run after a change (aid 1) catches what a linter would, and more | Cheap to add once a project's check command is known: run it on the changed file and return it with the edit |
| Repository map at the start | Layout discovery is 4 % of commands; the reference harness has none | With code intelligence, as one tool |
| Test results parsed into failures | Output already keeps its end, where the failures are; no run misread a test result | If long suites show the model missing a failure in the middle |
| Debugger, REPL | `run` with a script covers it, and the model writes probe scripts unprompted | — |
| Readable views of data (tables, JSON, images) | No failure traced to it in these code tasks | Belongs to the app's artifact views, not the turn loop |
| Documentation lookup | No evidence: the tasks' libraries are installed and the model reads their source | The app has web search; a container run has no network |

**Tool count and tokens.** Nothing here adds a tool or a schema: the plain view makes results shorter (about 18 % fewer characters), and the notes cost their text only when they fire (a reminder is about 60 tokens, the check about 250 plus the task). The first request stays at about 3,070 tokens against the reference harness's 1,014; cutting the code session's prompt and tool list towards that is left for a later package, since no failure was traced to it.

## 5. What still fails, and what is next

- **The fresh samples on GLM-5.3-Flash.** The final harness ran on them with gpt-6-luna only (§3.5), where it is level with the reference harness. The GLM run, where the fold has work to do, waits for that model's allowance.
- **A run that explores and then gives up** (§3.5): five of thirty-two with gpt-6-luna. Sending it back to work did not help; the reference harness's shorter prompt and four tools are the next thing to compare, since its runs with the same model do start editing.
- **Calls a task with a model that works in short runs**: 63 against 38 on DeepSWE. The savings of §3.4 were found on long runs; the short ones have not been read call by call.
- **The runs without one support** (test watch, plain view) on the corrected meter: `kit/ablate.sh` in the run folder has them ready.
- **Near misses.** Both harnesses lose DeepSWE tasks one to four hidden tests short (51 of 53, 13 of 14, 83 of 84). Neither the check nor the review closed them; a second, different reading of the task's edge cases is the next thing to try.
- **Thinking that runs away.** With no effort setting the model spends up to 36 thousand tokens thinking in one reply, and one reply once took a task's whole time. The gateway offers unbounded or almost none; a provider effort table, and a watchdog on a single call's time, belong to a later package.
- **Calls before the first change** (41 against the reference harness's 23) and after the last (12 against 6): the exploration and the closing tail are still longer. The first request is 3,070 tokens against 1,014; a shorter code prompt and tool list were not tried.
- **In the app.** The fold and the batched edit are in the shared loop and reach the app's code tasks as they are; the check before the end and the review are still headless only (R13.7).
