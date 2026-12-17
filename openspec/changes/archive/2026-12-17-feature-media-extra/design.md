## Context

`generate_video` (`chat/multimedia/videogen.rs`, xAI's video API) and `make_animation` (`chat/multimedia/animation.rs`, HyperFrames or Manim run in the sandbox) are compiled into every build. They are wired in at seven places: the tool definitions (`turn/builtins/schemas.rs`), the handler table (`turn/engine/handlers.rs` and `handlers/making.rs`), the agent tool names (`chat/commands.rs` `TOOL_CHOICES`, also used by the agent builder's prompt), the media settings (`multimedia/media.rs` `models`, `commands/canvases_commands.rs` `chat_set_media_models`), the built-in "Image to video" workflow (`automation/workflows.rs`), and three lists in the window (`chat/send.ts` `TOOL_GROUPS`, `pages/agents.ts` `TOOL_CHOICES`, `settings/models.ts` `mediaCard`). The app has no Cargo feature that changes what the window shows, so there is no way yet for the window to know what the build holds.

## Goals / Non-Goals

**Goals:** a `media-extra` Cargo feature, off by default, that removes both tools from the model, the window and settings; the build and tests pass both ways; CI catches a break in either build at low cost.

**Non-Goals:** the other R8 features; moving the code into a plugin; changing how the tools behave when the feature is on.

## Decisions

### D1. Off by default

Report 02 §5.4 phase 7 says the four optional features are "desligadas no build simples", and §4.3 rates both modules "plugin opcional". Decision A4 makes the extras optional. So `default = []` stays empty; `media-extra = []` has no dependencies of its own (both modules use crates the rest of the app already needs), so the saving is the code, its prompt tokens and two tools the model no longer weighs. Release and Flatpak builds keep the default; a build that wants the tools passes `--features media-extra`.

### D2. Gate at the module, then at each wiring point

`multimedia/mod.rs` declares `videogen` and `animation` under `#[cfg(feature = "media-extra")]`, and so does the re-export in `chat.rs`. Each wiring point gets the same attribute on the one statement that names the module. Alternatives: keep the modules compiled and only hide the tools (rejected: the point is a smaller build, and dead code would then need `allow(dead_code)`); a runtime setting (rejected: one more switch, against "simples por defeito").

- `media.rs` `models` fills `video_model`/`video_vendors` from `videogen` with the feature and leaves them empty without it, so the IPC shape is the same in both builds.
- `chat_set_media_models` writes `video_model` only with the feature; without it the stored value is left as it is (it lives in `chat/models/providers.rs`, which this change does not touch).
- The "Image to video" workflow stays in `builtins()` (the window's `builtin-workflows.test.ts` reads that function's text), and `load` drops it when the feature is off. The window lists workflows from the backend, so it disappears there too.
- `video.rs` (reading a video the user attaches) and the transcript's clip player stay in every build: they are not generation, and old chats keep their clips.
- The builtins test names the two tools by string, so it compiles both ways; a new test checks that the definitions hold the tools exactly when the feature is on.

### D3. The window learns the build's features from an initialization script

`webview.rs` gains `features_script()`, which returns `window.cortexFeatures = [...]` built from `cfg!(feature = ...)`. The main window and the solo chat window add it to their initialization script, as the main window already does for `cortexVersion`. A new `core/features.ts` reads it (`hasFeature`, `toolOffered`) from `globalThis`, so node tests see a build without features. `send.ts`, `pages/agents.ts` and `settings/models.ts` filter on it. Alternative: a Tauri command (rejected: an async call and a permission entry for a constant, and lists like `TOOL_GROUPS` are module constants). The list is shaped for R8.5–R8.7 to add their own names.

### D4. CI: one extra check build, feature tests only when the feature's code changes

The owner wants CI cost low. The default build is already linted and tested by the Rust job. Added:

1. In the Rust job, after the lints: `cargo clippy -p cortex --features cortex/test-utils,cortex/media-extra --all-targets -- -D warnings`. Clippy is a check build (metadata only, no code generation or linking), reuses the dependency metadata of the step before, and recompiles only the `cortex` crate; it catches a compile or lint break in the feature build, including its tests.
2. A `media` output of the `changes` job, true when `videogen.rs` or `animation.rs` change (or when everything runs). Only then: `cargo test -p cortex --features cortex/test-utils,cortex/media-extra --lib -- videogen animation media_extra build_features`, so the modules' own tests (and the tests that check what the feature switches) still run when someone edits them, without a second full test build on every pull request.

`cargo check --no-default-features` alone would not be enough: the default build already has no features, so the risk is the feature build rotting, which only a build with the feature catches.

### D5. Layers and safety

No new Rust module; `features_script` sits in `webview.rs` (app shell). `core/features.ts` is in the window's core layer and imports nothing. The change only removes tools from the default build; it adds no network call, command, file access or model action, so there is nothing new to approve or sandbox. With the feature on, both tools keep their current approval and sandboxing.

## Risks / Trade-offs

- [The feature build rots between edits] → the clippy step compiles it with its tests on every Rust change.
- [Someone who used video generation loses it in the default build] → no users yet (goal.md); a build with `--features media-extra` brings it back unchanged.
- [A tool list in the window misses the filter] → `features.test.ts` checks the filter; the spec lists every place.

## Migration Plan

None: the app has no users. A stored `video_model` stays in the providers file unused.
