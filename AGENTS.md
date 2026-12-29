# Cortex Desktop — guide for Cortex, Claude Code, Codex and OpenCode

Cortex Desktop is a local-first AI app built with Tauri for Chat, Projects, Code and Agents. It collects no telemetry.

- `webview/pages/app/`: framework-free TypeScript interface.
- `src-tauri/src/chat/`: Rust engine and Tauri commands. `src-tauri/crates/`: AI core independent of the app window.
- `scripts/`: code generation and checks. `e2e/user-journeys/`: tests that run against the real app.
- `docs/architecture.md`: overview of the layers. `goal.md`: product priorities and decisions.

## Build and test

Start at the repository root with Node.js 22, Rust and the Tauri prerequisites installed. Build the webview first because the binary embeds it.

```sh
npm ci
npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test
cd src-tauri
cargo build
cargo fmt --all --check
cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings
cargo test --workspace --features cortex/test-utils
```

Stay in `src-tauri/`. CI checks both optional features with Clippy. Run the corresponding test command for each feature you change:

```sh
cargo clippy -p cortex --features cortex/test-utils,cortex/media-extra,cortex/local-models --all-targets -- -D warnings
cargo test -p cortex --features cortex/test-utils,cortex/media-extra --lib -- videogen animation media_extra build_features every_built_in_tool
cargo test -p cortex --features cortex/test-utils,cortex/local-models --lib -- local_models embeddings build_features
```

Without a network, as in a Cortex code task, Cargo takes the speech libraries from the folder that `scripts/prepare-task.sh` filled. Set this first. If the folder is missing, ask for the task's setup (⋯ → Prepare) to be run instead of looking for another way:

```sh
export SHERPA_ONNX_ARCHIVE_DIR="$(git rev-parse --show-toplevel)/src-tauri/target/prebuilt"
```

A task is isolated already, so tests that make a sandbox of their own skip there; CI runs them.

See `CONTRIBUTING.md` and `.github/workflows/ci.yml` for the remaining checks. Never weaken or delete tests to make them pass.

## OpenSpec change → branch → PR

1. Follow the order in `docs/plano-de-implementacao.md`. Except for small fixes, create `openspec/changes/<name>/` before coding. Write the proposal, design, tasks and requirements in English as specified in `openspec/config.yaml`. Request a review of the proposal.
2. Use one branch and one PR per work package. Keep commits small, one per task group. Separate formatting, moves and logic changes. Write each commit message as one English sentence explaining what changes and why.
3. Run `scripts/openspec.sh validate --all --strict` from the repository root. Push or open a PR only when asked. Merge only when CI passes.
4. Record progress, blockers and pending checks in `track.md`. After merging, archive the OpenSpec change and update `docs/plano-de-implementacao.md`. Mark work as done only once it has been merged and verified.

## Before changing the interface

Read [the design system](docs/design-system.md) before editing a screen. Reuse a shared factory and its states, check a real caller, then use the review checklist. Explain exceptions in the PR and update the reference and specimen when changing a shared contract.

## UI strings

Write UI strings in English. For every new or changed string, run `npm run i18n:catalog` from the repository root and update all five translations in `src-tauri/i18n/`: European Portuguese (`pt`, address the user as “tu”), Spanish (`es`), French (`fr`), German (`de`) and Arabic (`ar`). Preserve placeholders and run `npm run check:i18n`.

## Privacy and secrets

Review the diff before every commit. Never commit personal data (real names, local paths or private machine details), keys, tokens or passwords. Use `chat::secrets` for credentials. Never contact unconfigured services or send data off the device without explicit user action.
