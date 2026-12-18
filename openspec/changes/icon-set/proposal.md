## Why

Roadmap phase **R2 (simple and polished by default)**, at the owner's request of 18/12/2026 ("estes ícones não estou a gostar muito… sem piada"; he suggested Heroicons and asked for an analysis of icon libraries). Today `ui/icons.ts` holds about 92 hand-drawn stroke paths: they work, but they read as generic, a few are crude at 16 px (settings, library, the dashed chat), and there is no filled state for the selected place.

## What Changes

- The interface draws its icons from **Phosphor Icons 2.1.1** (MIT), regular weight, with the fill weight for the selected place and pressed buttons. The choice and the comparison with eight other sets are in design.md.
- Only the glyphs we use are vendored: `scripts/vendor-icons.mjs` copies them from the pinned devDependency `@phosphor-icons/core` into `ui/icon-glyphs.ts`. No icon package ships at run time.
- `icon(name, size)` keeps its API and names. An icon with a fill weight carries both drawings; the icon CSS shows the filled one under `.active`, `aria-current="page"` and `aria-pressed="true"`.
- Two new names: `spinner` (running steps spin a real spinner, not a clock) and `pause` (the agent machine's Pause).
- Right-to-left: undo, redo, lists, quote and the sidebar toggle now mirror too, beside back and forward.
- A test checks that every icon name used in the code exists in the set.
- THIRD-PARTY-NOTICES.md carries Phosphor's licence.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `ui/appearance`: icons come from one vendored set; the selected place shows a filled icon; directional icons mirror.

## Impact

- Webview only: `ui/icons.ts`, `ui/icon-glyphs.ts` (generated), the icon CSS in `core/native-chat-app.css`, two callers' icon names (`chat/transcript.ts`, `pages/machine-control-model.ts`).
- package.json gains a pinned devDependency; biome.json formats the new script like the other scripts.
- Same on Linux, macOS and Windows (SVG in the webview).

## Out of scope

- The app logo, tray icons and bundle icons (`src-tauri/icons/`), connector logos, favicons and agent avatars (initials or emoji).
- Choosing new metaphors for places (for example a robot for Agentes): every current name keeps its meaning.
- An icon-weight setting. Phosphor's regular weight matches the text at 14–15 px; the other weights were not judged worth a setting (see design D5).
