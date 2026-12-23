## Why

The user journeys show that the screens of one feature work. Nothing checks what a person relies on from one day to the next: that Private still holds after closing Cortex, that a file stays with its chat, that a reminder missed while it was closed still arrives, that what it was told is used and what was deleted is not. A regression there shows no error and reaches the person unnoticed.

Roadmap phase: R13 (package R13.2 `eval-suite-everyday`), from the 19/12 plan review and `docs/roadmap-agentes.md` §3.0.

## What Changes

- Sixteen everyday cases that drive the real app against the simulated model service and judge the saved state (chat files, lists, records, files on disk, what was sent to the model), never the reply's words.
- A runner, `e2e/user-journeys/suite.sh`, that runs three independent parts side by side, each with its own profile, port and display, reusing `run.sh` and `common.py`.
- One `report.json` per case, with the fields R13.1a defines for a headless run.
- A CI step beside the user journeys.
- A place for the cases about the Automatic mode, which wait for R13.8b.

## Out of scope

- The cases about the Automatic mode (R13.8b).
- The sample with a real local model (a pending task with the command).
- Summarising a folder chosen in the system's dialog, a weather widget (needs a real network service) and a request to install an extension.
- The user-written model suites of `chat/automation/evals.rs`, which grade a model's answers and are unchanged.
- macOS and Windows (owner decision of 22/12: Linux only).
