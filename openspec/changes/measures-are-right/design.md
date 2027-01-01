Read at `8f1ef7247`. Paths are relative to `src-tauri/src/chat` unless they name a crate.

## 1. Where time is measured today

| Where | What the clock covers | What is wrong |
|---|---|---|
| `turn/engine/runner.rs`, `guarded_call` | From after the `before_tool` hook to the end of the call | Includes the approval card (15 minutes, longer in a routine), the Decisor and the reviewer model |
| The same | Recorded after the call returns | Stop drops the call, so a stopped call has no record. A declined call is a failure of the tool |
| `toolkit/script_tools/calling.rs`, `call_at` | The run of a written tool, after its checks | Right by itself. A tool that calls a tool includes it, and both have a row, so a sum counts it twice |
| `turn/engine/runner.rs`, `ask_user` | Nothing | Questions are not recorded |
| `turn/engine/steps.rs`, `call_model` | `call_started` is set once, before the loop of attempts | Attempt 2 includes attempt 1 and the wait. After an outage of an hour, the hour is model time |
| The same | Recorded when the stream ends | A stopped call has no record |
| `steps/call.rs`, `price_and_trace` | A failed call | Tokens and cost are 0, though not known. A reply that broke off is charged to the chat and not here |
| `steps/aside.rs`, `ask_aside` | A question beside the chat | Right, but no record when it is stopped or takes too long |
| `turn/engine/compaction.rs` | Nothing | A summary is paid, can take 300 s and has no record |
| `integrations/api_server/asking.rs` | One request of another app | Right. No first piece, no cache tokens |
| `delegate`, `message_agent` | The whole work of the other agents | Includes their cards. Their own runs are not linked to this one, so a sum over runs counts the time twice |
| `cortex-traces`, `start_run` to `end_run` | The system's clock | Includes the time that the computer slept |
| `cortex-traces`, `run_detail` | No clock | Looks only among the newest 200 runs, and says that an older one does not exist |
| `shell/usage.ts`, footer, Settings, agent pages | No clock | The whole cost of each chat that was touched this month, also what it spent in other months |

## 2. Every wait, and how it counts

| Wait | Counts as |
|---|---|
| Approval card of a call (`tools/admit.rs`), with the fuller cards of skills, tools, capabilities and folders, which use the same gate | Waiting for you |
| The registry's own card (`cortex-tools`, `request_approval`) | Waiting for you |
| `ask_user` | Waiting for you; the call ran 0 ms |
| Sites that an agent's machine was refused (`tools/on_machine.rs`) | Waiting for you |
| The person holds the machine or paused the agent (`machines/control.rs`, `wait_turn`), and the pause in which the person can cancel an action (`review`) | Waiting for you |
| A card of a worker, or of an agent that got a message | Waiting for you, in its own call and in every call above it |
| Code packages | No wait: a refusal at once, as there are no cards yet |
| Decisor, reviewer model, making a card | Neither running nor waiting: the rest of the call's `millis`. In the request it is tool time |
| Backoff, long outage | Waiting for the service |
| Loading a local model, its queue | Model time, before the first piece |
| A lock or a start of a container or machine | Running: the tool cannot tell it from its work |
| A call that stands behind others of its step | Nothing: its clock starts when it is made |
| A code task in the queue for a slot | Nothing: its request has not begun |

## 3. The clock of a call (D1)

`fix/stopped-calls-say-what-is-known` adds `cortex_tools::progress`, a task-local that knows whether a call was let through, and wraps the registry's card in `waits`. The clock goes in that same type, not in a second one: when the call was let through, for how long at least one card was open, where it runs, the kind of its error, and the call above it. `waits` tells every call above. `message_agent` runs its turn on another task, so it hands the clock and the run over.

- `run_ms`: from being let through to the end, without the time in which a card was open.
- `wait_ms`: the time in which at least one card was open, in the call or below it. Two cards at once count once.
- While one worker waits and another works, the `delegate` call waits. This understates its work and never counts a moment twice.

