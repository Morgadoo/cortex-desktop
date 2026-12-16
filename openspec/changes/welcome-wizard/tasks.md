# Tasks: welcome-wizard

## 1. The key check (Rust)

- [x] 1.1 Add `src-tauri/src/chat/models/key_check.rs` (`KeyCheck`, `can_check`, `check`) as in design D3, with tests against a stub server: 200 → valid, 401 → refused, 500 → failed, closed port → unreachable; OpenAI-shaped and Anthropic paths; `can_check` true for the main cloud vendors and false for local servers and Perplexity
- [x] 1.2 Add `checks_key` to `ProviderView`; add the thin command `chat_check_provider_key`; run `scripts/generate-commands.py` and `scripts/generate-types.sh`

## 2. The step model (pure)

- [x] 2.1 Add `webview/pages/app/core/welcome.ts` (steps, places, preferences, `shouldShowWelcome`, `connectService`, `finishWelcome`) and `programmer` in `core/prefs.ts`, as in design D1
- [x] 2.2 Add `webview/pages/app/core/welcome.test.ts`: step order, next/previous at the ends, finishing and skipping persist `done` and clear the resume step, the show condition (fresh, with a provider, finished, resumed after a reload), `connectService` with a stubbed provider (empty key: no call; refused: not saved; valid: saved with `enabled`; unreachable)

## 3. The dialog and its entry points

- [x] 3.1 Add `webview/pages/app/pages/welcome.ts` (`openWelcome`) and `webview/styles/app/pages/welcome.css` (in `order.txt`), as in design D2, light and dark through existing tokens
- [x] 3.2 `shell/main.ts` opens it at startup per D4; `settings/providers.ts` gets "Set up again" behind advanced options; `api.checkProviderKey` in `core/api.ts`
- [x] 3.3 `chat/home-view.ts`: the first suggestion by place (D5)

## 4. Translations

- [x] 4.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); verify `npm run check:i18n`

## 5. Verification in the app

- [x] 5.1 With a test HOME (fresh profile; the owner's profile untouched; no key saved to the shared keychain): walk the four steps with an obviously wrong key (see the refused message), the local option, the profile step and the language reload, the ready step; then the skip path; screenshots in light and dark; stop the instance and delete the test HOME (done on Linux with HOME/XDG dirs under the scratchpad and `DBUS_SESSION_BUS_ADDRESS` pointed at nothing, so the keychain and the single-instance name were unreachable and the owner's were never touched: step 1 by keyboard; an empty key and `sk-obviously-wrong-key…` against OpenAI gave the two messages; the local option lists the built-in models, which made the footer scroll away, so it is now sticky; Escape went back to step 1; Spanish in step 3 reloaded into step 4 in Spanish with the name saved; the first chat opened with the study suggestion first; no welcome after a restart; "Set up again" from Settings in dark; "Skip setup" on a fresh profile kept it closed after a restart)

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate welcome-wizard --strict`; all pass
