## Why

The plan's package **V1.1** (section "Versão pessoal 1" of `docs/plano-de-implementacao.md`) and blocker 2 of `docs/versao-pessoal-1.md`: the user journeys of `e2e/user-journeys/` did not run in CI, so a change could break what a person sees and still merge green. The independent audit of 18/12 (`audit-fable.md`, R5 and recommendation 9) asks to separate who writes from who verifies: two plan rows marked done (R0.8, R6.23) did not hold up when someone else looked. A journey that runs on every change is that second look, done by the machine. It is the first package in the order of work to v1, the safety net for the rest. It serves every roadmap phase; it was planned alongside R5 (the audit's point) and lands before v1.

Running it also found two things: the `projects` journey was stale (R4.9 added a Tasks tab, first and selected by default), and the welcome's "Check and continue" saved the key with settings that dropped the address and models already set for that service. The key was checked at the saved address, and then the chats went to the service's default one (with the test model, the real OpenAI, which refused the test key).

## What Changes

- **A test model.** `e2e/user-journeys/mock_model.py`: an OpenAI-compatible stand-in on 127.0.0.1 (Python standard library only) that serves the key check (`/models`), chat completions and the Responses route, streamed or not. By default it answers a short fixed reply. `[mock:fail]` in a request makes it refuse with HTTP 400. `[mock:document]` makes it call `canvas` to write a document. `GET /__mock/requests` lists what it was asked, so a journey can prove that nothing was sent. No network and no paid model.
- **Two new journeys for the v1 outcomes that can be automated.**
  - `first-run`: the welcome opens by itself, with no jargon and nothing chosen for the person. "On this computer" and "A service on the internet" each say where the words go. Connecting OpenAI (the test model) checks the key with the service before saving it. The profile and last steps start with their switches off. The first chat is sent and answered.
  - `everyday`: Privado on sends nothing to the service and keeps the message in the chat; "Turn off Private" sends nothing either; "Send to OpenAI" sends that message. A task added to a project shows in Hoje. A routine whose run fails says "Last run failed", and its chat says why. A document written in a chat opens from Library → Artifacts.
- **`run.sh ci`** runs `first-run`, `everyday`, `projects` and `code-offline`. Each run gets its own session bus (`dbus-run-session`) with a Secret Service on it: gnome-keyring in a throwaway folder, or the command in `CORTEX_E2E_SECRETS`. Keys and the artifact store's key never reach the user's keychain. The temporary profiles are removed at the end. Each journey's app log is copied to `out/logs/<journey>/`. `CORTEX_E2E_DISPLAY` picks the display.
- **A CI job**, "User journeys (Linux, test model)", on the repository's Linux runner. It installs Xvfb, WebKit's WebDriver, gnome-keyring and ImageMagick, builds the debug app with its own cargo cache and the npm cache, installs `tauri-driver` 2.2.0 (cached), and runs `run.sh ci`. A failed journey fails the job and uploads `out/` (screenshots, results, logs) as an artifact. "What changed" gains an `e2e` output: true when the webview or Rust code changes, or a journey does; false for documentation only (an `e2e/*.md` README included).
- **Fixes found by running it.** `projects.py` expects the Tasks tab. The welcome keeps a service's saved address and models when it saves the key (`serviceSave` in `core/welcome.ts`, with a unit test).
- `CONTRIBUTING.md` says how to run the journeys locally; the journeys' README says what CI runs.

## Capabilities

### New Capabilities

- `quality/user-journeys`: which journeys CI runs, against what, and what a failure leaves behind.

### Modified Capabilities

- `onboarding/welcome`: a new requirement, saving a checked key keeps the address it was checked at and the models already set.

## Impact

- New: `e2e/user-journeys/mock_model.py`, `first_run.py`, `everyday.py`. Changed: `run.sh`, `common.py` (a `Journey` step runner, `until`, `reply`, `click_text`, `invoke`, and the test model's request list), `projects.py`, the README.
- `.github/workflows/ci.yml`: the `e2e` output and job.
- Window: `core/welcome.ts` (`serviceSave`), `pages/welcome.ts`, `core/welcome.test.ts`.
- No new user-facing string, setting, command, process-wide static or dependency of the app. The app gains no network destination; the test model listens on 127.0.0.1 only while a journey runs.

## Out of scope

- Running the journeys that need a real model (`checklist`, `multitask`, `adapt`, `code`) in CI: they cost money and their answers vary. They stay manual.
- macOS and Windows: tauri-driver has no WebDriver for WKWebView, and the Windows runners have no display set up for it. Those systems get their own smoke test in V1.3 (`release-smoke-windows-macos`).
- A local model answering in Privado: the journey checks that nothing leaves and that the message waits; downloading a 7 GB model in CI is not worth it.
- No data or settings migration (`openspec/config.yaml`).
