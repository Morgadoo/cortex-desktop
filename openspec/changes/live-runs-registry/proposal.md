## Why

Roadmap phase **R6 (Agentes)**, packages R6.24 `live-runs-registry` and R6.25 `live-runs-view` of `docs/plano-de-implementacao.md`, from the design `docs/execucoes-partilhadas.md` (§2 and §6; owner's request of 18/12). The two packages ship as one change because the view is the registry's only reader.

Today only the window knows what is running: `ChatState` lives in the app's process. `cortex-desktop -p` and `cortex-desktop chat` run in processes of their own and leave nothing the app can see while they run. Worse, the app deletes every temporary conversation when it starts (`store::purge_temporary`), which includes the conversation of a `-p` that is still running: the run then ends with no answer (§1.4).

## What Changes

- **A registry of runs on disk** (R6.24): every run writes `chat/live-runs/<id>/run.json` (written whole, atomically, with a heartbeat every 5 s). Runs started outside the window (`-p`, the terminal chat) also write `events.jsonl`, an append-only list of the same `ChatEvent`s the window draws; workers (sub-agents) appear there as the `subagent` events of their parent run. Turns of the window and routines write `run.json` only. `control.jsonl` is reserved in the format but not created: control from the app is R13.13.
- **One writer per file**, no locks. With encryption at rest on, `run.json` is sealed whole and every line of `events.jsonl` is sealed on its own (`at_rest::seal_line`). A locked data folder records nothing and the run goes on.
- **A new format `liveRuns` at version 1** in `data-format.json` and `docs/data-formats.md`.
- **`--no-record`** (and `CORTEX_NO_RECORD=1`) on `-p` and `chat`; a finished `-p` keeps only a short `run.json` summary (title cut to 60 characters) and drops its events.
- **The bug fix:** at start the app keeps a temporary conversation whose live run has a fresh heartbeat.
- **Stale runs:** a run whose process is gone (or whose heartbeat is older than 60 s) is shown as "Interrompida" ("Interrupted"); its end is written for it. Finished runs are deleted after 24 hours, at start and every hour.
- **The view** (R6.25): the app polls `chat/live-runs/` every second while something runs and every 5 s otherwise, replays new events on `chat://event` as conversation `run:<id>`, and sends the list on `chat://live-runs`. Outside runs join the Activity list (Working, Ended in the last 24 h) and Hoje's Working section with an origin icon and label ("In the terminal", "Routine", "In the app"); the Agents pillar's badge counts them. Opening one shows its live stream, read-only, with the existing transcript renderer.
- **A setting**, "Show runs started outside the app", advanced, on by default (Settings → Agents).
- **An API for the headless code mode** (`-p --code`, on the unmerged branch `feat/harness-bench`): `live_runs::Recorder` and `RecordingHost` take a kind, an origin and a workspace, so that branch registers its runs with a few lines once merged.

## Out of scope

- Control from the app (stop, steer, approve; `control.jsonl`): R13.13, after v1, with a security review.
- Handing a terminal run over to the app (R13.14), external agents (Claude Code hooks, transcript readers; R13.15, R13.16), `attach` (R13.17), ACP in the terminal (R13.18).
- Evals registering their cases (`kind: "eval"`): the design lists it; it waits for the `harness-bench` merge, which reworks the eval runner.
- A `run.json` from another computer (a synced folder): only the heartbeat would count there; machine identity is not recorded yet.

## Capabilities

### New Capabilities

- `agents/live-runs`: the registry of runs on disk, its format, heartbeat, stale detection and clean-up, the startup fix, and the read-only view of outside runs in the Activity list.

### Modified Capabilities

None.

## Impact

- `src-tauri/crates/cortex-store/src/at_rest.rs` (`seal_line`, `open_line`; the conversion skips `chat/live-runs`), `data_folder.rs` (`Format::LiveRuns`), `store.rs` (`purge_temporary` keeps live runs' conversations).
- New `src-tauri/src/chat/automation/live_runs/` (format, recorder, reader, app watcher); `turn/engine.rs`, `turn/engine/scheduled.rs`, `cli/headless.rs`, `cli/terminal_chat.rs`, `commands.rs`, `commands/conversations_commands.rs`, `base/events.rs`, `settings/schema.rs`.
- Webview: `core/state.ts`, `shell/main.ts`, `pages/activity-model.ts`, `pages/activity.ts`, `pages/today*.ts`, a read-only run view `chat/run-view.ts`, `settings/permissions.ts`, `core/prefs.ts`; strings in five languages.
- `docs/data-formats.md`, `docs/execucoes-partilhadas.md` (the API note), a user journey `e2e/user-journeys/live_runs.py`.
- A new data format at version 1, before v1: no migration.
