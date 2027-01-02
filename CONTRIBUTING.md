# Contributing to Cortex Desktop

Thanks for helping. Cortex is GPL-3.0 and meant to stay a personal, local-first desktop app;
changes that keep the user in control of their data and their models are the most welcome.

Read [docs/architecture.md](docs/architecture.md) first: it maps the code, the layers and where
data lives, and gives the steps for adding a command, a tool, a connector or a setting.

## Setting up

You need Node.js 22, Rust (the version in `src-tauri/rust-toolchain.toml` installs itself through
rustup) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your platform.

```bash
npm install
npm run dev
git config core.hooksPath .githooks     # optional: type-check and test before each push
```

## Before you push

Run what CI runs:

```bash
npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test
cd src-tauri
cargo fmt --all --check
cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings
cargo test --workspace --features cortex/test-utils
cd ..
python3 scripts/check-layers.py
python3 scripts/check-statics.py
python3 scripts/check-network.py
python3 scripts/measure-plan.py --check
python3 scripts/generate-commands.py --check
```

A test that needs something this computer does not have (bubblewrap, Podman with its image, npm, uv)
says `SKIP:` and why in the run's output. The one with pip needs its wheel in `CORTEX_TEST_PIP`. CI
sets `CORTEX_REQUIRE_BWRAP=1`, with which only Podman, SELinux and OpenSSL may be missing.

A change to the app's code also runs the user journeys in CI: the debug build, driven like a
person on a virtual display, against a stand-in model on this computer (no key, no network). Run
them before you push a change people will see:

```bash
npm run build:webview && (cd src-tauri && cargo build)
e2e/user-journeys/run.sh ci            # or one journey: first-run, everyday, live-runs, projects, code-offline, parallel, attempt-check, automatic
```

They need `xvfb-run`, `dbus-run-session`, `WebKitWebDriver` (webkit2gtk-driver),
`cargo install tauri-driver --version 2.2.0 --locked`, Python's `selenium`, `secret-tool` (libsecret), and `gnome-keyring`
(or any Secret Service command in `CORTEX_E2E_SECRETS`). Keys go to a keyring on the run's own
session bus, never yours. `CORTEX_E2E_DISPLAY` and `CORTEX_DRIVER_PORT` move the display and the
driver off the defaults (99 and 4444). Each step prints `pass` or `FAIL`; screenshots, the app's
log and the stand-in model's log go to `e2e/user-journeys/out/`, which CI keeps as an artifact
when a journey fails. A new flow in a pillar brings a step there
([e2e/user-journeys/README.md](e2e/user-journeys/README.md)).

Interface changes have few automated tests beyond those journeys. Open the app and try what you
changed, in the light and dark themes; the checklist in section 8 of
[the improvement plan](docs/codebase-improvements-plan.md) covers the main flows.

## Git fixtures

Run fixture commands with `cortex_machines::task_shell::host_git_at(dir)` at the temporary
repository root. The test build stops Git discovery at its parent and ignores system and
global configuration, even when testing a plain directory inside a checkout. Give commits
a fixture identity. User journeys set the same limits in their disposable profile.

## How the code is written

These keep the code base easy to change; reviews hold changes to them.

1. **A module lives in the folder for its role** and imports only from its own layer or below
   (`scripts/check-layers.py`). If you need something from above, the code is in the wrong place.
2. **Small units.** A function over about 100 lines, or a file over about 800 lines of code
   before its tests, needs a reason. Tests over about 300 lines go in a sibling `tests.rs`.
3. **Items are private** unless another folder uses them.
4. **One way to do each thing.** Settings files go through `support::settings_file`, HTTP
   clients through `support::http`, the local keychain through `chat::secrets`, slugs through
   `support::names`; in the interface, preferences through `core/prefs.ts`, backend calls
   through `core/api.ts` or `core/call.ts`, formatting through `core/format.ts`. A second
   implementation is a review finding.
   A new network destination, or a new file that opens connections, goes in
   [docs/network.md](docs/network.md), and the file asks the egress gate
   (`crate::chat::egress`) before it connects, so Privado keeps it on this computer;
   `scripts/check-network.py` fails until both are true.
5. **A closed set of values is an enum** (on both sides of IPC), not string literals.
6. **No new process-wide mutable `static`.** State a module keeps while the app runs is a type
   of its own in `ChatState` (`state.part::<T>()`), or in Tauri's managed state, reached from the
   host or the command that already has it. `scripts/check-statics.py` lists the few that must
   be process-wide, each with its reason; a new one needs the same, and the list stays under ten.
