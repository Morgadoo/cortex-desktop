# Design: a11y-typography-tokens

## Context

See proposal.md for why. Current behaviour, `master` at `e5e0bdb`:

- `webview/static/styles/tokens.css` holds the colour tokens per theme (`:root[data-theme]`), and the scales: radius, `--fs-2xs` (11 px) … `--fs-3xl` (30 px), `--space-1..8`, motion, fonts, `--focus-ring`. `theme/appearance.ts → applyAppearance` overrides the surface tokens and the accent at runtime from the chosen palette (`BACKGROUNDS`) and accent (`ACCENTS`), and sets `--accent-contrast` to `#111` only when a hex accent has luminance > 0.45.
- The app's stylesheets (`webview/styles/app/**`, joined in `order.txt` order) and the small windows' (`static/styles/{search,dictate,glass}.css`) mix `var(--fs-*)` with literal sizes; `npm run lint` runs Biome, `check-html-sinks.mjs` and `check-import-cycles.mjs`, nothing on CSS values.
- Focus: `design-system-components.css` removes the outline on `:focus` and draws `--focus-ring` as a box-shadow on `:focus-visible` for buttons, links, tabs and `[tabindex]`; `.menu-item:focus-visible` overrides it with only `background: var(--bg-hover)`. Inputs show an accent border and soft ring.
- Motion: `@media (prefers-reduced-motion: reduce)` and `:root[data-motion="reduced"]` both cut animations and transitions; only the latter stops smooth scrolling.
- `ui/overlay.ts`: `modal()` sets `role="dialog"` only; `popover()` places content and handles keys (`menu-keys.ts`), no roles. `ui/ui.ts → iconButton` sets `aria-label`, but most icon buttons are built with `h('button', { class: 'icon-btn', title })`.
- `core/i18n.ts` translates catalog text exactly first, then by templates; the catalog (`scripts/ui-strings.mjs`) is built from the webview's literals only. Built-in workflows come from Rust (`chat/automation/workflows.rs → builtins`), in English.

## Goals / Non-Goals

**Goals:** a stylesheet can no longer add a literal size, weight or colour, or use an undefined token; every text/surface token pair meets AA in both themes and every palette, pinned by tests; keyboard focus is visible on every control; menus and dialogs expose their roles; every icon-only button has a name; the three Library text bugs are gone.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. Tokens (`static/styles/tokens.css`, shared scales block)

- Sizes: the existing scale. Literal pixel sizes map to the nearest step, never below `--fs-2xs`: 9–11 → `2xs`, 11.5–12 → `xs`, 12.5–13 → `sm`, 13.5–14 → `md`, 15 → `base`, 16–18 → `lg`, 20 → `xl`, 22–24 → `2xl`. `rem` sizes map the same way (×16). `em` and `%` stay: they scale from a tokenized parent.
- Weights: `--fw-regular: 400`, `--fw-medium: 500`, `--fw-semibold: 600`, `--fw-bold: 700`, `--fw-heavy: 800` (exact values: no visual change).
- Line heights: `--lh-none: 1`, `--lh-tight: 1.25` (1.2–1.25), `--lh-snug: 1.35` (1.3–1.35, 1.3em), `--lh-normal: 1.5` (1.5–1.55), `--lh-relaxed: 1.65` (1.6–1.7). A pixel line height stays where it matches a fixed box height (badges).
- Target: `--target-min: 32px`.
- `font:` shorthands with a literal size become `font-size`/`font-weight`/`line-height`/`font-family` longhands with tokens; monospace stacks become `var(--font-mono)`.
- Undefined names: `--card` → `--bg-elevated`, `--muted` → `--text-muted`, `--text-2` → `--text-secondary`, `--text-3` → `--text-muted`, `--hover` → `--bg-hover`, `--surface-2` → `--bg-active`, `--text-xs`/`--text-sm` → `--fs-xs`/`--fs-sm`; `--font-serif` is defined (`Georgia, "Times New Roman", serif`) since the reader uses it. Fallbacks such as `var(--text-muted, var(--muted))` collapse to the token.

### D2. Colour changes

Measured with `theme/contrast.ts` (D4):

