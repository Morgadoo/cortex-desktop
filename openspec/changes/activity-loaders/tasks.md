# Tasks: activity-loaders

## 1. Measurement first (D10)

- [x] 1.1 `cortexPerf.replay({ parallel })` with `ReplayHost.background`: chats answering beside the open one, listed in the sidebar
- [x] 1.2 Baseline on the master build: replays with and without four chats beside

## 2. Loaders and vocabulary (D1–D3, D5, D7)

- [x] 2.1 `ui/loader.ts` and `ui/loaders.css`: Glyph, Dot pulse, Orbit, Signal, Halo, Sigma (three levels of detail), the elapsed count, skeletons, `waitForImage`; the Sigma tokens in `tokens.css`
- [x] 2.2 `ui/activity.ts`: the states, the Automático mapping, `loaderFor`, `sizeFor`, `activity`, `activityLine`
- [x] 2.3 The status line (Sigma before the first token, Glyph between steps, the count after 10 s), the live group title, step rows, runs and sub-agents; the old `.dots`, spinner and live timer removed
- [x] 2.4 The sidebar, the "Working" badge (sidebar, board, Code home), Atividade, the machine badge and screen, dictation and speech, and every panel that loads
- [x] 2.5 Skeletons in Biblioteca's search and the gallery; thumbnails wait in grey; the startup splash

## 3. Setting, still states and feedback (D4, D6, D8, D9)

- [x] 3.1 Schema setting `indicator-style`, `Readability.indicator`, `:root[data-loader]`, the row with live previews; generated settings
- [x] 3.2 Still poses for reduced and off; the opacity breath for reduced
- [x] 3.3 `showCopied` on every copy button; Send ⇄ Stop icon turn; step row hover
- [x] 3.4 Tests: `ui/activity.test.ts` (mapping, single kind, sizes, schema options, Sigma detail, count) and `ui/loaders.test.ts` (still states, opacity-only reduced, no layout in keyframes, fixed box)
- [x] 3.5 New strings in pt, es, fr, de and ar; `npm run check:i18n`

## 4. Checks

- [x] 4.1 Gallery of the loaders in light, dark and glass, and in reduced and off; close-up recording of the large Sigma in dark and light
- [x] 4.2 Perf replays on this build against the baseline; screenshots and a recording in the real app (thinking, a tool running, tasks in the sidebar, the setting)
- [x] 4.3 CONTRIBUTING "Before you push", `check-tokens`, `LC_ALL=C generate-types --check`, `generate-commands --check`, `measure-plan --check`, `openspec validate activity-loaders --strict`
