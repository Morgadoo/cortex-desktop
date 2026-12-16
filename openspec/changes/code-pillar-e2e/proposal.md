# Proposal: code-pillar-e2e

## Why

Roadmap phase **R3 (Código)**, package R3.12, the last of the phase. Source: report 02 §5.4 phase 3 and the R3 "Feito quando" list of docs/plano-de-implementacao.md: "Três tarefas correm em paralelo no mesmo repositório sem cruzarem ficheiros (jornada e2e)", the board's columns, and a task going from PR to merge and cleanup. R3.1 to R3.11 each tested their own part; nothing yet drives the whole pillar in the real app the way a user does.

The existing user journeys (`e2e/user-journeys/`) also stopped working: they predate the first-run welcome (R2.9), which now opens over an empty profile and blocks every step, and `run.sh` let the app open on the user's own Wayland desktop instead of the virtual display.

## What Changes

- **A shared journey module** (`e2e/user-journeys/common.py`): start the app through tauri-driver on a chosen port, close the welcome with "Saltar configuração" as a user would, wait on page state, and capture the virtual display (WebKitWebDriver's own capture comes back black on some pages). `perf`, `checklist`, `multitask` and `adapt` use it.
- **`run.sh` fixes**: X11 on the virtual display even inside a Wayland session, no DMA-BUF renderer, the English interface the journeys read, a driver port of the caller's choice (`CORTEX_DRIVER_PORT`), and a summary that holds only this run's results.
- **A new journey, `code`**, and its no-model variant **`code-offline`**: a throwaway repository with a bare remote on disk and a fake `gh` on PATH (no network); advanced options on so Código shows; three tasks created in parallel, each in its own worktree; their statuses in the sidebar and on the board; approving commands; a restore point made and gone back to; the Alterações reviewed, a PR opened, merged and cleaned up; another task archived. Screenshots per step and a pass/FAIL summary. Model steps wait on state. With a model, each task asks to run a command, so all three wait in "Precisa de ti" at once.
- **App bugs the journey found, fixed with tests**:
  - Every toast was pale text on a pale background under the glass material (the default).
  - In a mode that asks before commands, one command could ask twice (the chat's card, then the untrusted-content gate's card for the same call): the second card looked like the first one staying up after Continuar, while the task showed as working. This is the known `sleep 110` report.
  - "Edita sozinho" asked before every file edit: the registry's default policy asked because the mode's own approval never reached it.

## Capabilities

### New Capabilities

- `code/journey`: the Code pillar's end-to-end user journey and its no-model variant.

### Modified Capabilities

- `code/approvals`: one card per call; "Edita sozinho" changes files without a card.
- `ui/accessibility`: toasts are readable in every material.

## Impact

- `e2e/user-journeys/` (new `common.py`, `code.py`, `code_fixture.py`; `run.sh`, README and the four journeys updated).
- `webview/static/styles/glass.css` and a stylesheet test.
- `src-tauri/crates/cortex-tools/src/registry.rs`, `registry/dispatch.rs` (`CallContext::confirmed`); `src-tauri/src/chat/turn/tools.rs`.
- No new user-facing string, setting or stored format.

## Out of scope

- Running the journeys in CI: they need a virtual display, WebKitWebDriver, tauri-driver and, for most, a model and its key. They stay a command a person runs (design D6).
- A test Secret Service for the journeys: none of them saves an artifact or reads the at-rest key.
- External agents (R3.10) in the journey: every task is run by Cortex with a small model.
- macOS and Windows: tauri-driver's WebDriver for WKWebView does not exist, and the journeys run on Linux only, as before.
