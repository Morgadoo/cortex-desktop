# Proposal: a11y-typography-tokens

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.19 (it may slide to R8, but is done now). Sources: report 04 M8 ("substituir os 58 `font-size` em px por tokens; alvos ≥ 32 px; `role="menu"`/`menuitem` e `aria-label` nos ícones"), §2.2 (58 fixed pixel sizes off the scale, 12.5 px and 9 px among them), §2.4 (209 `title:` against 42 `aria-label`: icon bars rely on tooltips), §2.6 (accessibility table: muted text in the dark theme at 4.45:1 on inputs, popovers without `role="menu"`, `icon-btn small`/`tiny` targets below 32 px), and report 03 §5 (keyboard use of the + menu). The plan's check for R2.19: "Lint sem `font-size` em px; navegar os menus com teclado".

Measured on `master` at `e5e0bdb`:

- 76 literal `font-size` values and 14 `font:` shorthands with a pixel size in the stylesheets, 107 literal `font-weight`s and 31 literal `line-height`s; nothing stops new ones.
- Eight custom properties are used that no stylesheet defines (`--card`, `--muted`, `--text-2`, `--text-3`, `--hover`, `--surface-2`, `--text-xs`, `--text-sm`), so those rules silently fall back (cards with no background, labels at the inherited size).
- Contrast below WCAG AA: dark `--text-muted` on inputs and bubbles (4.33–4.45:1), light `--success` (3.2–3.8:1) and `--warning` on the sidebar and bubbles (4.3–4.46:1), white on the dark `--danger` (2.9:1, the error toast), white on the dark accent (1.9:1, count badges); some palette accents (T3 Code dark, T3 Chat light) and accent presets (Teal, Orange light) are under 4.5:1 as text; `--accent-contrast` is chosen only for hex accents, so oklch accents always get white.
- Menu entries show keyboard focus only as the faint hover background; popovers have no `role="menu"`, their triggers no `aria-expanded`; dialogs have no `aria-modal` or name, and do not return the focus when they close; ~70 icon-only buttons built by hand have a `title` but no `aria-label`.

Also fixed here, seen while testing R2 in Portuguese: the Library's Workflows rows show garbled text ("Leu the notes and list…": the built-in workflow step "Read the notes…" matches the catalog template "Read {0}."), the learning rows' descriptions stay in English once a review or eval run has happened (the date is glued onto the sentence), and Memories shows "Eliminar tudo" when there are no memories.

## What Changes

- **Tokens for type**: the size scale stays (`--fs-2xs` 11 px is the smallest text); new weight tokens (`--fw-regular` … `--fw-heavy`) and line-height tokens (`--lh-none` … `--lh-relaxed`); every literal font size, weight and unitless line height in the stylesheets becomes a token (relative `em`/`%` sizes stay allowed). Undefined custom properties are replaced by the tokens they meant.
- **Colours**: the few literal colours left in app stylesheets become tokens; new `--danger-contrast` and `--success-contrast` for text on solid fills; dark `--text-muted` and `--danger`, light `--text-muted`, `--success` and `--warning`, five palette accents and three accent presets adjusted to reach AA; `--accent-contrast` picked by measured contrast for any accent (`theme/contrast.ts`).
- **Check script** `scripts/check-tokens.mjs`, run by `npm run lint`: fails on a literal font size (px, pt, rem), font weight, unitless line height or colour in a stylesheet outside `tokens.css`, a `var(--x)` that nothing defines, and a `:focus`/`:focus-visible` rule that removes the outline without drawing another indicator.
- **Contrast tests** (`theme/tokens.test.ts`): every text token on every surface token, hover and selected backgrounds included, in both themes ≥ 4.5:1; text on solid fills ≥ 4.5:1; accent and focus ring ≥ 3:1; the same for every palette and accent preset.
- **Focus, targets, motion**: menu entries get a visible focus ring, and buttons whose own shadow hid the ring (primary and secondary buttons, send, swatches, selected segments) show it again; small and tiny icon buttons keep their look but get a 32 px hit area; `prefers-reduced-motion` and the in-app "Reduce motion" both stop smooth scrolling too.
- **Roles and names**: popovers holding a menu get `role="menu"` and their entries `role="menuitem"` (`menuitemcheckbox` for switches); the trigger gets `aria-haspopup`/`aria-expanded`; dialogs get `aria-modal`, a name from their heading, a focus trap and focus return; `h()` gives an icon-only button with a `title` the same `aria-label`, so every hand-built icon button is named.
- **Library fixes**: built-in workflows' name, description and steps are catalog text, translated whole; a user's own workflow text is never translated; learning rows show the last review or run as a sentence of its own; "Delete all" in Memories is hidden while there are none; "{0} steps" uses `plural()`.
- New strings in five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `ui/accessibility`: type, weight and line-height tokens; the stylesheet token check; contrast of token pairs in both themes and every palette; visible keyboard focus; 32 px targets; reduced motion; menu and dialog roles; names for icon-only buttons.
- `i18n/app-content`: built-in content shown by the app (built-in workflows) is translated whole; content users wrote is not; a sentence is not glued to a date or count.

### Modified Capabilities

None.

## Impact

- Webview only: `webview/static/styles/tokens.css`, every stylesheet under `webview/styles/app/` with a literal, `webview/static/styles/{search,dictate}.css`; `ui/overlay.ts`, `ui/h.ts`, `ui/ui.ts`, new `ui/a11y.ts` (pure helpers) and `theme/contrast.ts`; `theme/appearance.ts` (accents, `--accent-contrast`); `pages/workflows.ts`, `pages/learning.ts`, `pages/knowledge.ts`, new `pages/builtin-workflows.ts`; new `scripts/check-tokens.mjs`; `package.json` (`lint`).
- `src-tauri/i18n/{catalog,pt,es,fr,de,ar}.json`.
- No Rust, no stored format, no network call. Linux, macOS and Windows alike (CSS and DOM only; the 32 px target and focus ring do not depend on the platform).

## Out of scope

- Spacing, radius and shadow literals (`padding: 6px 10px`): the scales exist, but replacing several thousand values is the design-system work of R8.29 (`design-system-doc`); the check does not enforce them yet.
- A new text-size setting: Appearance already has chat text size and interface zoom (Ctrl+= / Ctrl+-); with every size a token, the zoom scales all text.
- Keyboard-visible tooltips for icon buttons, and visible shortcuts for the model picker (report 04 §2.6): later, with the design-system document.
- The search overlay, dictation and recording windows keep their `--cortex-*` colour tokens; only their font sizes move to the shared scale.
- R2.17 (`home-and-footer-polish`) owns `shell/footer.ts` and `chat/home-view.ts`; R2.12 the Artefactos gallery: neither is changed here beyond tokens in shared stylesheets.
- No data or settings migration (project rule).
