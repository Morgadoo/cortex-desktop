## Context

The full design is `docs/execucoes-partilhadas.md` (§2 the registry, §4 the experience, §6 packages R6.24 and R6.25). This document records how the code follows it and the decisions taken while writing it.

Every executor already runs its turns through a `Host` (`turn/host.rs`): the window (`TauriHost`, also routines), `-p` (`HeadlessHost`), the terminal chat (`TerminalHost`). Workers (sub-agents) run inside their parent's turn on a host that forwards their progress to the parent as `ChatEvent::Subagent`. Command-line modes run in `app::before_any_window`, after the at-rest key is unlocked, so they seal and open with the same key as the app.

## Goals / Non-Goals

**Goals:** runs started outside the window are seen live in the app, even when the app opens after they started; a run never depends on the app; no network, no ports, no new dependency; the app no longer deletes a running `-p`'s conversation.

**Non-Goals:** control from the app (R13.13), external agents, evals as runs, runs on other computers.

## Decisions

### D1. Layers and modules

`chat/automation/live_runs/` (layer `turn`/`automation`):

- `mod.rs`: the format (`RunRecord`, `Kind`, `Origin`, `State`, `EventLine`), paths, reading a folder, stale detection, clean-up and the set of live conversations.
- `recorder.rs`: `Recorder` (creates the folder, writes `run.json` atomically, heartbeats, appends events with text joined every 200 ms and a 20 MB cap, finishes) and `RecordingHost<H: Host>`, the decorator that feeds a recorder from `emit`.
- `watch.rs`: the app's poller and the two reads its commands use.

`cli/` (`commands` layer) and `turn/engine.rs` call it; `commands.rs` calls the clean-up and the purge fix. The at-rest line functions are in `cortex-store` (bottom). `scripts/check-layers.py` stays clean.

### D2. Format `liveRuns` version 1

`run.json` follows §2.2 of the design: `formatVersion`, `id` (UUID v7), `kind`, `origin`, `tool`, `title`, `model`, `workspace`, `conversationId`, `state`, `step`, `waiting`, `cost {usd, known}`, `tokens`, `startedAt`, `heartbeatAt`, `endedAt`, `pid`, `pidStartedAt`, `transcript`, `control`. `control` is always `false` in this change: nothing reads `control.jsonl`, and the file is not created. `events.jsonl` lines are `{"v":1,"seq":n,"at":"…","event":<ChatEvent>}`. Unknown fields are ignored and a line of another `v` is skipped, as for page reads.

### D3. One writer per file; sealing per line

The executor is the only writer of its folder while it lives. `run.json` is written to `run.json.tmp` and renamed. Each event line is one `write` in append mode; the reader keeps its byte offset and ignores a last line with no newline until the next poll.

With encryption on, a line is `base64(seal(json))` with the same `MAGIC` and key (`at_rest::seal_line`, `open_line`); off, it is plain JSON. A line is opened by its first character (`{` plain, else sealed), so a run that spans a switch reads whole. The folder conversion (turning encryption on or off) skips `chat/live-runs/`: whole-file sealing would break the per-line format, and the content is short-lived. Locked (the keychain gave no key): `seal_for` refuses, the recorder prints one line on stderr and the run goes on unrecorded.

On Unix the run's folder is `0700` and its files `0600`. On Windows and macOS the data folder already belongs to the person's profile.

### D4. Heartbeat, stale runs, clean-up

The recorder rewrites `run.json` every 5 s with `heartbeatAt`, on a task of the async runtime the run already uses (the app's, or the CLI's `block_on`). A reader judges a run that says it is running:

- **Gone:** on Linux, `/proc/<pid>` is missing or its start time differs from `pidStartedAt` (a reused PID); on macOS and other Unix, `kill(pid, 0)` fails; on Windows no PID check is made.
- **Silent:** its heartbeat is older than 60 s (every platform; covers Windows, a frozen process and a PID check that cannot answer).

