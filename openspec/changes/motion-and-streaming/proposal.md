## Why

The owner wants Cortex to feel calm and professional: smooth, minimal motion and a better reveal of streamed text. The UI motion report of 18/12 (`ui-motion-report.md`, sections 1–3 and the packages P1 and P2 of section 9) found that the streaming fade is cut after one frame, text arrives in network-sized jumps, a blinking caret distracts, the toast slides sideways, dialogs and menus vanish without an exit, two stylesheets define the same keyframes, "Pensamento" shows twice and "A pensar" three times, and "Reduce motion" freezes the loaders on a random frame. Roadmap phase **R1** (measure and fix the streaming render), with the R0 polish it needs.

## What Changes

- **A motion system.** Tokens `--dur-fast`, `--dur`, `--dur-slow`, `--dur-text`, `--ease`, `--ease-out`, `--ease-drawer` and `--motion-distance` in `tokens.css`; hand-written durations use them. `:root[data-motion="full|reduced|off"]` sets the tokens, so the `0.01ms !important` blocks go. Loops (spinner, dots, shimmer, pulses) get a static, readable state when motion is reduced or off.
- **The setting "Animations"** (Automático / Completas / Reduzidas / Desligadas), advanced, in Appearance, replacing the "Reduce motion" switch. Automático follows the system. No migration: the old switch's stored value is ignored.
- **Fixes.** The toast is centred without a transform, enters by rising and leaves before it is removed; dialogs and menus leave with a short fade; one `@keyframes shimmer` and one popover animation; the status line's pieces sit together ("Plano atualizado…"); a group with one thought shows its title once and no status line repeats it.
- **Two bugs from the report.** A model that writes "[called tool … with …]" as text on the last tool step: the prompt says not to, and the answer hides such a line. "Show more"/"Show less" on a long message is translated.
- **Smooth streaming.** A `RevealPacer` separates received text from shown text and reveals by word (by line in code) with about 150 ms of buffer, never more than 250 ms; when the stream ends it drains in about 120 ms. Plain text appended to a paragraph is added as a text node without converting Markdown again. The fade of new text survives a redraw (negative `animation-delay`). Half-written Markdown in the last block is healed before conversion. The blinking caret goes; a quiet dot shows when the model pauses more than 800 ms. Auto-scroll never pulls a person who scrolled up. The live answer has `aria-busy`, and "Resposta pronta" is announced at the end. With Animations off, text shows as it arrives.
- **Measurement.** `window.cortexPerf.replay()` takes `{ tps, bursty }` and reports the gap between frames and the received→shown lag.
- New strings in five languages (pt with "tu").

## Capabilities

### New Capabilities

- `ui/motion`: the motion tokens, the Animations setting and the exits of floating surfaces.

### Modified Capabilities

- `chat/streaming-render`: paced reveal, fade, healing, waiting dot, scroll and announcements.
- `ui/accessibility`: "Motion can be reduced" now names the Animations setting and keeps loaders readable.

## Impact

- Window: `static/styles/tokens.css`, several stylesheets under `styles/app/`, `theme/appearance.ts`, `settings/appearance.ts`, `ui/motion.ts` (new), `ui/overlay.ts`, `chat/reveal-pacer.ts` (new), `chat/heal-markdown.ts` (new), `chat/stream-text.ts` (new, moved from `live-turn.ts`), `chat/follow-bottom.ts` (new), `chat/live-turn.ts`, `chat/transcript.ts`, `chat/chat-view.ts`, `chat/user-turn.ts`, `core/perf.ts`, translations.
- Rust: `settings/schema.rs` (the `animations` setting), `chat/turn/engine/steps.rs` (one sentence of the last step's prompt), generated settings.
- No new dependency (the healer is ours, not `remend`), command, network destination or process-wide static.

## Out of scope

- Package P3 of the report: the shimmering phrase, breathing dots, skeletons, View Transitions, copy-to-check and other micro-interactions; sounds; icon changes.
- Appending to an open code block without converting it again (the pacer already reveals code by line).
- Healing an open `$$` formula: a half formula would flash KaTeX errors, so it stays as text until it closes.
