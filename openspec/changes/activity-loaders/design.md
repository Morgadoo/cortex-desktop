## Context

Checked against master at bb3a9cbe, after `motion-and-streaming` (#172):

- Every wait drew `.dots`: two 5 px squares in the accent colour hopping (`chat/composer.css`), in 28 places: the status line, the sidebar's running chats and code tasks, panels loading, the canvas building, dictation. A running step and a running sub-agent spun the `spinner` icon (`step-icon spin`).
- The status line counted from the first second ("Working · 0s", a `setInterval` in `transcript.ts`). Before the first token it said "Working", the same as between two steps.
- `@keyframes shimmer` is defined once since #172; the report's duplicate is gone.
- Copy on an answer and on a code block swapped the icon for a check for 1.2 s with no motion; the user's message and the writing block's "Copy" gave no feedback at all (the writing block toggled a class nothing styled). Send and Stop are two buttons drawn in turn with no transition. Pressing a button already scales it to 0.97 (`ui/t3-code-control.css`).
- Lists (Biblioteca's search, the artifact gallery) show "Loading…" in text; gallery thumbnails are empty boxes until they load.
- The page starts empty: the shell is appended, then chats, agents and models load before the first full draw.

The reference is the generativeloaders.com "Activity loader" grid (MIT, Kasturi Khanke; React and framer-motion): 18 monochrome glyphs. The owner pointed at Orbit, Matrix, Glyph, Pixel drift, Dot pulse, Vortex and Halo, and asked for one colour that follows the theme and accent, readable at 16 px, with loops where things line up and follow a pattern. The novo3d logo ("x-graded" in the owner's design files, `splat-logo.js`, read as data only): a 48-unit box, every ellipse tilted −30°; an outer dotted ring (rx 21, ry 11.2, dash 0.6/2.2, 40 % opacity), a dashed ring (rx 14, ry 7.5, dash 1.4/2.4) stroked with a five-stop gradient from bottom left to top right (teal, sky, lavender, pink, yellow), a solid white core ring (rx 7, ry 3.8, width 2) over a soft lavender-to-blue core and a white radial glow, and two dots at the ends of the outer ring's major axis: teal upper right, yellow lower left.

## Goals / Non-Goals

Goals: one calm loader per kind of wait, the same everywhere; the novo3d mark as the signature wait; nothing that costs frames while streaming or moves the layout; a readable still state for each Animations level; the feedback of P3's micro-interactions 4–6. Non-goals: the proposal's out-of-scope list.

## Decisions

### D1. Five SVG loops on the mark's ellipse; Deriva by default
Every loader draws in `currentColor`, so it follows the theme, the accent and high contrast; no brand colours. The five are loops on the novo3d mark's ellipse (tilted −30°, minor axis 52 % of the major), so the family reads as Cortex's own. Each period is 1.8–4 s:

- **Deriva** (Pixel drift), the owner's pick and the default: the dots leave a grid, form the orbit, turn once and settle back. 4 s. Small build: nine dots in a 3×3 grid, bigger, on a rounder orbit, so it reads at 14–16 px.
- **Órbita** (Orbit + Dot pulse): a comet of dots runs round the ellipse; the centre swells as it passes in front. 1.8 s.
- **Sincronia** (Vortex): three bodies at 3, 2 and 1 turns a cycle, each at a constant speed, so none ever stops; they line up in passing at the end of the cycle and the loop has no seam. 3.2 s. (An eased version that paused as they aligned was dropped: it looked stuck.)
- **Matriz** (Matrix + Glyph): a grid of dots draws the ellipse and a wave of light goes round it. 2 s.
- **Sigma**: the mark in one colour: a ring, a dashed orbit and two opposite dots moving in step. 3 s.

At 24 px or less each has a simpler build (fewer dots, bolder strokes). Speech keeps four CSS bars: they mean a voice, not a wait. The rest of the grid (Ripple, Spark, Rotor, Chomp, Snake, Fold, Gravity, Domino, Aperture) is playful or repeats these. Our own code: the reference is React with framer-motion, so nothing of it is ported.

### D2. One module draws, one file decides
`ui/loader.ts` (layer `ui`) has `loader(kind, size)`, `elapsed(start)`, `skeleton()` and `waitForImage()`; it knows nothing of the app's states. `ui/activity.ts` (layer `ui`) is the vocabulary: `ActivityState` (`waiting`, `thinking`, `tool`, `task`, `loading`, `machine`, `audio`) → size, `loaderFor()` (pure, tested) and `activity(state)`. Call sites name a state, never a kind. Every state shows the chosen loading animation except `audio`, which shows the bars.

| State | Where | Size |
|---|---|---|
| `waiting` | status line before the first token: "A pensar…"; the startup splash at 128 px | 20 px |
| `thinking` | a running thought (group title, step row), the status line between steps, a pending tool call, compaction, a model writing elsewhere (compare, skills, instructions preview) | 16 px |
| `tool` | a running step and a running call of a run, a running sub-agent step, the canvas building, an MCP view waiting, an image or video being made | 14–16 px |
| `task` | a running chat in the sidebar (in the accent, so it cannot pass for the row's grey "More" dots), a code task's "Working" badge (12 px), Atividade's running rows, a running sub-agent | 12–15 px |
| `loading` | panels and menus fetching (changes, usage, reader, link card, profile, welcome's key check, settings) | 16 px |
| `machine` | an agent's machine building or starting (its badge), its screen connecting | 12–16 px |
| `audio` | dictation being transcribed, speech being prepared: the bars | 16 px |

The words beside a loader keep saying what happens; the loader is decorative (`aria-hidden`) and the live answer keeps `aria-busy` and the polite "Answer ready" announcement of #172.

### D3. The status line and the live group
Before the first token the line says "Thinking…" (`statusOf` → `waiting`) with the loader at 20 px; between steps it says "Working" with it at 16 px. The phrase shimmers (the existing `.shimmer`). The count joins only after 10 s, as "· 12s", ticking by itself, so the line is not redrawn each second. A live activity group's title shimmers; when its last member is a thought (which has no step row of its own, D8 of #172) the title carries the loader. A running step row shows it where its icon goes, and its time as before.

### D4. Setting "Loading animation", in plain sight
The owner chose Deriva and asked for the other four as a choice in Appearance, not hidden in Advanced. Schema setting `loading-animation` (Appearance, basic, choice `drift|orbit|sync|matrix|sigma`, default `drift`), kept in `cortex.readability` (`Readability.indicator`) as Animations is, applied as `:root[data-loader]` and read by `ui/activity.ts` as `ui/motion.ts` reads `data-motion`. The row shows each choice as a button with its own animation moving at 24 px. A per-state mapping (a different loader for thinking, tools and tasks) was built first and dropped: one animation everywhere reads calmer and is what the owner picked. No migration (config rule).

### D5. One clock, only when it shows
The loops are drawn by one `requestAnimationFrame` for the whole page (`ui/loader.ts`): it sets a few attributes per dot (radius, opacity, position, three decimals) and nothing else, inside a fixed `--ld-size` box with `contain: layout paint style`, so a loader can never move the line around it. The clock runs only while the window is visible, the Animations level is full and at least one loader is on screen (an `IntersectionObserver`); a loader taken out of the page leaves at the next frame; with none left it stops. CSS cannot ease dots from a grid onto an ellipse, or keep three bodies on one ellipse at 3:2:1, which is why this is code. The speech bars are CSS on `transform` and `opacity`. The count is the only timer: one `setInterval` for every count on the page, idle while the window is hidden, stopped when no count is left. Measured with the stream and four chats beside it (D10, task 4.2).

### D6. Still states per Animations level
Reduced: each loop draws one still frame (`REST`: Deriva's dots on the orbit, Órbita's comet with its tail, Sincronia's bodies apart, Matriz's wave on one side, Sigma's dots at the ends of its axis) and the clock does not run; the bars show a rising pose; every loader breathes on opacity (1.6 s). Off: the same frames and nothing breathes; the words carry the state. A change of level stills or restarts them at once. Skeletons lose their sheen in both, and in high contrast.

### D7. The mark in one colour
Sigma keeps the mark's geometry (ring, dashed orbit, two opposite dots) and drops its colours: ring and dots in `currentColor`, the core a faint fill of the same colour, the dashed orbit at 40 %. The startup splash draws the loading animation in the accent, so it takes the colour the person chose.

### D8. Skeletons, pictures and the splash
`skeleton({ lines })` and `skeleton({ cards })` replace "Loading…" in Biblioteca's search and the artifact gallery; they fade in after 300 ms, so a quick load shows nothing, and say "Loading…" to screen readers once (`role="status"`). `waitForImage()` greys a gallery or outputs thumbnail with a slow opacity pulse until it loads or fails. The splash (`shell/main.ts`) shows the loading animation at 128 px, in the accent, on the page colour while chats, agents and models load; it fades in after 250 ms, leaves with the exit of #172, and is removed at once when the start took less than that.

### D9. Micro-interactions
`showCopied(button, size)` in `ui/motion.ts`: the icon becomes a check that turns in (opacity and a small scale and turn, 120 ms), a worded button says "Copied", the accessible name says "Copied", and after 1.5 s it is as it was; a second click restarts the wait. Used by every copy button in the answer, the message and code and writing blocks (the link card's copy keeps its toast). The composer marks its action button `morph` only when it changes kind (Send ⇄ Stop ⇄ Dictate), so typing does not replay it. Step rows brighten their title, icon and hint under the pointer. Press feedback already exists. Reduced motion keeps the fades without the turn and scale (`--motion-distance`).

### D10. Measuring with tasks beside the stream
`cortexPerf.replay({ parallel: 4 })` lists four fake chats in the sidebar (`ReplayHost.background`), starts a turn in each and sends each a piece every frame while the open chat streams, then drops them. Compared on the same machine with the master build (#172's harness plus this option): see the task 4.2 numbers in `tasks.md`.

## Platforms

CSS animations, inline SVG, `requestAnimationFrame`, `IntersectionObserver`, `contain` and `color-mix()` work in WebKitGTK (Linux), WKWebView (macOS 14+) and WebView2 (Windows). The page's CSP forbids inline style attributes, so sizes and indices go through the CSSOM (`style.setProperty`).

## Approval and sandboxing

Nothing here runs commands, reads files or lets a model act.

## Risks / Trade-offs

- Five choices in a basic section: each is shown moving, so the choice is made by looking.
- A JavaScript clock for the loops: a few attribute writes per frame while a loader shows, measured in D10; nothing runs when none is on screen.
