# Tasks: machine-take-control

## 1. Rules (pure)

- [x] 1.1 `cortex-machines/src/policy.rs`: `Control`, `Change`, `next`, `forwards_input`, `agent_may_act`, `acting`, `review_pause`, timing constants (D1)
- [x] 1.2 `rfb.rs`: `Filter` with a control mode, `Fed.input`, `release()` (D2)
- [x] 1.3 Tests: every transition; idle agents are not paused by input or Esc; input forwarded only in control mode; clipboard and power dropped in every mode; release after give back; R6.5's view-only tests unchanged in meaning

## 2. The backend

- [x] 2.1 `machines/control.rs`: `Controls` in `Machines`, events, `forward_to`, wait, countdown, cancel, `pause_acting` (D3)
- [x] 2.2 `stream.rs`: per-message state, `PersonInput`, release on leaving control, `StreamEnded`; life cycle applies `MachineStopped`
- [x] 2.3 `screen.rs`: wait, mark, countdown, the model's lines (D4); `ComputerSettings.reviewPause`
- [x] 2.4 Commands `chat_agent_machine_control`, `chat_agent_machines_pause`; regenerate commands and types
- [x] 2.5 Tests: the bridge forwards input only in control mode and releases on give back; a click in agent mode pauses; the agent waits while the person holds the machine and is told; a resumed pause runs; the countdown can be cancelled and runs when not; Esc pause affects only acting agents

## 3. The window

- [x] 3.1 `agent-screen.ts`: control bar, marks, countdown overlay; noVNC input handed to the bridge (D5)
- [x] 3.2 `machine-control.ts`: Esc twice (`escTwice`, tested), countdown bar; started with the app
- [x] 3.3 Advanced setting "Pause before irreversible actions" in Computer use
- [x] 3.4 Strings in five languages; CSS on tokens

## 4. Real run

- [x] 4.1 On host Podman, own Xvfb, fresh HOME: take control and type into Chromium in the machine; give back and let the agent continue; the countdown before a submit; screenshots; remove test containers and volumes by name; log host changes

## 5. Review and checks

- [x] 5.1 Security review of the diff; record it in design.md
- [x] 5.2 Audit of take, give back, pause and resume through `chat/storage/audit` (R6.11), from `control::forward_to`
- [x] 5.3 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate machine-take-control --strict`
