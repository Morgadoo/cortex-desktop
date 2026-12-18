# Tasks: live-runs-registry

## 1. Plan

- [x] 1.1 Proposal, design, spec and tasks; `openspec validate live-runs-registry --strict`

## 2. Store (cortex-store)

- [ ] 2.1 `at_rest::seal_line`/`open_line`; the folder conversion skips `chat/live-runs` (D3)
- [ ] 2.2 `Format::LiveRuns` (`liveRuns`, 1) in `data_folder.rs`; `docs/data-formats.md` row (D2)
- [ ] 2.3 `store::purge_temporary` takes the conversations to keep (D5)

## 3. Registry (R6.24)

- [ ] 3.1 `automation/live_runs/mod.rs`: format, paths, read, stale detection, interrupted end, 24 h clean-up, live conversations (D2, D4)
- [ ] 3.2 `recorder.rs`: `Recorder` (atomic `run.json`, heartbeat, events joined every 200 ms, 20 MB cap, Unix modes) and `RecordingHost` (D3, D6)
- [ ] 3.3 Writers: window turns and routines (`run.json`), `-p` and the terminal chat (`events.jsonl`), `--no-record`/`CORTEX_NO_RECORD`; `--help` line (D6)
- [ ] 3.4 `commands.rs::setup`: purge keeps live runs' conversations; clean-up at start (D5)
- [ ] 3.5 Tests: two processes on one folder (a child process writes, this one reads), incomplete last line ignored, heartbeat and stale detection, reused PID, encryption round trip, locked folder records nothing, the purge fix

## 4. View (R6.25)

- [ ] 4.1 `watch.rs`: the poller (1 s / 5 s), `run:<id>` events with replay, `chat://live-runs`, closing events, hourly clean-up; commands `chat_live_runs`, `chat_live_run_events` (D7)
- [ ] 4.2 `state.liveRuns`, `shell/main.ts`: list and `run:` events without notifications (D8)
- [ ] 4.3 `activity-model.ts`: outside runs in Working and Ended, sources `terminal`/`external`, interrupted; Hoje and the Agents count follow (D8)
- [ ] 4.4 `chat/run-view.ts`: the read-only run, with `LiveTurnView` (D8)
- [ ] 4.5 Setting "Show runs started outside the app" (schema, prefs, Settings → Agents)
- [ ] 4.6 Tests: `activity-model.test.ts` for outside runs; strings in pt (tu), es, fr, de, ar
- [ ] 4.7 User journey `live-runs` with the test model: `-p` started beside the open app appears live in Working, opens read-only, and finishes; screenshots

## 5. Verify

- [ ] 5.1 Docs: `docs/execucoes-partilhadas.md` (API note for `feat/harness-bench`), plan rows
- [ ] 5.2 CONTRIBUTING "Before you push", `check-network`, `measure-plan --check`, `generate-types.sh --check` (LC_ALL=C), `generate-commands.py --check`, `openspec validate live-runs-registry --strict`, files at most 800 lines
