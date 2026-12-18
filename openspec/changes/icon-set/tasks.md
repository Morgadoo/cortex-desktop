## 1. Research and pick

- [x] 1.1 Compare Heroicons, Phosphor, Lucide, Tabler, Iconoir, Remix, Fluent, Material Symbols Rounded and Hugeicons: licence, count, coverage, style, filled variants, size (design table)
- [x] 1.2 Contact sheets of 33 key icons at 16/20/24 px, light and dark, for the current set and the top five
- [x] 1.3 In-app mockups for Phosphor, Heroicons and Lucide; side-by-side comparison with the current icons
- [x] 1.4 Pick Phosphor and justify it against the owner's suggestion (design D1)

## 2. Adopt

- [x] 2.1 `scripts/vendor-icons.mjs` and the pinned devDependency `@phosphor-icons/core` 2.1.1; generate `ui/icon-glyphs.ts` (94 icons, 23 filled)
- [x] 2.2 `ui/icons.ts` draws the vendored glyphs on the 256 grid; same names and API
- [x] 2.3 Filled state through the icon CSS (design D3)
- [x] 2.4 `spinner` for running steps, `pause` for the machine's Pause (design D4)
- [x] 2.5 Right-to-left mirroring for undo, redo, lists, quote, sidebar (design D6)
- [x] 2.6 THIRD-PARTY-NOTICES.md: Phosphor's MIT licence

## 3. Tests and checks

- [x] 3.1 `ui/icons.test.ts`: every icon name used in the webview and the Rust settings sections exists; glyphs are path data; filled glyphs belong to known icons
- [x] 3.2 No new interface text; labels and `aria-label`s unchanged
- [x] 3.3 Before and after screenshots of the key screens, light and dark
- [x] 3.4 CONTRIBUTING "Before you push" checks, `node scripts/vendor-icons.mjs --check`, `LC_ALL=C scripts/generate-types.sh --check` and `openspec validate icon-set --strict`
