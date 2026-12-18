## Why

The owner wants the waits in Cortex to look calm, minimal and professional, and sent the "Activity loader" grid of generativeloaders.com as the reference, then the novo3d logo (the app's publisher) to animate as the signature loader. Today every wait shows the same two accent-coloured squares hopping (`.dots`), which reads as a toy; a running step spins a generic spinner; long waits count from the first second ("Working · 0s"); lists and pictures show "Loading…" in text; copy buttons swap icons without any motion and the answer's own copy and the user's message have none; Send becomes Stop with no transition. Package P3 ("Indicadores e micro-interações") of the UI motion report of 18/12 (`ui-motion-report.md`, sections 4, 5 and 9), on top of the motion system of `motion-and-streaming`. Roadmap phase **R1** (the render polish that phase carries), like `motion-and-streaming`.

## What Changes

- **Six loaders in one module** (`ui/loader.ts` and `ui/loaders.css`): Glyph (a 3×3 diamond grid with a diagonal wave), Dot pulse, Orbit, Signal (bars), Halo (dots around a ring) and **Sigma**, the novo3d logo drawn in inline SVG (a breathing core ring, a dashed rainbow ring whose dashes run, a dotted ring drifting the other way, two dots orbiting the outer ellipse), at three levels of detail by size. Plus an elapsed count that appears after 10 s, skeletons for lists and galleries, and a sheen on pictures while they load. CSS and SVG only; the one timer is the count's one-second tick.
- **One vocabulary** (`ui/activity.ts`): waiting for the first token → Sigma with "A pensar…"; thinking or working between steps → Glyph; a tool running → Orbit; a task, chat or sub-agent at work (sidebar, board, Code home, Atividade) → Dot pulse; a panel loading → Dot pulse; a machine building or its screen connecting → Halo; dictation being transcribed and speech being made → Signal. Every former `.dots` and step spinner goes through it.
- **A startup splash**: the large Sigma on the page colour while the app loads its chats and models, only when that takes more than 250 ms.
- **Micro-interactions**: copy → check with "Copied" for 1.5 s on every copy button (answer, message, code block, writing block); Send ⇄ Stop turns its icon in when it changes kind; step rows brighten under the pointer. The existing press feedback (`scale(0.97)`) stays.
- **Animations levels**: Reduced shows each glyph still in a readable pose and breathes the whole loader on opacity only; Off shows the still glyph and the words. Sigma shows the static logo in both.
- **Setting "Indicator style"** ("Estilo do indicador", advanced, Appearance): Automático (the mapping above, the default) or one kind everywhere, chosen from live previews. Five languages.
- **Measurement**: `cortexPerf.replay({ parallel: 4 })` streams with four chats answering beside the open one, listed in the sidebar with their running mark.

## Capabilities

### New Capabilities

- `ui/activity-indicators`: the loaders, the state → loader vocabulary, the Indicator style setting, their still states, skeletons, the startup splash and the copy and Send/Stop feedback.

### Modified Capabilities

None. (`ui/motion`, still in the unarchived `motion-and-streaming` change, keeps its requirements: its "loop shows a static, readable state" is what the still poses here fulfil.)

## Impact

- Window: `ui/loader.ts`, `ui/activity.ts` (new), `ui/motion.ts` (`showCopied`), `styles/app/ui/loaders.css` (new), `static/styles/tokens.css` (the Sigma palette), `chat/live-turn.ts`, `chat/transcript.ts`, `chat/code-status.ts`, `chat/composer/composer.ts`, the former `.dots` call sites, `shell/main.ts` (splash, perf host), `core/perf.ts`, `theme/appearance.ts`, `settings/appearance.ts`, `pages/activity.ts`, `pages/agent-machine.ts`, `pages/agent-screen.ts`, the gallery and library lists, translations; `scripts/i18n-source.mjs` (`transform` is an SVG attribute, not text).
- Rust: `settings/schema.rs` (the `indicator-style` setting), generated settings.
- No new dependency, command, network destination or process-wide static.

## Out of scope

- The other twelve variants of the reference grid (Ripple, Spark, Rotor, Pixel drift, Chomp, Snake, Fold, Gravity, Domino, Aperture, Vortex, Matrix): the line ones read as playful, the rest repeat the six kept.
- An animated Sigma on the home screen: the home has a greeting, not a picture hero, and a loop that never ends there would cost frames for nothing and say "busy" when nothing is.
- Sounds, View Transitions, sliding tab indicators and the typewriter title of the report's P3 list.
- Translating the count's units beyond the existing `{0}s` convention.
