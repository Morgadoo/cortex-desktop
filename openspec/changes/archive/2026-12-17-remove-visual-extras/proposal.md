## Why

Roadmap phase **R8 (Emagrecer)**, package R8.1, from report 02 §4.3 (the orb and WebGL backdrop, the Fluent emoji pack and `PlaceholderPage` marked "remover"), §5.3 (what to delete now, at low risk) and §3.2 (the settings triage), and decision A3 in docs/reports/DECISOES.md (delete WebGL and the Fluent emoji). These features cost about 1 400 lines, a 16 MB download, three Tauri commands and five settings that most people never need, against the principle "simples por defeito".

## What Changes

- **Orb:** delete the WebGL voice orb (`theme/orbgl.ts`) and its "Voice orb colour" setting. The voice conversation keeps the CSS orb it already draws when WebGL is missing.
- **Backdrop:** delete the WebGL "Nebula" backdrop (`theme/backdropgl.ts`). The CSS backdrops (Liquid, Dusk, Aurora, Paper, your picture) stay; a stored `nebula` choice falls back to none.
- **Fluent emoji:** delete the downloadable Microsoft Fluent emoji pack (`chat/ui/emoji_pack.rs`, `ui/emoji-fluent.ts`, `ui/emojiscan.ts`), its commands `chat_emoji_status`, `chat_emoji_install` and `chat_emoji_index`, the `/emoji/` app route and the "Emoji style" setting. Emoji are drawn by the system. The composer's `:shortcode:` picker stays.
- **Redundant switches** (Settings → General):
  - "Settings shortcut": removed; it changed nothing (Ctrl+, is a rebindable shortcut in "Keyboard shortcuts").
  - "Enable quick ask": removed and merged into "Quick ask shortcut": an empty field turns quick ask off.
  - "Clock": removed; times follow the interface language's convention, as "Like my system" did.
  - "Follow answers as they stream": removed; the page follows an answer while the reader is at the bottom, the former default.
- `PlaceholderPage` and `PLACEHOLDERS` were already deleted with the Library page (R4); nothing left to do but say so.
- Strings only these features used go from the catalog and from the five translations; their CSS goes too.
- **BREAKING** (no users, no migration): a stored "quick ask off" turns back on until the field is emptied; downloaded emoji folders stay on disk unused.

## Capabilities

### New Capabilities

- `settings/general`: how quick ask is turned off, how times are shown and when the page follows an answer, now that their switches are gone.
- `ui/appearance`: what the app draws without WebGL or downloaded art: system emoji, the CSS voice orb and the CSS backdrops.

### Modified Capabilities

None.

## Impact

- Webview: `theme/orbgl.ts`, `theme/backdropgl.ts`, `ui/emoji-fluent.ts`, `ui/emojiscan.ts` (+ test) deleted; `voice/voice.ts`, `theme/appearance.ts`, `shell/main.ts`, `settings/{general,appearance,audio}.ts`, `core/{clock,state,api}.ts`, `chat/chat-view.ts` and the pages that pass `hour12`; CSS under `webview/styles/app/` and `order.txt`; `scripts/i18n-source.mjs`, `scripts/screenshot-pages.mjs`.
- Rust: `chat/ui/emoji_pack.rs` deleted; `chat/ui/mod.rs`, `chat.rs`, `app.rs`, `chat/commands*`, `settings.rs`, `settings/commands.rs`, `settings/schema.rs`; generated `handlers.rs`, `permissions/commands.toml`, `core/generated/{commands,settings}.ts`.
- `src-tauri/i18n/*.json`.
- Fewer network calls: the emoji download from the npm registry goes away. No new string except the quick ask hint.

## Out of scope

- The other items of report 02 §3.2 (Material, Backdrop picker, Veil, Theme…), the arena, markets, web widget and Hex (R8.2).
- Deleting emoji folders already downloaded (no migrations until the first release).