| Token / preset | Before | After | Worst pair after |
|---|---|---|---|
| dark `--text-muted` | `#8f8f97` | `#9d9da5` | ≥ 4.5 on every palette's bubble |
| light `--success` | `#059669` | `#047857` | ≥ 4.5 on bubble |
| light `--warning` | `#bb4d00` | `#a34400` | ≥ 4.5 on bubble |
| `--danger-contrast` (new) | white on dark danger 2.9 | dark `#111111`, light `#ffffff` | ≥ 4.5 |
| `--success-contrast` (new) | white on success | dark `#111111`, light `#ffffff` | ≥ 4.5 |
| T3 Code dark accent | `#346bf1` | `#4d7ef5` | ≥ 4.5 on its bg |
| T3 Chat light accent | `oklch(0.5916 0.218 0.584)` | `oklch(0.56 0.218 0.584)` | ≥ 4.5 |
| Teal light preset | `#0f9488` | `#0f766e` (the default teal) | ≥ 4.5 |
| Orange light preset | `#e2570f` | `#c2410c` | ≥ 4.5 |
| Rose light preset | `#e11d48` | `#be123c` | ≥ 4.5 |

Exact values are tuned until the tests pass; the table records the shipped ones. Rules that put `--on-solid` text on `--accent`, `--danger` or `--success` (count badge, agent order badge, recording button, error toast, done check box) use `--accent-contrast`, `--danger-contrast`, `--success-contrast`. `applyAppearance` sets `--accent-contrast` with `readableOn(accent)` (whichever of `#111111` and white reads better), for hex and oklch accents alike. The presentation overlay's two `rgb()` literals become `--presenting-ink` and `--presenting-chip`; `#000` becomes `--media-bg`.

### D3. The token check: `scripts/check-tokens.mjs` (tooling, Node, no dependency)

Reads every `.css` under `webview/styles/app/` and `webview/static/styles/` except `tokens.css`, strips comments, and walks declarations. Fails, printing `file:line` and the rule, on:

1. `font-size` that is not `var(--…)`, `inherit`, `em`/`%`, or a `calc()`/`max()` over tokens; a `font:` shorthand with a literal size.
2. `font-weight` that is a number or `bold`/`normal` (`inherit` allowed).
3. `line-height` that is a unitless literal number (pixel heights allowed, D1).
4. A colour literal anywhere in a value: `#hex`, `rgb[a]()`, `hsl[a]()`, `oklch()`, or a named colour other than `transparent`/`currentColor`/`inherit`. Exception: `hsl(var(--agent-hue) …)`, a colour computed from a per-agent hue set in TypeScript.
5. `var(--name)` with no fallback where `--name` is defined neither in a stylesheet nor set from TypeScript (`setProperty('--name'` or a `'--name':` style key).
6. A selector with `:focus` or `:focus-visible` that sets `outline: none|0` and none of `box-shadow`, `border-color`, `outline-color`, `text-decoration` in the same rule (except the global `:focus { outline: none }` reset, whose `:focus-visible` partner draws the ring, and the composer textarea, whose box draws it on `:focus-within`: both listed in the script with the reason).

Run as the last step of `npm run lint`, and as `npm run check:tokens` alone. Tests: `scripts/check-tokens.mjs --self-test` runs the rules on inline samples (each rule one failing and one passing sample), called by the script's own run so a broken rule fails lint.

### D4. Contrast: `theme/contrast.ts` (layer: theme, pure) and tests

`parseColor` (hex, `rgb()`/`rgba()` both syntaxes, `oklch()`), `over` (alpha compositing), `luminance`, `contrast`, `readableOn`, `AA_TEXT = 4.5`, `AA_UI = 3`.

`theme/tokens.test.ts` imports `tokens.css` as text (esbuild `with { type: 'text' }`; `node-test.d.ts` declares `*.css` modules) and parses the `:root,:root[data-theme="dark"]` and `:root[data-theme="light"]` blocks. Per theme:

