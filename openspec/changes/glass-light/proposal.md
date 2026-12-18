## Why

The glass material looks solid: a blur of a flat colour is the same flat colour, so there is nothing for the glass to bend. The owner asked for glass that feels "magic, attentive, aware" (18/12) and approved version 2 of the prototype in the study `glass-magic-proposal.md` (package **G1, "Vidro com luz"**): subtle and soft, with no grain or noise and no WebGL. This is the UI polish track that follows the motion system (`motion-and-streaming`, #172), roadmap phase **R2** (simple and calm interface; the row G1 in `docs/plano-de-implementacao.md`).

## What Changes

- **Ambient light (glass only).** A still field of the accent (about 5 %) at the top right of the main column and a violet (about 4 %) at the bottom left. Painted once; it never moves. Not drawn over a backdrop picture.
- **Rim light.** The composer, popovers (menus) and dialogs get a 1.5 px ring that lights up where the pointer is nearest, from 90 px away.
- **Hover light.** Sidebar rows, menu entries, cards and quiet buttons are lit from the pointer (3 % to 4 %) on top of their usual hover fill.
- **The AI is working.** While the visible chat's answer runs (streaming or a tool), a thin ring of the accent and two neighbours travels round the composer (4.2 s a turn) and a soft bloom breathes behind it. It stops where it is while the window is hidden or in the background.
- **Motion and access.** The "Animações" setting governs it: Completas moves; Reduzidas shows a still ring and bloom and no pointer light; Desligadas draws no glow. Automático follows `prefers-reduced-motion`. High contrast and `prefers-reduced-transparency` light nothing; without a drawn blur (no compositing) the ring stands still and the pointer light is off.
- **Solid material: unchanged.**
- One `pointermove` listener for the whole window, at most one animation frame per move and 30 updates a second, reading rectangles before writing CSS variables.

## Capabilities

### New Capabilities

- `ui/glass-light`: the ambient, rim and hover light of the glass material and the glow round the composer while the AI works.

### Modified Capabilities

None.

## Impact

- Window: `static/styles/glass.css`, `static/styles/tokens.css`, `ui/glass-light.ts` (new), `chat/composer/composer.ts` (the glow's element; the working state), `shell/main.ts` (installs the light).
- Tests: `ui/glass-light.test.ts` (new), `theme/glass.test.ts`, `theme/tokens.test.ts`.
- No Rust change, no new setting, no new string, no dependency, command, network destination or process-wide static.
- Linux, macOS and Windows alike: WebKitGTK, WKWebView and WebView2 all have `backdrop-filter`, `mask-composite` and `@property`. Where WebKitGTK draws no blur (no compositing) the loop is still, as measured in the study.

## Out of scope

- G2: reordering the sidebar's tabs and resizing the sidebar (a separate package).
- The "ignition" burst on send, and a third ambient light near the composer while the AI works (kept for later; the ring and bloom already say it).
- Detecting a software renderer (`window.cortexGpu`) and a frame-time safety net; until then the no-compositing case (`data-blur="off"`) is the fallback.
- Grain, SVG refraction and a WebGL glow: rejected in the study.
