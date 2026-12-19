## Why

The owner pointed at Glassloom ("Liquid Glass for Rust apps", MIT, by Sumit Sahoo, https://glassloom.cloakyard.com/) and asked what it could bring to Cortex (18/12). Glassloom is built on GPUI, Zed's native GPU UI framework, which replaces the webview: adopting it would mean rewriting the window. Its ideas, though, carry over to CSS: a choice of materials, a foreground that stays readable over any backdrop, a lens-like rim, shared glass surfaces for speed, a softer look when the window is in the background, and less transparency on request. This is package **G3** of the UI polish track that follows G1 (`glass-light`), roadmap phase **R2** (simple and calm interface), beside the rows G1 and G2 in `docs/plano-de-implementacao.md`.

Today the glass has one look, and over a backdrop picture its text can fall well under AA: on a bright picture in the dark theme muted text read at 2.33:1 on the messages' panel (measured in the app, below).

## What Changes

- **Three materials and an intensity.** With Liquid Glass, Settings → Appearance → Material offers "Transparente", "Normal" and "Fosco" (Glassloom's Clear, Regular and Frosted) and an "Intensidade do vidro" slider. Normal at the middle of the slider is the look before. Shown only while the glass material is on, with the material (advanced).
- **Readable over any backdrop.** The window samples the backdrop it painted (a preset's gradients, or the person's picture under its veil) into cells about as wide as the blur, when the backdrop, the theme or the window's size changes, and raises each tint (the messages' panel, the composer, the floating surfaces) to the least opacity at which muted text keeps 4.5:1. Also in the solid material, whose panel over a picture is the same.
- **A bevel at the rim.** A lit band inside the top edge, a shaded one along the bottom and a faint inner glow, scaled with the material's light. Glassloom bends the backdrop with a displacement map; WebKitGTK cannot (see design), so the bend is suggested, not drawn.
- **Fewer glass layers.** An audit found two to four `backdrop-filter` layers on a chat screen, none per button or chip; the one per-cell case, a spreadsheet's sticky header (one blur per column), becomes one opaque surface.
- **A feathered panel (owner, 18/12).** Over a picture, the messages' panel fades in at its sides over 96 px along a smoothstep curve, its tint and blur together, instead of two hard vertical lines.
- **Menus blurred while opening.** A popover no longer fades its own opacity, which stopped WebKitGTK from blurring behind the menu inside it.
- **The window in the background.** On Tauri's focus events the glass catches less light (rim and bevel at 45 %) and its shadow flattens, as native windows do.
- **Reduce transparency.** A new switch in Readability, "Reduzir transparência": menus, dialogs, the composer and the panel over a picture turn opaque, with no blur and no light. The system's `prefers-reduced-transparency` does the same where the engine reports it (WebKitGTK parses the query but matches neither value).

## Capabilities

### New Capabilities

- `ui/glass-materials`: the glass's materials and intensity, the contrast floor over backdrops, the bevel, the inactive window, and reduced transparency.

### Modified Capabilities

None.

## Impact

- Window: `theme/glass-material.ts`, `theme/glass-backdrop.ts`, `theme/glass.ts` (new); `theme/appearance.ts`, `settings/appearance.ts`, `ui/glass-light.ts`, `shell/main.ts`, `shared/tauri.ts`; `static/styles/tokens.css`, `static/styles/glass.css`, `styles/app/ui/frosted-panels-see.css`, `styles/app/canvas/sheets.css`, `styles/app/theme/backdrop-picture-sits.css`, `styles/app/ui/design-system-components.css`.
- Rust: two settings' search keywords in `settings/schema.rs` (and the generated `settings.ts`). No command, no new setting id, no network call, no dependency, no process-wide static.
- Strings: 11 new ones and two changed keyword lists, in the five languages.
- Linux, macOS and Windows: the CSS is the same on WebKitGTK, WKWebView and WebView2; the contrast floors are computed in the page; the focus events are Tauri's on every platform. `prefers-reduced-transparency` matches on macOS and Windows engines that report it; on Linux only the setting turns it on.

## Out of scope

- GPUI itself, and any native or WebGL renderer.
- Real refraction (an SVG displacement map in `backdrop-filter`): WebKitGTK 2.54 parses it and then draws no filter at all, not even the blur beside it.
- Flipping the text to the other theme's colours over a backdrop (see design D3).
- Measuring the live pixels behind a surface (a webview cannot read them); only what the window painted is measured.
