## Context

Checked against master at bb3a9cbe, after `motion-and-streaming` (#172):

- Every wait drew `.dots`: two 5 px squares in the accent colour hopping (`chat/composer.css`), in 28 places: the status line, the sidebar's running chats and code tasks, panels loading, the canvas building, dictation. A running step and a running sub-agent spun the `spinner` icon (`step-icon spin`).
- The status line counted from the first second ("Working · 0s", a `setInterval` in `transcript.ts`). Before the first token it said "Working", the same as between two steps.
- `@keyframes shimmer` is defined once since #172; the report's duplicate is gone.
- Copy on an answer and on a code block swapped the icon for a check for 1.2 s with no motion; the user's message and the writing block's "Copy" gave no feedback at all (the writing block toggled a class nothing styled). Send and Stop are two buttons drawn in turn with no transition. Pressing a button already scales it to 0.97 (`ui/t3-code-control.css`).
- Lists (Biblioteca's search, the artifact gallery) show "Loading…" in text; gallery thumbnails are empty boxes until they load.
- The page starts empty: the shell is appended, then chats, agents and models load before the first full draw.

The reference is the generativeloaders.com "Activity loader" grid (MIT, Kasturi Khanke; React and framer-motion): 18 monochrome glyphs. The novo3d logo ("x-graded" in the owner's design files, `splat-logo.js`, read as data only): a 48-unit box, every ellipse tilted −30°; an outer dotted ring (rx 21, ry 11.2, dash 0.6/2.2, 40 % opacity), a dashed ring (rx 14, ry 7.5, dash 1.4/2.4) stroked with a five-stop gradient from bottom left to top right (teal, sky, lavender, pink, yellow), a solid white core ring (rx 7, ry 3.8, width 2) over a soft lavender-to-blue core and a white radial glow, and two dots at the ends of the outer ring's major axis: teal upper right, yellow lower left.

## Goals / Non-Goals

Goals: one calm loader per kind of wait, the same everywhere; the novo3d mark as the signature wait; nothing that costs frames while streaming or moves the layout; a readable still state for each Animations level; the feedback of P3's micro-interactions 4–6. Non-goals: the proposal's out-of-scope list.

## Decisions

### D1. Six kinds, chosen for Cortex, drawn by us
Of the 18 variants: **Glyph** (the dot grid, as diamonds with a diagonal wave; Matrix is the same grid without the wave), **Dot pulse**, **Orbit**, **Signal**, **Halo**, and **Count up** as text, plus the owner's **Sigma**. Chomp, Snake and Domino read as playful (the report said so); Ripple, Vortex and Pixel drift are the Halo and the grid again at more cost; Rotor, Spark, Fold, Gravity and Aperture say nothing a wait needs. Our own code in CSS and SVG: the reference is React with framer-motion, so nothing of it is ported and no MIT notice is needed (the module names it as inspiration).

### D2. One module draws, one file decides
`ui/loader.ts` (layer `ui`) has `loader(kind, size)`, `elapsed(start)`, `skeleton()` and `waitForImage()`; it knows nothing of the app's states. `ui/activity.ts` (layer `ui`) is the vocabulary: `ActivityState` (`waiting`, `thinking`, `tool`, `task`, `loading`, `machine`, `audio`) → kind and size, `loaderFor()` (pure, tested) and `activity(state)`. Call sites name a state, never a kind, so the mapping changes in one place.

| State | Where | Kind, size |
|---|---|---|
| `waiting` | status line before the first token: "A pensar…" | Sigma, 32 px |
| `thinking` | a running thought (group title, step row), the status line between steps, a pending tool call, compaction, a model writing elsewhere (compare, skills, instructions preview) | Glyph, 16 px |
| `tool` | a running step and a running call of a run, a running sub-agent step, the canvas building, an MCP view waiting, an image or video being made | Orbit, 16 px |
| `task` | a running chat in the sidebar, a code task's "Working" badge (sidebar, board, Code home), Atividade's running rows, a running sub-agent | Dot pulse, 10–15 px |
| `loading` | panels and menus fetching (changes, usage, reader, link card, profile, welcome's key check, settings) | Dot pulse, 16 px |
| `machine` | an agent's machine building or starting (its badge), its screen connecting | Halo, 12–16 px |
| `audio` | dictation being transcribed, speech being prepared | Signal, 16 px |

The words beside a loader keep saying what happens; the loader is decorative (`aria-hidden`) and the live answer keeps `aria-busy` and the polite "Answer ready" announcement of #172.

### D3. The status line and the live group
Before the first token the line says "Thinking…" (`statusOf` → `waiting`) with the medium Sigma; between steps it says "Working" with the Glyph. The phrase shimmers (the existing `.shimmer`). The count joins only after 10 s, as "· 12s", ticking by itself, so the line is not redrawn each second. A live activity group's title shimmers; when its last member is a thought (which has no step row of its own, D8 of #172) the title carries the Glyph. A running step row shows the Orbit where its icon goes, and its time as before.

### D4. Setting "Indicator style": a doubt becomes a setting
Per-state loaders are the recommended default; a person who finds several kinds busy, or who wants the brand mark everywhere, can choose one. Schema setting `indicator-style` (Appearance, advanced, choice `auto|glyph|pulse|orbit|signal|halo|sigma`, default `auto`), kept in `cortex.readability` (`Readability.indicator`) as Animations is, applied as `:root[data-loader]` and read by `ui/activity.ts` as `ui/motion.ts` reads `data-motion`. The row shows each choice as a button with its own loader moving. One kind everywhere keeps each place's size (the Sigma keeps the 32 px "waiting"); the startup splash stays the Sigma, as a brand mark rather than an indicator. No migration (config rule).

### D5. Motion only by transform, opacity and dash offset
Every glyph is a fixed `--ld-size` square with `contain: layout paint style`, so it cannot move the line around it. The marks animate `transform` and `opacity` only. The Sigma's rings animate `stroke-dashoffset` on paths with `pathLength="100"` and a whole number of dash periods (18 and 36), so the dashes run along the ellipse with no seam and stay elliptical; the dots orbit by CSS transforms: the group squashes the circle into the ellipse, an inner group turns, and the dot turns back and unsquashes, so it stays round (no SMIL, so the motion levels still it like everything else). The core breathes on scale and opacity (4.8 s), the dashed ring runs in 9 s, the dotted ring drifts the other way in 12 s, the dots orbit in 14 s. A dash offset is a repaint of the SVG's own box, the price of keeping the dashes elliptical; the large Sigma only shows while nothing streams (the splash), the 32 px one only before the first token. The count is the only timer: one `setInterval` for every count on the page, idle while the window is hidden, stopped when no count is left.

### D6. Still states per Animations level
Reduced: each glyph shows a still pose that still reads as "working" (the grid as a checker, the bars rising, the halo with a tail, the orbit's dot on its ring, the Sigma as the logo itself), and the whole loader breathes on opacity (1.6 s). Off: the same poses and nothing breathes; the words carry the state. Skeletons lose their sheen in both, and in high contrast.

### D7. Sigma's palette and sizes
Tokens `--sigma-*` in `tokens.css`. Dark (the default, as the theme tokens are) follows the dark export: white core ring, white glow. Light follows the transparent export: the same white ring held by a lavender glow, and dots a step deeper (teal 400, amber 500) so they stay visible on a light page. Detail by size: up to 24 px only the ring (in the text colour, 4 units wide) and the two orbiting dots; up to 95 px everything, with thicker lines and, on a light page, an indigo core ring so it reads at 32 px; from 96 px the full logo. Glass changes nothing: the mark sits on whatever surface is there.

### D8. Skeletons, pictures and the splash
`skeleton({ lines })` and `skeleton({ cards })` replace "Loading…" in Biblioteca's search and the artifact gallery; they fade in after 300 ms, so a quick load shows nothing, and say "Loading…" to screen readers once (`role="status"`). `waitForImage()` greys a gallery or outputs thumbnail with a slow opacity pulse until it loads or fails. The splash (`shell/main.ts`) shows the 128 px Sigma on the page colour while chats, agents and models load; it fades in after 250 ms, leaves with the exit of #172, and is removed at once when the start took less than that.

### D9. Micro-interactions
`showCopied(button, size)` in `ui/motion.ts`: the icon becomes a check that turns in (opacity and a small scale and turn, 120 ms), a worded button says "Copied", the accessible name says "Copied", and after 1.5 s it is as it was; a second click restarts the wait. Used by every copy button in the answer, the message and code and writing blocks (the link card's copy keeps its toast). The composer marks its action button `morph` only when it changes kind (Send ⇄ Stop ⇄ Dictate), so typing does not replay it. Step rows brighten their title, icon and hint under the pointer. Press feedback already exists. Reduced motion keeps the fades without the turn and scale (`--motion-distance`).

### D10. Measuring with tasks beside the stream
`cortexPerf.replay({ parallel: 4 })` lists four fake chats in the sidebar (`ReplayHost.background`), starts a turn in each and sends each a piece every frame while the open chat streams, then drops them. Compared on the same machine with the master build (#172's harness plus this option): see the task 4.2 numbers in `tasks.md`.

## Platforms

CSS animations, inline SVG gradients, `pathLength`, `stroke-dashoffset` animation, `transform-box: fill-box`, `contain` and `color-mix()` work in WebKitGTK (Linux), WKWebView (macOS 14+) and WebView2 (Windows). The page's CSP forbids inline style attributes, so sizes and indices go through the CSSOM (`style.setProperty`) and the gradients' colours through classes.

## Approval and sandboxing

Nothing here runs commands, reads files or lets a model act.

## Risks / Trade-offs

- A setting most people will not open: it is advanced, and Automático is the recommended look.
- Brand colours in an otherwise monochrome interface: limited to the Sigma, which shows before the first token and at startup.
- `stroke-dashoffset` repaints: bounded to two small paths, never during streaming text.
