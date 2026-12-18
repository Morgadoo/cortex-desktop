## Context

- `e2e/user-journeys/run.sh` drove the debug build through `tauri-driver` under `xvfb-run`, one empty profile per journey. Most journeys need a real model and a key (`CORTEX_TEST_PROVIDERS`). Only `perf`, `code-offline` and `projects` ran without one. CI ran none of them ("What changed" listed `e2e/*` with the documentation).
- The app keeps keys and the artifact store's at-rest key in the Secret Service (`tools/keychain`). With none on the bus, no artifact is saved, so the Biblioteca outcome could not be checked.
- The CI jobs on Linux run on the repository's own runner, `cortex-desktop-ci`, with `apt-get`, `dtolnay/rust-toolchain`, `Swatinem/rust-cache` and `setup-node`'s npm cache. macOS and Windows only compile.

## Decisions

### D1. A stand-in model in Python, on 127.0.0.1

No mock server existed to reuse: the Rust tests' stubs (`key_check`, `errand_tests`) live inside test binaries, and `scripts/pt-pt-test` has an in-process fake for one route. The stand-in is a single standard-library Python file, since the journeys are Python already. It needs no `pip` and starts in milliseconds. It answers the routes the app uses through rig: `GET …/models` (the welcome's token-free key check), `POST …/chat/completions` and `POST …/responses` (rig picks the Responses route for OpenAI's catalogue models and chat completions for the rest), streamed and not. The journeys ask for a case with a marker in the message, so the server holds no per-journey state: `[mock:fail]` → HTTP 400 (no client retries a 400, so a routine fails at once rather than after back-offs), `[mock:document]` → one `canvas` call, then a one-line reply. A call to `canvas` by name runs even though the tool waits to be loaded (`turn/deferred.rs`).

It is the "OpenAI" service with its address set in the test profile (`providers.json`, `baseUrl`). `first-run` leaves it disabled with no key, so the welcome shows as on a new computer. `everyday` enables it with `OPENAI_API_KEY` in the environment, as the README's gateway setup does.

Considered: a Rust mock built in the workspace (one more crate to compile, lint and keep); recording real answers (they change with the model, and recording needs a paid call).

### D2. A Secret Service per run, never the user's

`run.sh` re-executes itself under `xvfb-run` and then `dbus-run-session`, so the app, the keyring and everything on the bus end with the run (before, `dbus-launch` left a bus daemon behind). On that bus it starts the command in `CORTEX_E2E_SECRETS` when set (an in-memory Secret Service, as used on the development machine), else `gnome-keyring-daemon --foreground --components=secrets --unlock` with `HOME` in a throwaway folder: it creates and unlocks a login keyring, which becomes the default collection the `keyring` crate writes to. It waits for `org.freedesktop.secrets` to own its name, and stops it by pid on exit. This was checked in an `ubuntu:24.04` container with the job's packages: a secret stored with `secret-tool` reads back, and the daemon stops with its pid.

### D3. One job, Linux only, on the code paths

The job runs on `cortex-desktop-ci` like the other Linux jobs. It needs only `changes`, not `rust`, so a broken journey shows as soon as the runner is free. Its cache is its own (`shared-key: cortex-e2e`): it holds a plain `cargo build`, and the Rust job's cache holds a test build with other features. `tauri-driver` is pinned to 2.2.0 (the version the journeys were written against) and cached by version. Selenium goes into a venv in `$RUNNER_TEMP`, since Ubuntu's system Python refuses `pip install` (PEP 668). The debug build is used: it is what the journeys were written against, and it builds in minutes from a warm cache. A release build would add LTO time for no extra coverage.

"What changed" sets `e2e=true` when the webview or Rust code changes (which the existing rules already cover: the workflow, `package.json`, `scripts/`, translations), or when a file under `e2e/` other than a README changes. A pull request with documentation only runs nothing, as before. The job uploads `e2e/user-journeys/out` only `if: failure()`, kept 14 days.

macOS and Windows are left out (see the proposal): tauri-driver supports Linux and Windows only, and Windows would need its own display and Edge WebDriver setup. V1.3 covers those systems with a smoke test of the installers.

### D4. Journeys short and waiting on state

Each step is a function that reports `pass` or `FAIL` and leaves a screenshot. It waits on state: `until(condition, what, timeout)`, and `reply()`, which returns once the answer has the expected text and has finished, and fails at once when a "reply failed" card shows. A failed step does not stop the next ones, which then fail on their own. The run's exit status is non-zero when a journey prints `FAIL` or exits non-zero (`pipefail`). Locally the four `ci` journeys take about 80 seconds after the build.

What each outcome of `docs/versao-pessoal-1.md` §1 gets:

| Outcome | Journey and step |
|---|---|
| 2. First run without jargon | `first-run`: no jargon words and nothing chosen on steps 1–2; local and cloud each say where words go |
| 3. Chat with a model | `first-run`: the key checked with the service, then the first chat answered |
| 4. Privado is private | `everyday`: nothing reaches the test model with Privado on, nor on turning it off; the message waits for "Send to" |
| 5–6. Projects and Hoje | `everyday`: a task on a new project's Tasks tab shows in Hoje's "Today" and the project among the active ones |
| 7. A routine that fails says so | `everyday`: "Run now" on a routine the model refuses → "Last run failed", and the run's chat says why |
| 8. Biblioteca | `everyday`: a document written in a chat opens from Library → Artifacts with its text |

The welcome's jargon list is a short fixed list (`api`, `llm`, `token`, `endpoint`, `provider`, `inference`, `gguf`, `parameters`, `embedding`, `mcp`, `base url`, `localhost`…). "API key" shows only after the person chose a service that needs one.

### D5. The welcome keeps the address a key was checked at

`chat_save_provider` replaces a provider's settings. The welcome saved `{vendor, enabled, apiKey}`, which cleared `baseUrl` and `customModels`, after checking the key against that `baseUrl`. `serviceSave(vendor, key, kept)` in `core/welcome.ts` (window logic, no DOM, unit-tested) carries the saved address and models over. Without the fix, `first-run`'s chat went to api.openai.com and failed with 401. `OPENAI_BASE_URL` in the environment did not prevent it, because the key comes from the keychain.

## Layers

No Rust code changes. `core/welcome.ts` stays window logic with no DOM. The journeys and the stand-in model are test tooling outside the app's layers (`docs/architecture.md`).

## Approval and sandbox

The stand-in model listens on 127.0.0.1 only, while a journey runs, and is stopped by pid. Nothing in the app runs commands or lets a model act differently. The test model's `canvas` call goes through the same tool path as a real model's.

## Risks

- The runner's distribution: the job assumes Ubuntu (`apt-get`, as the other Linux jobs do). The packages were checked on `ubuntu:24.04`.
- The first GitHub run cannot be seen from the development machine. The workflow was checked with actionlint 1.7.12. The "What changed" script was checked with sample file lists, and the job's commands were run locally under their own display and session bus. The first run on GitHub should be watched.
