# Tasks: glass-materials

## 1. Spikes and audit (D4, D5, D7)

- [x] 1.1 WebKitGTK 2.54 (MiniBrowser): `backdrop-filter: url(#feDisplacementMap)`, alone and after a blur; `filter: url()` on a copy; `color-mix()` with `calc()`/`min()`; `blur(calc())`; `prefers-reduced-transparency`
- [x] 1.2 Count the `backdrop-filter` layers on screen in the app (chat, menu open, picture) and in the stylesheets

## 2. Materials, floors, bevel, inactive window, reduced transparency (D1–D8)

- [x] 2.1 `theme/glass-material.ts`: materials, intensity, levels, `tintFloor`, page model, prefs, `applyGlassLevels`
- [x] 2.2 `theme/glass-backdrop.ts`: preset and picture grids, cover crop, veil, regions, floors
- [x] 2.3 `theme/glass.ts`: `refreshGlass` (picture decoded once, halving steps), `installGlass` (resize, system query, Tauri focus); `theme/appearance.ts` calls it; `shell/main.ts` installs it; `shared/tauri.ts` `onWindowFocus`
- [x] 2.4 tokens.css: tints and blur from the levels; `--glass-lit`, bevel tokens, inactive tokens; reduced transparency with no blur; the panel's opacity
- [x] 2.5 glass.css: `--glass-edge` (rim and bevel); the rim light scaled by `--glass-lit`; reduced transparency in every opaque rule and light gate; the media blocks replaced by the attribute
- [x] 2.6 Settings: the materials and the intensity slider in the Material card with Liquid Glass; "Reduce transparency" in Readability; swatches; the two settings' keywords (`schema.rs`, `generate-types`)
- [x] 2.7 sheets.css: the sticky header opaque, not a blur per column
- [x] 2.8 The panel over a picture feathers at its sides (smoothstep, 96 px, one mask), compared with linear, smootherstep and sine at 64 and 96 px in the app
- [x] 2.9 The popover moves and its children fade, so the menu inside keeps its blur while opening; test

## 3. Tests and strings

- [x] 3.1 `theme/glass-material.test.ts`; `theme/glass.test.ts` (opaque rules, no SVG filter, reduced transparency, no per-item blur); `theme/tokens.test.ts` reads the fallback opacity; `ui/glass-light.test.ts` (reduced transparency)
- [x] 3.2 `node scripts/ui-strings.mjs`; the new strings and the changed keywords in pt, es, fr, de and ar; `npm run check:i18n`

## 4. Checks

- [x] 4.1 App on a private Xvfb with a fresh HOME: before and after in glass dark and light on no picture, bright, busy and dark pictures, and solid; contrast report; picker; inactive window; reduced transparency; layer audit; `cortexPerf.replay` with four chats, interleaved before and after; a video
- [x] 4.2 Plan row G3
- [x] 4.3 CONTRIBUTING "Before you push", `check-tokens`, `check:i18n`, `measure-plan --check`, `LC_ALL=C generate-types --check`, `generate-commands --check`, `openspec validate glass-materials --strict`
