# Tasks: simple-mode-chat

## 1. Lists per mode and menu keys

- [x] 1.1 `chat/simple-mode.ts`: the entry ids per surface and mode (`plus`, `header`, `turn`, `conversation`), `visible(surface, advanced)`, `moreOf(surface)` and `collapseActivity(segments)` (design D1, D6)
- [x] 1.2 `ui/menu-keys.ts`: `menuKey(key, context)` → close / move / openSub / leaveSub / nothing (design D7)
- [x] 1.3 Tests `chat/simple-mode.test.ts` (the list per mode for each menu, More… adds exactly the rest, one activity line keeping text order, advanced unchanged) and `ui/menu-keys.test.ts` (Escape closes, arrows wrap, Home/End, →/← on submenus, text fields keep ←/→)

## 2. Popovers answer the keyboard

- [x] 2.1 `ui/overlay.ts → popover`: Escape closes and returns the focus (text-field anchors excepted), arrows/Home/End/→/← through `menuKey`, `options.focus`; the listener is removed on close
- [x] 2.2 Focus style for menu entries (`webview/styles/app/ui/menus-dialogs.css`), light and dark through existing tokens

## 3. Simple mode in the chat

- [x] 3.1 `+` menu: entries by id from `visible('plus', …)`, the Web search switch, More… revealing `moreOf('plus')` with the focus on the first; → opens a flyout and focuses its first entry (design D2)
- [x] 3.2 Header by `visible('header', …)` (design D5)
- [x] 3.3 Answer actions by `visible('turn', …)`; ⋯ menu with labels; translate, ⚡ actions and branch split into `open…(anchor)`; `toggleBookmark`; read aloud from the menu (design D3)
- [x] 3.4 Conversation menu by `visible('conversation', …)` with Share or export ▸ (design D4)
- [x] 3.5 `renderParts` applies `collapseActivity` to finished answers in simple mode (design D6)
- [x] 3.6 `ChatView.update()` redraws the transcript when the mode changed (design D8)
- [x] 3.7 "Compare models…" only in advanced mode (design D9)

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); `npm run check:i18n` passes

## 5. Verification in the app

- [x] 5.1 On :99: `+`, header, answer row and ⋯ menus in simple and advanced mode; an answer with tools (a web search or a file read on claude-haiku-5-5 or claude-sonnet-5-5) collapsed and expanded; Escape and arrows in the menus; screenshots light and dark; the switch and theme put back; test chats deleted through the interface (done on Linux in Portuguese with claude-sonnet-5-5: one line "2 searches · 1 page" in simple, two lines in advanced, redrawn when the switch turned; ↓/→/←/Enter/Escape in `+` and the conversation menu; Translate from ⋯ anchored on ⋯; no Compare models in simple. Found and fixed: the `+` menu grown by More… ran off the window)

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`), `LC_ALL=C bash scripts/generate-types.sh --check` and `bash scripts/openspec.sh validate simple-mode-chat --strict`; all pass
