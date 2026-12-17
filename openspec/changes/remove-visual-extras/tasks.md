## 1. Orb and WebGL backdrop

- [x] 1.1 Delete `theme/orbgl.ts`; `voice/voice.ts` keeps only the CSS orb; drop `orbColourRow` and the "voice-orb-colour" schema entry (design D1)
- [x] 1.2 Delete `theme/backdropgl.ts`, the `nebula` preset and shader branches in `theme/appearance.ts`, and `backdropLayer` in `shell/main.ts` (design D2)
- [x] 1.3 Remove the orb and canvas CSS; drop `SHADERS` in `scripts/i18n-source.mjs`

## 2. Fluent emoji

- [x] 2.1 Delete `chat/ui/emoji_pack.rs`, its commands, `emoji_root` and the `/emoji/` route; update `chat/ui/mod.rs` and `chat.rs`; regenerate commands; `ChatError::network` keeps only its test caller, so it is marked dead outside tests (design D3)
- [x] 2.2 Delete `ui/emoji-fluent.ts`, `ui/emojiscan.ts` and its test, `emojiCard`, the "emoji" schema entry, the start call in `shell/main.ts` and the mocks in `scripts/screenshot-pages.mjs`; remove the emoji CSS

## 3. Redundant switches

- [x] 3.1 Quick ask: drop `search_shortcut_enabled`; a blank shortcut unregisters; Rust tests for blank, valid and invalid values (design D4)
- [x] 3.2 Drop `settings_hotkey_enabled` and its row (design D5)
- [x] 3.3 Drop the Clock row, `clockHour12`, `setClock`, the schema entry and every `hour12:` option; update `schema.test.ts`
- [x] 3.4 Drop "Follow answers as they stream" and its pref; `chat-view.ts` follows from the bottom

## 4. Strings, types and docs

- [x] 4.1 Regenerate settings types (`LC_ALL=C bash scripts/generate-types.sh`); `node scripts/ui-strings.mjs`; translate the new quick ask hint and delete dropped keys in pt, es, fr, de and ar (design D6)
- [x] 4.2 Docs that describe the removed features (`docs/architecture.md`, `docs/feature-parity.md`); plan row and track.md

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate remove-visual-extras --strict`; all pass
- [x] 5.2 Screenshots before and after (welcome, chat, settings, connections, voice; light and dark) show no regression; quick ask turns off with an empty field and back on with a shortcut
