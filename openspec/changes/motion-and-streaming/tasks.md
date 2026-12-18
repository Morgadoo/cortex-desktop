# Tasks: motion-and-streaming

## 1. Motion system (P1, D1–D3)

- [x] 1.1 Tokens `--dur-slow`, `--dur-text`, `--ease-out`, `--motion-distance`, per level under `:root[data-motion]`; hand-written durations use the tokens
- [x] 1.2 Setting `animations` (schema, advanced) and `Readability.animations`; `resolveMotion`, the system listener; the row in Appearance replaces "Reduce motion"; remove the `0.01ms !important` blocks; static states for loops
- [x] 1.3 `ui/motion.ts` (`motion()`, `leave()`); exits for toast, dialogs and popovers; the toast centred without a transform
- [x] 1.4 One `@keyframes shimmer`, one popover animation
- [x] 1.5 Tests: `theme/motion.test.ts` (motion tokens and levels, one `@keyframes` per name, no `0.01ms`), `resolveMotion`

## 2. Fixes (P1, D8, D10)

- [x] 2.1 Status line pieces in one span
- [x] 2.2 A thought named once; no status line under a thought or a running step
- [x] 2.3 "[called tool …]": the last step's prompt, `hidePseudoCalls` in the answer, with a test
- [x] 2.4 "Show more"/"Show less" translated

## 3. Smooth streaming (P2, D4–D7, D9)

- [x] 3.1 `chat/reveal-pacer.ts` with tests at 30, 80 and 200 tok/s and in bursts, the drain and Animations off
- [x] 3.2 `chat/heal-markdown.ts` with tests
- [x] 3.3 `chat/stream-text.ts`: the pacer, the fast path, the fade that survives a redraw, healing, no caret, the waiting dot
- [x] 3.4 `chat/follow-bottom.ts`; `aria-busy` and "Answer ready"
- [x] 3.5 `cortexPerf.replay({ tps, bursty })`: frame gaps and received→shown lag

## 4. Translations and checks

- [x] 4.1 New strings in pt, es, fr, de and ar; `npm run check:i18n`
- [x] 4.2 App check on a private display: screenshots mid-stream in pt and ar, one "Pensamento", the toast centred, the four Animations options; recordings of the toast and a long answer counted with mpdecimate; perf replay numbers
- [x] 4.3 CONTRIBUTING "Before you push", `check-network`, `LC_ALL=C generate-types --check`, `openspec validate motion-and-streaming --strict`