7. **Commands are thin**: parse, call one function below, convert the result. Logic in a command
   is logic without tests.
8. **Model output reaches the page only through `ui/markdown.ts`**, which sanitises it; `h()`
   inserts strings as text. `npm run lint` rejects `innerHTML` anywhere else.
9. **Data formats will be a promise.** File names under the config folder, JSON field names,
   keychain names and stored preference keys are what users will have on disk. Until versão
   pessoal 1 ([`docs/versao-pessoal-1.md`](docs/versao-pessoal-1.md)), the first public release,
   the app has no users, so these may change without a migration; from that release on, change
   them only with one: raise the format's version and add a step, as
   [`docs/data-formats.md`](docs/data-formats.md) says. The `v0.6.0-beta.3` pre-release is a test
   build and is not migrated: v1 sets its folder aside.
10. **Comments say why**, not what. Every file opens with a `//!` (Rust) or `/** */` (TypeScript)
    comment saying what it is for.

## Planning a change with OpenSpec

Larger changes are planned with [OpenSpec](https://openspec.dev/) before any code is written.
A change is a folder under `openspec/changes/<name>/` holding a proposal, a design, a task list
and the requirements it adds or alters; `openspec/specs/` holds the requirements of what is
already built, and grows as changes are archived. Small fixes do not need one.

- `openspec/config.yaml` carries the project rules every change follows.
- `.agents/skills/` holds the OpenSpec skills for coding agents (`.claude/skills/` links to
  them): `/openspec-explore`, `/openspec-propose`, `/openspec-apply-change`,
  `/openspec-update-change`, `/openspec-sync-specs` and `/openspec-archive-change`.
- `scripts/openspec.sh` runs the CLI at the pinned version with its usage statistics and update
  check turned off. The skills call a plain `openspec` command, so put a wrapper on your `PATH`
  that runs this script, or install the CLI yourself and set `OPENSPEC_TELEMETRY=0`.

```sh
scripts/openspec.sh list                    # changes in progress
scripts/openspec.sh validate --all --strict # check every change and spec
```

Propose, get the proposal reviewed, implement on a branch, and archive the change once its pull
request has merged.

## Commits and pull requests

- One kind of change per commit: a move has no edits beyond paths, a reformat has nothing else.
- Write the commit message as a sentence about what changes and why.
- Interface text is translated: new strings land in `src-tauri/i18n/catalog.json` via
  `npm run i18n:catalog`, and need translations (`scripts/translate_ui.py`) before the Rust test
  that checks every language passes.
- Keep pull requests focused; a large change goes in as a series that each leave the app working.
- A pull request merges only when every CI check has passed: Rust, Webview, the Linux user
  journeys and, when the change needs them, the live tests. Local checks do not replace them.
- Linux is the only target for now. The macOS and Windows builds run when CI is started by hand;
  keep the code behind `#[cfg(windows)]` and `#[cfg(target_os = "macos")]`, but do not hold a
  change back for them.
- Before merging, scan the diff for personal data: local paths, real names, private host names.
  Nothing personal goes into a public repository; history is not rewritten to remove it later.

## Reporting problems

For a security problem, read [SECURITY.md](SECURITY.md) first: its details do not go in a public issue.

Open an issue with what you did, what you expected and what happened. Settings → General →
Updates and diagnostics → Export diagnostics saves the app's log, which usually says why.

## Releases

See [docs/releasing.md](docs/releasing.md): one-time signing setup, `node scripts/set-version.mjs`, a tag, and the release workflow does the rest.

## Trying the real app without a display

The app runs under a virtual X display, which is enough to click through it on a server or in CI
(WebKitGTK renders in software):

```sh
npm run build:webview && (cd src-tauri && cargo build)
xvfb-run -a -s "-screen 0 1440x900x24" sh -c '
  WEBKIT_DISABLE_COMPOSITING_MODE=1 src-tauri/target/debug/cortex-desktop & sleep 15
  xdotool mousemove 870 378 click 1 && xdotool type "Hello" && xdotool key Return && sleep 20
  import -window root shot.png; kill %1'
```

Set `HOME` (and `XDG_CONFIG_HOME`) to a scratch folder to start from an empty profile. For the
page alone, in a browser and with sample data, `scripts/screenshot-pages.mjs` is quicker.