Either way the run is **Interrupted**: the app writes `state: "failed"`, `endedAt` and `interrupted: true` for it, and never kills anything. A heartbeat older than 20 s but younger than 60 s is shown as "No signal for 20 s" by the view. The app deletes folders of runs that ended more than 24 hours ago (the design's "N days" is one day; a constant, not a setting: the durable record is the conversation, report or export, so nobody needs to tune it), at start and every hour, and never touches a live one.

### D5. The startup fix

`store::purge_temporary(dir, keep)` takes the conversations to keep. `commands.rs::setup` passes `live_runs::live_conversations(dir)`: conversations of runs that are not finished and whose heartbeat is fresh (under 60 s). A crashed `-p`'s conversation is still purged.

### D6. Who writes

| Executor | `kind` | `origin` | Files |
|---|---|---|---|
| A window turn (`engine::run_turn`) | `chat` (`code` with a workdir) | `app` | `run.json` |
| A routine (`engine::scheduled`) | `routine` | `routine` | `run.json` |
| `-p` | `headless` | `terminal` | `run.json`, `events.jsonl` (dropped at the end; the summary stays 24 h) |
| `chat` in the terminal | `chat` | `terminal` | `run.json`, `events.jsonl`, one run per turn |
| Workers | — | — | their parent's `subagent` events |
| `-p --code` (branch `feat/harness-bench`) | `code` | `terminal` | through the API below, once merged |

The window's own runs write no events: the window already has them in memory (`ChatState::replay`); writing them is R13.17's job. They are in the registry so other processes (and the purge fix) know they run, and the app skips runs of its own process when it lists outside runs.

**API for the headless code mode.** `Recorder::start(config_dir, Start { kind, origin, title, model, conversation, workspace, events })` returns `None` when recording is off or the folder is locked; `RecordingHost::new(host, recorder)` wraps any host; `recorder.finish(State)` ends it. `--no-record`/`CORTEX_NO_RECORD=1` are read by `live_runs::recording_wanted(args)`. The branch adds four lines in `headless_code.rs`; the note is in `docs/execucoes-partilhadas.md` §2.1.

### D7. The app's poller

A task started in `commands.rs::setup` lists `chat/live-runs/` every 1 s while any outside run is live, else every 5 s (one `read_dir` and each small `run.json`; reading only on a changed modification time saved little and missed same-second writes, so it reads them all). For each outside run it reads `events.jsonl` from its offset, renames each event's conversation to `run:<id>`, emits it on `chat://event`. When the list changes it emits `chat://live-runs`. When a run ends with no `done`/`error` event read (a `-p` drops its events at the end, or the run was interrupted), the poller emits the closing event itself. Commands: `chat_live_runs` (the list) and `chat_live_run_events(id)` (what the run streamed so far, from the file, for a window that opens mid-run).

The `notify` crate is not used (design §2.4): polling one small folder costs one `read_dir` per second.

### D8. The view

- `state.liveRuns` holds the list; `shell/main.ts` keeps it from `chat://live-runs` and folds `run:` events into `state.live` like any turn, without notifications, unread marks or conversation reloads.
- `activity-model.ts` takes `liveRuns`: a live one is a **Working** row, an ended one an **Ended** row (in the last 24 h, as the registry keeps them), an interrupted one an Ended row with "Interrupted". `RowSource` gains `terminal` and `external`; a routine's run from another process shows as `scheduled`. The row's place says "In the terminal" and the model is the run's.
- Hoje's Working section and the Activity entry's quiet count (beside Agents, when nothing needs the person) use the same rows. The design's separate "A correr agora" strip on Hoje is the existing Working section (R6.18 already puts it there): one idea, one place. Working shows only in advanced mode; a run started outside the window brings it in simple mode too, since nothing else in the window says it runs.
- Opening a row opens `{ kind: 'run', id }`: `chat/run-view.ts` shows a header (title, origin, model, state, elapsed, "Read only") and the run's stream through `LiveTurnView`, the renderer the chat uses. No composer, no buttons: control is R13.13.
- **Setting:** "Show runs started outside the app" (`cortex.showOutsideRuns`, advanced, on). Off, the window ignores the list; the registry is still written, because other readers (the purge fix) need it.

### D9. Approval and sandbox

Nothing here runs a command, reads a file outside the data folder or lets a model act. The view is read-only. No new network call: `scripts/check-network.py` is unchanged. A confidential chat's run records no title.

## Risks / Trade-offs

- **Clock skew** between processes on one computer is nil; on a synced folder it is not, which is why other machines are out of scope.
- **A long `-p` in a slow disk:** appends are small and joined every 200 ms; the 20 MB cap stops text pieces, not steps.
- **Two app versions at once** cannot happen (single instance); two CLI runs each own their folder.

## Migration Plan

None: a new format at version 1, before v1.
