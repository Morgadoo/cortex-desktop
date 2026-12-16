# Tasks: a11y-typography-tokens

## 1. Contrast and tokens

- [x] 1.1 `theme/contrast.ts` (`parseColor`, `over`, `luminance`, `contrast`, `readableOn`, `AA_TEXT`, `AA_UI`) and `theme/contrast.test.ts` (design D4)
- [x] 1.2 `tokens.css`: weight, line-height, `--target-min`, `--font-serif`, `--danger-contrast`, `--success-contrast`, presentation tokens; colour fixes of D2; `appearance.ts`: accents of D2, `--accent-contrast` from `readableOn` (design D1, D2)
- [x] 1.3 `theme/tokens.test.ts`: every pair of D4 in both themes, every palette and accent preset (design D4)

## 2. Stylesheets on tokens

- [x] 2.1 Replace literal font sizes, `font:` shorthands, weights and unitless line heights with tokens in `webview/styles/app/**` and `static/styles/{search,dictate,glass}.css`; replace undefined custom properties; colour literals to tokens; `--on-solid` on fills to the contrast tokens (design D1, D2)
- [x] 2.2 Focus ring inside menu entries and, in `ui/focus-ring.css` and `glass.css`, on controls whose own shadow hid the global ring; 32 px hit area for small and tiny icon buttons; smooth scrolling off under reduced motion (design D5)
- [x] 2.3 `scripts/check-tokens.mjs` with self-checking samples; `npm run check:tokens`; run from `npm run lint` (design D3)

## 3. Roles and names

- [x] 3.1 `ui/a11y.ts`: `menuRoleFor`, `menuRoles`, `iconOnlyLabel`; tests `ui/a11y.test.ts` (design D6)
- [x] 3.2 `ui/overlay.ts`: menu roles and `aria-expanded` in `popover()`; `aria-modal`, name, focus trap and focus return in `modal()`; `ui/h.ts` names icon-only buttons (design D6)

## 4. Library fixes

- [x] 4.1 `pages/builtin-workflows.ts` and its test against `workflows.rs`; `pages/workflows.ts` (`no-translate` for the user's own, `plural()` steps, delete body); `pages/learning.ts` (last review/run sentences); `pages/knowledge.ts` ("Delete all" hidden with no memories) (design D7)

## 5. Translations

- [x] 5.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"); `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99: main pages (Chat, Library, Settings, Agents) in light and dark; keyboard only through the sidebar, the composer and its + menu, and Settings; Library in Portuguese (Workflows, learning rows, Memories); screenshots; the owner's theme and language restored (Agents page not opened; the Library has a horizontal overflow that predates this change)

## 7. Checks

- [x] 7.1 Run CONTRIBUTING.md "Before you push" (typecheck, lint, build:webview, check:i18n, test, cargo fmt/clippy/test, check-layers, check-statics, measure-plan, generate-commands) and `bash scripts/openspec.sh validate a11y-typography-tokens --strict`
