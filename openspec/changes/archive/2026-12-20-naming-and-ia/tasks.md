# Tasks: naming-and-ia

## 1. The glossary

- [x] 1.1 `src-tauri/i18n/glossary.json`: concepts, forbidden words and exceptions in six languages (D1, D2)
- [x] 1.2 `scripts/i18n-glossary.mjs` and its hook in `check:i18n`; settings' keywords skipped
- [x] 1.3 Test: clean strings pass, a planted forbidden word fails, exceptions need a reason
- [x] 1.4 English source strings renamed; the five translations rewritten; 0 glossary hits

## 2. Screens

- [x] 2.1 Thinking levels renamed (`THINKING`); test that no level reuses a profile's name
- [x] 2.2 Mode pill and Shift+Tab only in Code; `approvalNow` at every send; `chat-approval` setting (D3)
- [x] 2.3 Agent page: web sign-ins and files and packages inside the Machine card; routines row
- [x] 2.4 Ligações: `advancedParts`, `facts(s, advanced)`, "Set up"; shell off on a new profile (D4, D5)
- [x] 2.5 Welcome: nothing preselected, local first, the cloud sentence, compact profiles, one skip (D6)
- [x] 2.6 Library: memories first, grouped tabs; memories before the switches
- [x] 2.7 Leftover English: decision byline, pending status, folder dialog title (D7)
- [x] 2.8 New strings in five languages; `ui-strings`, alignment, `check:i18n`
- [x] 2.9 `docs/plano-de-implementacao.md`: R0.8's row says what was done and when

## 3. Checks

- [x] 3.1 `npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`
- [x] 3.2 `cargo fmt --all --check`, clippy with `-D warnings`, `cargo test --workspace --features cortex/test-utils`
- [x] 3.3 `check-layers.py`, `check-statics.py`, `check-network.py`, `measure-plan.py --check`, `generate-commands.py --check`, `generate-types.sh --check`
- [x] 3.4 The app on a fresh profile: welcome, Hoje, a project, an agent page, Ligações simple and advanced, Library, in pt and en, light and dark
