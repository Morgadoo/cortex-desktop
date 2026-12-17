## Why

Roadmap phase **R8 (Emagrecer)**, package R8.8, from report 02 §4.3 (video generation, 393 lines, and HyperFrames/Manim animations, 342 lines, marked "plugin opcional") and §5.4 phase 7 (the features `local-models`, `self-improvement`, `chat-platforms` and `media-extra` "desligadas no build simples"), under decision A4 in docs/reports/DECISOES.md (make the extras optional). Video clips and code animations serve none of the four pillars; most people never use them, yet every build compiles them and every chat offers them to the model.

## What Changes

- A Cargo feature `media-extra` in `src-tauri/Cargo.toml`, **off by default**. It compiles `chat/multimedia/videogen.rs` (`generate_video`) and `chat/multimedia/animation.rs` (`make_animation`).
- Without the feature, the app does not offer either tool anywhere: not to the model (tool definitions and handlers), not in the composer's + → Tools, not in the agent editor's tool choices or the agent builder's prompt, not as the built-in "Image to video" workflow, and not as the "Video model" field in Settings → Model (the card is titled "Images and voice").
- The window learns which optional features the build has from `window.cortexFeatures`, set by the windows' initialization script, read through a small `core/features.ts`.
- Clips already in old chats still play, and video attachments (`video.rs`) still work: they are not generation.
- CI: the Rust job lints the workspace a second time with `--features cortex/media-extra` (a check build, no code generation), and runs the two modules' tests with the feature only when one of them changes.

## Capabilities

### New Capabilities

- `chat/media-extra`: which tools, settings and workflows exist with and without the `media-extra` build feature.

### Modified Capabilities

None.

## Impact

- Rust: `src-tauri/Cargo.toml`, `chat/multimedia/mod.rs`, `chat.rs`, `chat/multimedia/media.rs`, `chat/turn/builtins/{schemas,tests}.rs`, `chat/turn/engine/handlers.rs`, `chat/turn/engine/handlers/making.rs`, `chat/commands.rs`, `chat/commands/canvases_commands.rs`, `chat/automation/workflows.rs`, `main_window.rs`, `chat/commands/app_commands.rs`, `webview.rs`.
- Webview: new `core/features.ts` (+ test); `chat/send.ts`, `pages/agents.ts`, `settings/models.ts`, `shell/main.ts`.
- `.github/workflows/ci.yml`; `src-tauri/i18n/*.json` for the two new strings; `docs/architecture.md`.
- Smaller default binary and build; nothing changes on disk. A stored `video_model` stays in the providers file, unused.

## Out of scope

- The other optional features of R8 (R8.5 `self-improvement`, R8.6 `chat-platforms`, R8.7 `local-models`), though `window.cortexFeatures` is shaped for them.
- Turning the feature on in release or Flatpak builds; a release that wants it passes `--features media-extra`.
- Image generation, voice and video attachments, which stay in every build.
- Deleting the stored `video_model` setting (no migrations until the first release).
