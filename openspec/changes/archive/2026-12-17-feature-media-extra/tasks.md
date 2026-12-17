## 1. Cargo feature and Rust gating

- [x] 1.1 Add `media-extra = []` to `src-tauri/Cargo.toml` (off by default) and gate `videogen`/`animation` in `multimedia/mod.rs` and `chat.rs` (design D1, D2)
- [x] 1.2 Gate the wiring: tool definitions, handlers, `TOOL_CHOICES`, `media::models`, `chat_set_media_models`, and drop the "Image to video" workflow in `workflows::load` without the feature (design D2)
- [x] 1.3 Tests: the builtins test names the tools by string; a new test checks the definitions hold both tools exactly when the feature is on; a workflows test checks "Image to video" follows the feature

## 2. Window

- [x] 2.1 `webview.rs` `features_script()`; the main and solo chat windows add it to their initialization script (design D3)
- [x] 2.2 `core/features.ts` (`hasFeature`, `toolOffered`) with `features.test.ts`; filter `TOOL_GROUPS`, the agent editor's `TOOL_CHOICES` and the media card (title "Images and voice" and no video field without the feature)
- [x] 2.3 New strings: `node scripts/ui-strings.mjs`, translations in pt, es, fr, de and ar (pt uses "tu")

## 3. CI and docs

- [x] 3.1 `ci.yml`: clippy with `cortex/media-extra` in the Rust job; a `media` output and a test step for the two modules with the feature (design D4)
- [x] 3.2 `docs/architecture.md` names the feature; plan row R8.8 and `track.md`

## 4. Checks

- [x] 4.1 Run the checks in CONTRIBUTING.md "Before you push", plus clippy and the two modules' tests with `--features cortex/media-extra`, and `bash scripts/openspec.sh validate feature-media-extra --strict`; all pass
