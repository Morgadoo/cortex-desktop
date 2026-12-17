## Context

R8.1 removes visual extras that report 02 marks for deletion (§4.3, §5.3) and decision A3 confirms. An inventory of the current code (December 2026) found: `PlaceholderPage` is already gone (deleted with the Library page, R4); the orb and Nebula backdrop are the only WebGL users and both already have a CSS fallback; the Fluent emoji pack is a Rust downloader plus three commands and a `/emoji/` route; the four switches live in `settings/general.ts`, and none of them is in `src-tauri/src/chat/ui/`, which after this change holds only `ui_language.rs`.

## Goals / Non-Goals

**Goals:** delete the code, settings, strings and CSS only these features used; keep the window looking the same where it matters (voice orb, backdrops, emoji via the system).

**Non-Goals:** the other appearance settings (Material, Veil, Theme), the arena and markets (R8.2), deleting emoji already downloaded to disk, migrating stored preferences.

## Decisions

### D1. The orb falls back to the CSS orb that already exists

`voice.ts` stops creating the WebGL canvas and the atmosphere span; `.voice-orb` keeps its CSS (accent gradient, level-driven shadow, paused filter). `voiceOrbColor` and the "voice-orb-colour" schema entry go, with `orbColourRow` in `settings/audio.ts`.

### D2. Nebula goes; the CSS backdrops stay

Delete `backdropgl.ts`, the `nebula` preset and the shader branches in `theme/appearance.ts`, and `backdropLayer()` in `shell/main.ts`. `storedBackdrop()` already maps an unknown stored value to none.

### D3. The Fluent emoji pack goes whole

Delete `chat/ui/emoji_pack.rs` with its tests, the three commands and their helper `emoji_root`, the `/emoji/` branch of `serve_app_uri`, `ui/emoji-fluent.ts`, `ui/emojiscan.ts` and its test (they test only the deleted code), the "emoji" schema entry and `emojiCard`. Regenerate commands and settings types. `chat/ui/mod.rs` keeps `ui_language` with an updated comment. The composer's `:shortcode:` picker (`ui/emoji.ts`) is a different feature and stays.

### D4. Quick ask: an empty field is off

Drop `search_shortcut_enabled` from `AppSettings` and `DeviceSettings`. `save_app_settings` treats a blank `search_shortcut` as "unregister" instead of a parse error; `register_quick_ask_shortcut` skips a blank value and keeps its fallback only for an unparsable one. The field's hint says that empty turns it off (one new string, translated in all five languages). No migration: a stored `false` is ignored (goal.md).

### D5. Settings shortcut, Clock and Follow stream

- `settings_hotkey_enabled` is read by nothing; drop the field and the row.
- Clock: drop `clockHour12`, `setClock`, the schema entry and every `hour12:` option, so `Intl` uses the language's convention (the former "auto" default).
- Follow stream: drop `followStreamOn`/`setFollowStream`; `chat-view.ts` follows when `stickToBottom` (the former default).

### D6. Strings and CSS

Remove the rules only these features used; move the unrelated rules that share their files (`webgl-glass-orb.css`, `fluent-emoji-character.css`) to a fitting file and update `order.txt`. Run `node scripts/ui-strings.mjs`; delete the dropped keys from pt, es, fr, de and ar.

## Layers

No new module. Deleted: `chat/ui/emoji_pack.rs` (chat ui layer), `theme/orbgl.ts`, `theme/backdropgl.ts`, `ui/emoji-fluent.ts`, `ui/emojiscan.ts`. `scripts/check-layers.py` keeps the `ui` layer for `ui_language.rs`.

## Approval and sandboxing

Nothing runs commands or lets a model act. The change removes a network download (the npm registry for the emoji pack).

## Risks / Trade-offs

- Someone who had quick ask off gets it back on → accepted (no users); emptying the field turns it off again.
- Visual regression in voice or backdrops → screenshots before and after, light and dark.

## Platforms

Linux, macOS and Windows alike; the global shortcut change uses the same plugin on all three.