- Text ≥ 4.5: `--text`, `--text-secondary`, `--text-muted`, `--accent`, `--accent-strong`, `--danger`, `--success`, `--warning` on `--bg`, `--bg-sidebar`, `--bg-elevated`, `--bg-input`, `--bg-bubble`, `--bg-code`, and `--bg-hover`/`--bg-active` laid over `--bg-elevated` (menus) and `--bg-sidebar` (sidebar rows); `--accent-strong` on `--accent-soft` over `--bg` (tags).
- Fills ≥ 4.5: `--accent-contrast` on `--accent`, `--danger-contrast` on `--danger`, `--success-contrast` on `--success`.
- UI ≥ 3: `--accent` (focus ring, switch on, selection marks) on `--bg`, `--bg-elevated`, `--bg-input`.
- Every palette in `BACKGROUNDS` and theme: the text tokens on its six surfaces; its own accent as text on its `bg` and `elevated`; `readableOn(accent)` on the accent ≥ 4.5. Every preset in `ACCENTS`: as text on the default palette's `bg`, and its readable text on it.
- Whatever else a theme block defines is listed in the test as "not text" so a new token needs a decision.

`theme/contrast.test.ts`: known ratios (black/white 21, `#777` on white ≈ 4.48), rgb and oklch parsing, compositing.

### D5. Focus, targets and motion (stylesheets)

- `.menu-item:focus-visible` keeps the hover background and adds `box-shadow: inset 0 0 0 2px var(--accent)`; the same ring for `.nav-link`, `.conv-link`, `.seg`, `.chip`, `.suggestion` if their own rules override the global one (checked by D3 rule 6 and in the app).
- Small and tiny icon buttons: `:where(.icon-btn) { position: relative }` (lowest specificity, so a button placed absolutely stays so) and `.icon-btn.small::after, .icon-btn.tiny::after { content: ""; position: absolute; inset: min(0px, calc((100% - var(--target-min)) / 2)) }`: the visible size is unchanged and the hit area is 32 px. No icon button uses `::after` today (checked).
- Reduced motion: the media query also sets `scroll-behavior: auto !important`, as the in-app setting does.

### D6. Roles and names: `ui/a11y.ts` (layer: ui, pure helpers) and `ui/overlay.ts`, `ui/h.ts`

- `menuRoles(root)`: if `root` holds a `.menu`, sets `role="menu"` on each `.menu`/`.flyout` list, `role="menuitem"` on `.menu-item` buttons, `role="menuitemcheckbox"` with `aria-checked` on entries holding a switch, `role="separator"` on `.menu-sep`, `role="presentation"` on headings. Pure over the DOM interface; its decision function `menuRoleFor(classes, hasSwitch)` is tested in Node.
- `popover()`: calls `menuRoles(pop)` on open and again from a `MutationObserver` (flyouts fill in later), disconnected on close; sets `aria-haspopup="menu"` (if not set) and `aria-expanded="true"` on the anchor, `"false"` on close.
- `modal()`: `aria-modal="true"`, `aria-labelledby` the first heading (given an id) or `aria-label` from the `modalHeader` title; Tab and Shift+Tab cycle inside the dialog; with no field to focus it focuses the first control; on close the focus returns to the element that had it.
- `h()`: `iconOnlyLabel(tag, attrs, children)` → when a `button` has a `title`, no `aria-label`, and no text child, sets `aria-label` to the title. The i18n layer already translates `aria-label`. Pure decision tested in Node.

### D7. Library fixes

- `pages/builtin-workflows.ts` (layer: pages): `BUILTIN_WORKFLOW_TEXT`, the English name, description and steps of the five built-in workflows as literals, so `ui-strings.mjs` puts them in the catalog and the i18n layer matches them exactly before any template. A test pins the list against `src-tauri/src/chat/automation/workflows.rs` (imported as text, D4's mechanism), so a change in Rust fails until the list follows.
- `pages/workflows.ts`: a user's own workflow name, description and steps get `no-translate`; built-in ones stay catalog text; `${n} steps` → `plural()`; the delete confirmation gets its body text.
- `pages/learning.ts`: "Last review: {0}." and "Last run: {0}." become their own sentences in their own element.
- `pages/knowledge.ts`: "Delete all" is hidden while there are no memories.

## Risks / Trade-offs

- Rounding 12.5 px to 13 and 9–10 px to 11 makes a few labels slightly larger; badges with a fixed box are checked in the app.
- `--card` mapping to `--bg-elevated` gives a few cards a background they never had (the rule meant one); checked in the app in both themes.
- The MutationObserver in an open popover costs little (popovers are small and short-lived).
- Changing palette accents alters three user-visible colours slightly; they now read at AA.