`runner.rs` changes only in `guarded_call`: it opens the record before the call and closes it after. A record that is dropped unclosed is stored as stopped. `Runner::run_batch` is not touched.

A request needs no union of calls: its steps follow one another. `TurnSteps::run_batch` in `steps.rs` measures the whole batch.

## 4. The tables (D2)

New columns can all be null, and null means not known. `user_version` stays 1.

| Table | New columns |
|---|---|
| `runs` | `parent` (the run whose tool started it), `millis`, `model_ms`, `tool_ms`, `wait_ms`, `retry_ms` |
| `model_calls` | `wait_before_ms`, `first_ms`, `cache_read`, `cache_write`, `counted` (1: the service gave the tokens, 0: estimated from the bytes), `estimate` (cost at the careful price when nobody knows the price), `outcome` |
| `tool_calls` | `run_ms`, `wait_ms`, `outcome`, `kind`, `bytes`, `place`, `nested` |
| `day_totals` (new) | key `day`, `what` (run, model, tool, signal), `name`; then calls, failed, stopped, not run, the sums of the columns above and, for each sum, how many calls it is made of |
| Indexes | `tool_calls(run)`, `model_calls(run)` |

Closed lists:

- `outcome`: `ok`, `failed`, `stopped`, and for tools `not_run` (declined, refused by a rule or stopped before it was let through). A call that did not run is not a use and not a failure.
- `kind`, tools: `unavailable`, `refused`, `invalid`, `unreachable`, `failed`, from `ToolError`. Where the error is only text, null.
- `kind`, models (the `error` column of today): `busy`, `unreachable`, `broke_off`, `failed`. Old rows keep `transient`.
- `place`: `computer`, `isolated`, `machine`, only for tools that run commands or code, change files or use a screen. For a connection it is null, as its server may be anywhere.

`millis` of a tool call keeps its meaning, the whole time, so that both versions read it alike. Old rows have no `run_ms` and take no part in medians or averages. A command that ends with an exit code other than 0 is a call that worked, as today.

**Both directions.** A newer Cortex adds what is missing. An older one names its columns when it writes, so its rows have null in the new ones, and it reads what it knew. It neither folds nor deletes. Stopped calls and calls that did not run are stored with `ok = 1`, so that an older Cortex does not take them for failures. Tokens that are not known stay 0 in the old columns, which cannot be null, with `counted` null. Raising `user_version` would make an older Cortex keep its statistics in memory and budgets would miss them; raising the `activity` format would stop it from opening the folder at all.

## 5. The numbers (D3)

| Number | Definition |
|---|---|
| Time of a request | `millis`, by the monotonic clock. Linux and macOS leave sleep out of it, Windows does not |
| Model | Sum of its attempts, each from sending to its end |
| Waiting for the service | Sum of `wait_before_ms` |
| Waiting for you | Sum of the batches' `wait_ms` |
| Tools | Time of the batches without `wait_ms`, checks included. The work of other agents is here |
| Other | What is left: preparing, saving, hooks |
| Where the time went, in a period | The five above over the requests without a `parent` |
| Tokens and cost, in a period | Sum over `model_calls`, each row once, workers included. Cache tokens are part of the input tokens |
| Median, 95th percentile | Nearest rank of `run_ms` over calls that ended `ok` or `failed`. The 95th only with 20 calls or more |
| Slowest | The largest `run_ms` |
| Until it began | `first_ms`: from sending to the first piece, thinking included. Null where the answer does not stream |
| Failures | `failed` over `ok` and `failed` |
| Size | Bytes of the text that the model gets, before the hooks' notes. Pictures are not counted |

`usage_stats` gives the 20 most used tools with calls, failures, average, median and 95th, and says how many more there are. `failure_summary` adds the kinds. `get_run` finds any run.

## 6. What stays (D4)

Detail stays 35 days. A whole UTC day that is older becomes `day_totals` and leaves, both in one transaction, one day at a time. Totals stay 366 days. A day keeps 200 tools and 50 models by use; the others join as `(other)`.

