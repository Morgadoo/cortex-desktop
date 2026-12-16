# Tasks: code-pillar-e2e

## 1. Journeys run again

- [x] 1.1 New `e2e/user-journeys/common.py`: `connect`, `skip_welcome` ("Skip setup"), `wait_for`, `screenshot` of the virtual display (design D1)
- [x] 1.2 `perf.py`, `checklist.py`, `multitask.py`, `adapt.py` start through `connect()` and capture through `screenshot()`
- [x] 1.3 `run.sh`: X11 and no Wayland, no DMA-BUF renderer, English interface, `CORTEX_DRIVER_PORT`, summary emptied per run (design D2)
- [x] 1.4 Run `perf`, and the model-free parts of `checklist` and `multitask`, on this branch; record the results

## 2. The Code journey

- [x] 2.1 New `code_fixture.py`: repository, bare remote, git identity, fake `gh`, the repository approved for Code (design D3)
- [x] 2.2 New `code.py` with the `model` and `offline` variants (design D4); `run.sh code` and `run.sh code-offline`
- [x] 2.3 README: the two journeys, the providers file for a small model through an OpenAI-compatible gateway, the port

## 3. Bugs found

- [x] 3.1 Toasts readable under the glass material; `theme/glass.test.ts` (design D5)
- [x] 3.2 One card per call: `CallContext::confirmed`, used by `turn::tools::execute`; registry test that a confirmed call does not ask again unless it hides text
- [x] 3.3 "Edits on its own" settles the registry's policy for file changes (`mode_approves`); test

## 4. Results and checks

- [x] 4.1 `run.sh code-offline` passes
- [x] 4.2 `run.sh code` passes with claude-haiku-5-5
- [x] 4.3 Record the runs in design.md "Results"
- [x] 4.4 The checks of CONTRIBUTING.md "Before you push", and `bash scripts/openspec.sh validate code-pillar-e2e --strict`
