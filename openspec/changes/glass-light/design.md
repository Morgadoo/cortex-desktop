## Context

The design source is the study `glass-magic-proposal.md` (18/12) and its prototype `~/.cache/cortex-agents/glass/prototype/` (v2, approved by the owner). The study measured each touch in WebKitGTK 2.54 (the app's engine) with a GPU, a software renderer and no compositing. Today glass.css gives floating surfaces a tint, a blur and a static rim (`--glass-*` tokens). The motion system (#172) sets `html[data-motion]` to full, reduced or off and the duration tokens.

## Goals / Non-Goals

Goals: the four touches of G1 (ambient, rim, hover, working glow) in both glass themes; nothing moves or glows at rest; no worse p95 frame gap while streaming; text AA on the worst stack. Non-goals: G2 (sidebar), the ignition burst, GPU detection, any new setting.

## Decisions

**D1. CSS only for the look, one small module for the pointer.** The study measured the WebGL glow at the same look and cost as CSS, plus a GL context to manage; it is dropped. Everything visual lives in `glass.css` under `html[data-material="glass"]`; colours are tokens in `tokens.css` (the only file with colour literals), per theme. `ui/glass-light.ts` (layer: `ui/`, imported by `shell/main.ts` and `chat/composer`) holds the pointer light and the page states.

**D2. Ambient light is a background of `.main`.** Two radial gradients with several stops (no 8-bit rings) on `.main:not(.has-backdrop)`, painted once. No `filter: blur` (measured: without compositing it halved the frame rate near it). A picture backdrop is its own light, so no ambient there. The study's third light (near the composer while working) would need a layer under the content of `.main`, which means a new stacking context for the whole column; left out.

**D3. Rim light on `::before`, written only near an edge.** The ring is a `::before` with `padding: 1.5px` and a `mask-composite: exclude` mask, so only the edge shows; two radial gradients at `--mx/--my`, opacity `--near`. `.composer-box` and `.modal` become `position: relative` under glass (nothing inside them is positioned against an outer box; checked in the app). On a popover the ring takes `--radius-lg`, the menus' radius. The sheen inside the glass from the prototype is dropped: the composer's `::after` is taken by the vim mode badge, and on a popover it would have to sit over the menu's text. `--hx` and `--hy` (the hover light, drawn by the row itself) are registered with `@property … inherits: false`, so a write restyles the row and not what is inside it. The rim's `--mx`, `--my` and `--near` cannot be: WebKitGTK 2.54 gives a `::before` only the initial value of a non-inherited property, even with an explicit `inherit` (tried in the app: `--near` 0.72 on the box, 0 on its `::before`). They inherit, so a write restyles the surface's content; to keep that rare, the script writes them only while the pointer is within 90 px outside the surface or within 160 px of its edge inside it (fading out over the last 40 px). Deeper inside a large dialog the rim's light (about 150 px from the pointer) reaches no edge, so nothing visible is lost. This deviates from the prototype, which wrote them everywhere.

**D4. One listener, one frame, reads before writes.** A passive `pointermove` on the document stores the position and asks for one `requestAnimationFrame`; more moves before it do nothing. The frame skips if less than 32 ms passed since the last (30 updates a second: the study measured 33 % CPU against 49 % at 60/s with the same look), reads every surface's rectangle, then writes the variables, so there is no layout between writes. Only surfaces within reach (D3) or that were lit get writes. The hovered element (`closest()` of a fixed list of row, entry, card and quiet-button classes on `pointerover`) gets the class `hover-lit` and `--hx/--hy`; its CSS adds a radial `background-image` over its own hover fill. `pointerleave` on the page darkens every rim.

**D5. The working state is the composer's.** `Composer.renderBar()` already decides between Send and Stop from `running()` (the visible chat has a live turn without an error: streaming or a tool running); it now also sets `html.ai-working`. The live answer's `aria-busy` is per turn, while the glow is per window, so the composer's state is the better source. `html.ai-paused` is set while the document is hidden or the window has lost focus, which pauses both loops.

**D6. The glow is composited.** A still conic gradient (accent, blue, violet) in a square larger than the composer turns with `transform: rotate` inside a still, masked 1.5 px ring (`overflow: hidden`); a still double `box-shadow` behind the box changes only its opacity (3.2 s breath). The animation exists paused from the start and runs only under `html.ai-working`, with `will-change` only then. Measured in the study: with a GPU, +0 to +5 points over the indicators that already run while streaming.

**D7. Motion, access and engines.** Full: everything. Reduced (also Automático with `prefers-reduced-motion`): still ring at 80 % and still bloom at 60 %, no pointer light. Off: no glow; the motion package's still indicator says it. `data-blur="off"` (no compositing: every repaint costs a core): still ring, no pointer light. `data-contrast="high"` and `prefers-reduced-transparency`: no light at all. Solid: nothing changes. No new setting: the Animations setting covers it (owner rule "doubt becomes a setting" considered; there is no second valid behaviour to offer).

**D8. Contrast.** `tokens.test.ts` measures text, secondary and muted text on the worst stacks in both themes: both ambient fields at their peak together; the composer's tint over them; the bloom 8 px under the composer (the disclaimer's padding), with the shadow's Gaussian fall-off (erfc); a hovered row (hover fill + hover light at its peak) over the menu and sidebar surfaces.

## Risks / Trade-offs

- A software renderer with compositing (llvmpipe) still runs the loop at a high CPU cost; the study's backend detection (`cortexGpu`) is left for later, and the glow runs only while the AI works.
- `:not(a, b)` with a selector list and `@property` need WebKit 2.54+, WebView2 and current WKWebView, which the app targets.
- A popover whose content is not a menu takes the menu's radius for its ring.

## Verification

Unit tests (`ui/glass-light.test.ts`, `theme/glass.test.ts`, `theme/tokens.test.ts`); screenshots before and after in glass light, glass dark and solid (composer idle, while streaming, menu open, dialog open) on a private Xvfb with a fresh profile and the test model; `cortexPerf.replay({ tps: 80 })` frame gaps before and after in glass dark (glow on), solid dark and glass light.

### Results (18/12, debug build, Xvfb 1440×900 with the DMA-BUF renderer, so the blur is drawn)

- Frame gap while streaming (`cortexPerf.replay({ chars: 20000, tps: 80 })`, glass dark, glow on, four runs per session, before and after interleaved): p95 25 and 22.5 ms before, 19 and 19 ms after; p50 17 ms in all. Not worse; the spread between runs (19–39 ms) is the machine's load, not the glow.
- Contrast measured from the screenshots, `--text-muted`: dark 6.58:1 at the ambient peak and 6.81:1 under the bloom (7.0 before); light 5.29:1 under the bloom and 5.51:1 beside it. The test's worst stacks: dark hovered row 4.75:1, light 5.3:1 under the bloom.
- Animations levels in the app while streaming: Completas runs the spin and the breath; Reduzidas has no animation, ring at 0.56 and bloom at 0.6; Desligadas does not display the glow; a window blur pauses the loop; the ring fades to 0 when the answer ends.