| Who reads | How far back | After the change |
|---|---|---|
| Budgets (`agent_cost`, `agent_cost_outside_chats`) | The calendar month, 31 days | Detail |
| Lifecycle (`tool_stat`) | 14 days | Detail; calls that did not run or were stopped are left out |
| Disuse and score (`artifacts`) | Always | Not touched |
| Weekly review | 7 days | Detail |
| `usage_stats`, `failure_summary` | 365 days | Detail and totals. Beyond 35 days whole days, and no median, which totals cannot give |
| `query_traces` | 365 days | 35 days, and its description says so |
| Ratings | 365 days | Rows stay 366 days |
| `loop_nudges` of a benchmark | Its own run | Detail |

The pass runs at start, on the thread of the daily backup, and once a day from the scheduler, outside its optional part. It never runs in a turn. It holds the connection for one day's rows at a time.

## 7. What is private (D5)

- **Chat deleted for good, or a temporary chat that is gone:** `conversation` becomes `(gone)` in `runs` and `signals`, and `(gone)` with a random part in `feedback`, whose key must be unique. `run_artifacts` of its runs go, as they name memories and pages. A skill's or tool's `provenance` becomes `assistant`. Times, tokens, cost, model, agent and tools stay, so totals and budgets stay right. An empty `conversation` would be wrong: it means another app's request, and budgets would add it twice.
- It happens at once on "Delete for good", and in the daily pass for every id that is neither a chat nor in the trash. So the trash, sync and a crash need no code of their own. In the trash the id stays, as the chat can come back.
- **Temporary and confidential chats, at the end of each request:** the names of connections' tools become `mcp` or `api`. A confidential chat otherwise counts like any other.
- **Names.** Built-in tools have fixed names. `mcp-…` and `api-…` carry the connection's name, and `script__…` the one that the assistant or the person gave. They are stored as today, since a list without them helps nobody. When the connection or the tool is removed, the daily pass makes them `mcp`, `api` or `script`. Written tools keep their name in every kind of chat, as the lifecycle needs it and `artifacts` has it already.
- **Words of ratings.** `feedback.reason` holds what the person wrote, with encryption off. Nothing outside tests reads it. See decision 5.
- The approval rules and the sandbox do not change. No tool can write here.

## 8. What it costs (D6)

Measured on 2027-01-01 with SQLite 3.54.1 from Python, on btrfs, 1-minute load 4.7, invented data. Not yet in the app.

| One tool call | Median ms, three runs | 95th |
|---|---|---|
| Today: 4 writes, each waits for the disk | 8.6 / 8.7 / 8.6 | 12.0–12.6 |
| One transaction that waits for the disk | 2.5 / 2.5 / 2.7 | 3.7–4.7 |
| One transaction, `synchronous=NORMAL` | 0.03 / 0.03 / 0.10 | 0.04–0.12 |

The last one is proposed. The slowest single write was 8 to 15 ms, when SQLite empties its log. A power cut can lose the last rows, never damage the file.

| 35 days of 60 requests, 8 model and 15 tool calls each | |
|---|---|
| Runs and calls | 5.9 MB |
| With `run_artifacts`, at 100 rows a request | 43.7 MB; with the two indexes 45.9 MB |
| 366 days of totals, 50 names a day | 1.6 MB |
| List of 200 runs, without and with the index | 395 ms, 1 ms |
| Median and 95th by tool, 30 days | 33 ms |
| One day leaves | 35 ms |

`perf_baseline` keeps its profile in the system's temporary folder, which is memory here, so it does not see the disk. O1 runs it before and after both there and with `TMPDIR` on the disk.

## 9. The page (D7)

It takes the place of the dialog, and opens from "This month" in the sidebar's menu, "See details" in Settings and the command palette. It is not in the navigation. Activity is about what needs the person, and Settings about choices.

