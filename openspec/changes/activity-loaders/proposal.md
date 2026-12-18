## Why

The owner wants the waits in Cortex to look calm, minimal and professional, and sent the "Activity loader" grid of generativeloaders.com as the reference (Orbit, Matrix, Glyph, Pixel drift, Dot pulse, Vortex, Halo) and the novo3d mark (the app's publisher): one colour that follows the theme and accent, simple enough to read at 16 px, loops where things line up and follow a pattern. Of five prototypes he chose **Deriva** as the loading animation and kept the other four as choices. Today every wait shows the same two accent-coloured squares hopping (`.dots`), which reads as a toy; a running step spins a generic spinner; long waits count from the first second ("Working · 0s"); lists and pictures show "Loading…" in text; copy buttons swap icons without any motion and the answer's own copy and the user's message have none; Send becomes Stop with no transition. Package P3 ("Indicadores e micro-interações") of the UI motion report of 18/12 (`ui-motion-report.md`, sections 4, 5 and 9), on top of the motion system of `motion-and-streaming`. Roadmap phase **R1** (the render polish that phase carries), like `motion-and-streaming`.

## What Changes

- **Five monochrome loops in one module** (`ui/loader.ts`), inline SVG on the novo3d mark's ellipse (tilted −30°, flattened to 52 %), drawn in `currentColor` by one shared clock that runs only while a loader is on screen: **Deriva** (dots leave a 3×3 grid, form the orbit, turn once and settle back; the default), **Órbita** (a comet round the ellipse, the centre swelling as it passes), **Sincronia** (three bodies at 3, 2 and 1 turns a cycle at constant speed, lining up in passing), **Matriz** (a grid of dots draws the ellipse, a wave of light goes round) and **Sigma** (the mark in one colour). A simpler build at 24 px or less. Plus the speech bars (CSS), an elapsed count that appears after 10 s, skeletons for lists and galleries, and a sheen on pictures while they load.
- **One vocabulary** (`ui/activity.ts`): every wait shows the loading animation at its place's size: "A pensar…" before the first token (20 px), thinking and working between steps, a running tool, a task, chat or sub-agent at work (sidebar, board, Code home, Atividade), a panel loading, a machine building or its screen connecting. Dictation and speech keep the signal bars. Every former `.dots` and step spinner goes through it.
- **A startup splash**: the loading animation, large and in the accent, on the page colour while the app loads its chats and models, only when that takes more than 250 ms.
- **Micro-interactions**: copy → check with "Copied" for 1.5 s on every copy button (answer, message, code block, writing block); Send ⇄ Stop turns its icon in when it changes kind; step rows brighten under the pointer. The existing press feedback (`scale(0.97)`) stays.
- **Animations levels**: Reduced draws one still frame of each loop and breathes the whole loader on opacity only; Off shows the still frame and the words.
- **Setting "Loading animation"** ("Animação de carregamento", Appearance, in plain sight, not advanced): Deriva (default), Órbita, Sincronia, Matriz or Sigma, chosen from live previews. Five languages.
- **Measurement**: `cortexPerf.replay({ parallel: 4 })` streams with four chats answering beside the open one, listed in the sidebar with their running mark.

## Capabilities

### New Capabilities

- `ui/activity-indicators`: the loaders, the state → loader vocabulary, the Loading animation setting, their still states, skeletons, the startup splash and the copy and Send/Stop feedback.

### Modified Capabilities

None. (`ui/motion`, still in the unarchived `motion-and-streaming` change, keeps its requirements: its "loop shows a static, readable state" is what the still poses here fulfil.)

## Impact

- Window: `ui/loader.ts`, `ui/activity.ts` (new), `ui/motion.ts` (`showCopied`), `styles/app/ui/loaders.css` (new), `chat/live-turn.ts`, `chat/transcript.ts`, `chat/code-status.ts`, `chat/composer/composer.ts`, the former `.dots` call sites, `shell/main.ts` (splash, perf host), `core/perf.ts`, `theme/appearance.ts`, `settings/appearance.ts`, `pages/activity.ts`, `pages/agent-machine.ts`, `pages/agent-screen.ts`, the gallery and library lists, translations; `scripts/i18n-source.mjs` (`transform` is an SVG attribute, not text).
- Rust: `settings/schema.rs` (the `indicator-style` setting), generated settings.
- No new dependency, command, network destination or process-wide static.

## Out of scope

- The other variants of the reference grid (Ripple, Spark, Rotor, Chomp, Snake, Fold, Gravity, Domino, Aperture): playful, or repeats of the five kept. A per-state mapping (one loader per kind of wait), tried first: the owner preferred one animation everywhere.
- An animated loader on the home screen: the home has a greeting, not a picture hero, and a loop that never ends there would cost frames for nothing and say "busy" when nothing is.
- Sounds, View Transitions, sliding tab indicators and the typewriter title of the report's P3 list.
- Translating the count's units beyond the existing `{0}s` convention.
