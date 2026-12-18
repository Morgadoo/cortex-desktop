## Context

`webview/pages/app/ui/icons.ts` drew about 92 icons from hand-written stroke paths on a 24-unit grid, 1.7 px stroke, through `icon(name, size)`. About 100 files call it; a few names come from data (settings sections in `src-tauri/src/settings/schema.rs`, tool labels, gallery kinds). Layer: `ui/` (lowest webview layer); the new `ui/icon-glyphs.ts` is data in the same layer.

The owner finds the icons bland and suggested Heroicons. The brief asked for a comparison of nine sets and a pick, judged on fit with a calm, friendly, premium personal assistant, legibility at 16–20 px, completeness (missing icons mean mixing sets), active/filled states, licence (GPL-3.0 redistribution) and size.

## Research (18/12/2026)

Packages were downloaded from npm and checked file by file (licence text, counts, glyph names); repository data from the GitHub API. Contact sheets of 33 key icons at 16/20/24 px, light and dark, on the app's colours, and three in-app mockups (Phosphor, Heroicons, Lucide) are in the session's scratchpad (`icons/sheets/`, `icons/screens/`, `icons/compare/`).

| Set (version) | Licence | Icons | Our 94 names | Style | Active (filled) | Our 94 vendored |
|---|---|---|---|---|---|---|
| Heroicons 2.2.0 (`heroicons`, Nov 2024) — heroicons.com | MIT | 324 × outline 24, solid 24, mini 20, micro 16 | **77**; missing plug (Ligações), sidebar, private chat, voice wave, brain (memory), workflow, branch, pin, checklist (Atividade), quote, 4 table row/column ops, React, spinner, dot | 1.5 stroke, rounded, refined, a little cold | solid for all | 22 KB (77) |
| **Phosphor 2.1.1** (`@phosphor-icons/core`) — phosphoricons.com | MIT | 1,512 × 6 weights (thin, light, regular, bold, fill, duotone) | **94** (row/column delete derived from Phosphor's add glyphs) | regular ≈ 1.5/24 stroke, soft rounded ends, warm and characterful | fill and duotone for all | 32 KB + 7 KB fill |
| Lucide 1.94.0 (`lucide-static`) — lucide.dev | ISC (Feather-derived icons MIT) | ~2,200 names incl. aliases | 94 | 2 px (1.75 tried), rounded; the same family as our current icons, so the least change | none | 14 KB |
| Tabler 3.59.0 (`@tabler/icons`) — tabler.io/icons | MIT | 5,683 outline, 1,376 filled | 94 | 2 px, rounded, technical, busier at 16 px | partial (none for library, plug, code, back, undo, send) | 19 KB |
| Iconoir 7.12.2 — iconoir.com | MIT | 1,383 regular, 288 solid | not mapped (top-5 cut) | 1.5 stroke, quirky | few | — |
| Remix Icon 4.9.1 — remixicon.com | **Remix Icon License v1.0 (Jan 2026)**; package.json still says Apache-2.0 | ~3,200 | — | line and fill pairs | yes | **excluded**: forbids use in a competing icon set and as a logo; those are further restrictions GPL-3.0 §7/§10 does not allow |
| Fluent UI System Icons 1.1.348 (`@fluentui/svg-icons`) | MIT | ~3,000 metaphors × regular/filled × 16–48 px | not mapped | Windows 11 look | yes | — |
| Material Symbols Rounded (`@material-symbols/svg-400` 0.51.0) | Apache-2.0 (compatible with GPL-3.0) | ~3,900 | not mapped | Google/Android look | fill axis | — |
| Hugeicons free 4.5.0 (`@hugeicons/core-free-icons`) | MIT (free tier: stroke-rounded only) | ~6,100 modules | 94 | 1.5 stroke, very round and friendly; small details blur at 16 px | none in the free tier | 68 KB |

## Decisions

### D1. Phosphor, not Heroicons

The owner suggested Heroicons and the brief said to keep it unless another set is clearly better. Heroicons is beautiful, but it lacks 17 of our 94 icons, and they are not marginal: Ligações (a main navigation entry), Atividade, the private chat on the home screen, the voice-mode wave in the composer, memory, branch and pin in the chat header, the sidebar toggle in the top bar. Each would have to be drawn by hand in imitation of Heroicons or taken from another set: the mixing the brief rules out. Its library glyph is a bank building, and it has had no release since November 2024.

Phosphor covers all 94 names, has a fill weight (and duotone) for every glyph, is MIT, and its soft, slightly rounded drawing gives the "piada" the owner missed without looking playful. Lucide was the strongest alternative but is the same family as the current icons (the owner's complaint) and has no filled variants. Tabler has gaps in its filled set and a busier, technical look. Hugeicons free has no filled weight and is twice Phosphor's size.

### D2. Vendor the glyphs, keep the names

`scripts/vendor-icons.mjs` maps our names (by role: `chat`, `settings`, `plug`) to Phosphor's and writes only those glyphs to `ui/icon-glyphs.ts`, formatted by Biome. `@phosphor-icons/core` is a devDependency pinned to 2.1.1; the app ships no icon package. `--check` fails when the generated file is stale. Callers keep their names, so the 100 calling files do not change and parallel branches merge cleanly.

### D3. The filled state is CSS

Many buttons toggle `.active` themselves (canvas preview, diff modes, gallery views) without re-rendering. Rather than a `variant` argument every caller would have to keep in step, an icon with a fill weight carries both drawings and `core/native-chat-app.css` shows the filled one when the element directly holding it is `.active`, `.active-good`/`.active-bad` (the rating thumbs), `[aria-current="page"]` or `[aria-pressed="true"]`. 23 icons have a fill weight: the navigation places, the settings sections and the toggles (thumbs, pin, bookmark, star, eye).

### D4. Two glyphs fixed by meaning

Running steps spun the `wait` clock; they now spin `spinner` (Phosphor's circle-notch). `wait` (hourglass) stays for waiting states (temporary badge, question status). The machine's Pause used `wait`; it now uses `pause`. The private chat (`chatDashed`) becomes Phosphor's ghost: Phosphor has no dashed bubble, and the ghost is the common "leaves no trace" sign.

### D5. No icon-weight setting

Phosphor's regular weight (1 px at 16 px, 1.1 px at 18 px) sits close to the current 1.7/24 stroke and to the interface text. Bold reads heavy next to 14 px text and light too faint on the dark theme; this is not a doubt between two good options, so no setting (owner rule of 17/12 applies to real doubts).

### D6. Right-to-left

`icon-dir` (mirrored by `theme/right-left-languages.css`) now also covers undo, redo, bulleted and numbered lists, checklist, quote and the sidebar toggle, following Material's bidirectionality guidance. Send is an up arrow and stays.

## Risks / Trade-offs

- Phosphor's regular weight is a little lighter than the old stroke at 14 px (chips, xs buttons). Checked in light and dark screenshots; legible.
- A new icon needs the generator. The script's header says how; the icons test fails if a name is used but missing.
- The name scan in the test reads the code's usual shapes (`icon(…)`, `icon: …`, menu and navigation rows, `*ICON*` maps, the Rust settings sections). A new shape would be missed; the test also asserts it still finds over 80 names.