```
Performance                                        [ 7 days | 30 days ]
Measured on this computer. Nothing is sent.

Where the time went                     4 h 12 min in 312 requests
[ model ########## | tools ###### | waiting for you ### | service # | other # ]
  The model 2 h 5 min · Tools 1 h 10 min · Waiting for you 41 min · …

Cost  $4.20 · 18 replies without a known price

Tools           Used   Usually   Slowest   Failed
Ran a command    420     1.2 s    48.0 s       12
  … 10 rows, then "Show all"

Models          Replies   Tokens   From cache   Cost   Until it began
Agents          Requests  Cost
What failed     Searched the web · could not be reached · 7 times

Requests        Today 15:40 · chat title · 1 min 12 s · 9 steps     >
  (open) 15:40:02  The model        4.1 s, began after 0.9 s
         15:40:06  Ran a command    1.2 s, waited for you 35 s
```

- "Usually" is the median. The 95th percentile, sizes, places and stored names show with advanced options.
- Tools have the names of `tool-labels.ts`. The title of a chat is read from the chat, never from the database; a chat that is gone reads "A deleted chat", a confidential one "A confidential chat".
- Each part of the bar has its words and its time under it, so colour is not the only sign. Tables become cards in a narrow window. Rows are buttons, the period is `segmented`.
- States: loading; nothing yet ("Send a message, and its times show here"); numbers that cannot be read, with "Try again"; days from before this version, which have no split, said in one line.
- It says that requests answered by an external coding agent are not measured.

**One number.** The footer, Settings, the menu and the agents' pages take the month from the same Rust function as the page. What a chat spent in an earlier month no longer counts in this one. Budgets keep their rule, the larger of both sums.

## 10. Size, in lines without tests

| Branch | Expected | Estimate | Parts |
|---|---|---|---|
| O1 | 350 | 650 | clock 90, record and tables 170, numbers 130, what stays and goes 150, engine 110 |
| O2 | 400 | 560, and about 90 leave | commands 120, page 320, styles 80, the other places 40 |

O1 is more than expected. I would make two of it: O1a, the right numbers (about 400), and O1b, what stays and what goes (about 250). If it must be smaller, I would cut first place, size and kind of error for tools (about 60), then the totals by day: detail for 35 days and nothing after (about 100), with `usage_stats` limited to 35 days. In O2 I would cut first the request step by step (about 110).

## 11. Risks

- The other branch changes `progress.rs` and `admit.rs` and is not committed. If it goes in later or changes, O1 waits or carries its own clock.
- A wait that nobody marked counts as running. Each place of section 2 has a test; a new one can be forgotten.
- Failures go down, as declined calls leave them. The weekly review sees fewer.
- The month's cost in the sidebar changes on the day of the update.
- On Windows a request during sleep looks long.
- Titles, follow-up questions, chat cards and the Decisor ask models outside a request. They have no record today and get none, so the cost is lower than the bill. The page says "in your requests".
- Writes do not wait for the disk: a power cut can lose the last costs of an agent with a budget.

Found on the way, by reading and not reproduced: `open_conversation` marks a worker's chat as temporary through `owner_chat`, which gives the parent. After a `delegate`, the activity log would treat the parent chat as temporary and leave its words out. Not part of this change.

## 12. Decisions for the orchestrator

1. O1 as O1a and O1b, or one branch with cuts? I propose two.
2. Does `fix/stopped-calls-say-what-is-known` go in first, so that there is one `progress.rs`? I propose yes.
3. Calls that were declined or refused are not failures of the tool. Agreed?
4. Names of connections' tools stay until the connection is removed, except from temporary and confidential chats. Or never the name?
5. Stop storing the words of ratings here and clear the old ones? I propose yes; the chat keeps them. Six tests read them back and would have to change, which I do not do without your word.
6. `synchronous=NORMAL` for the whole file, budgets included? I propose yes.
7. The page replaces the dialog, and the footer, Settings and agents' pages change to its sum. Agreed?
8. The zip of a month: about 130 lines more with its dialog and translations; `zip` is already a dependency. I propose it apart, after O2.
9. Additive columns with `user_version` 1, or a new version that an older Cortex does not use? I propose the first.
