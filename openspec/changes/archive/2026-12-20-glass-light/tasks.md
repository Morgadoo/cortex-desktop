# Tasks: glass-light

## 1. Light (G1, D1–D7)

- [x] 1.1 Light tokens per glass theme in `tokens.css` (ambient, rim, hover light, glow colours, bloom, ring alpha)
- [x] 1.2 `glass.css`: `@property` for the hover light's variables; ambient light on `.main`; the rim on the composer, popovers and dialogs; the hover light; the glow ring and bloom with `html.ai-working` and `html.ai-paused`; reduced, off, no blur, high contrast and less transparency
- [x] 1.3 `ui/glass-light.ts`: `PointerLight` (one frame per move, 30 a second, reads before writes, reach 90 px outside and 160 px inside), `lightAllowed`, `setAiWorking`, `installGlassLight` (listeners, pause on hide or blur); installed in `shell/main.ts`
- [x] 1.4 The composer: the glow's element, and `setAiWorking(running)` in `renderBar()`

## 2. Tests

- [x] 2.1 `ui/glass-light.test.ts`: nearness, when the light may run, one frame per many moves with reads before writes, nothing out of reach or when not allowed, 30 a second, dark on leave, the hovered element
- [x] 2.2 `theme/glass.test.ts`: only `opacity`/`transform` in the new keyframes and no animated filter, background or mask; loops only under `html.ai-working` and paused under `html.ai-paused`; glass only; the pointer light needs full motion and a drawn blur; no glow with animations off or high contrast; a still ring with reduced motion or no blur
- [x] 2.3 `theme/tokens.test.ts`: text AA on the worst stacks in both glass themes

## 3. Checks

- [x] 3.1 No new user-facing string; the extractor picks up the `(prefers-reduced-transparency: reduce)` query, kept as itself in the five languages like the other media queries; `npm run check:i18n`
- [x] 3.2 App check on a private display with a fresh profile: before and after screenshots (glass light, glass dark, solid; composer idle, streaming, menu, dialog); `cortexPerf.replay` frame gaps before and after
- [x] 3.3 Plan row G1
- [x] 3.4 CONTRIBUTING "Before you push", `check-network`, `measure-plan --check`, `LC_ALL=C generate-types --check`, `generate-commands --check`, `openspec validate glass-light --strict`
