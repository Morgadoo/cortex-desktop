# Tasks: incremental-streaming-render

## 1. Change topics

- [ ] 1.1 Add `core/change-topics.ts` and make `changed(topic = 'all')` accumulate topics per frame and pass them to listeners; verify `core/change-topics.test.ts` (`merging live topics keeps each chat`, `all wins over live`, `default changed() is all`) passes with `npm test change-topics`
- [ ] 1.2 In `onChatEvent` (`shell/main.ts`), call `changed({ live: id })` for text, reasoning, tool-progress and steered events; add `streaming events mark only their chat` to `core/state.test.ts`; verify it passes
- [ ] 1.3 Make the subscriber render the sidebar only on `all` or when the running set changed, and call `renderLive` for live topics; verify with R1.1's replay that sidebar renders are ≤ 2

## 2. Live turn view

- [ ] 2.1 Export the per-part renderers from `chat/transcript.ts` and add `LiveTurnView` in `chat/live-turn.ts` with per-part keys and node reuse; unit-test the key function (`a growing tool argument changes the key`); verify `npm test`
- [ ] 2.2 Add `ChatView.updateLive()` that patches the live view, plan panel and scroll without redrawing the header or composer bar; switch `CompareView` to `LiveTurnView`; verify by hand that a turn with tools, a plan and an approval renders as before

## 3. Block-wise Markdown

- [ ] 3.1 Add `chat/stream-blocks.ts` (`splitBlocks` on `marked.lexer`, merging fences, `$$` math and writing blocks; `diffBlocks`) with `chat/stream-blocks.test.ts` covering the six cases in design.md; verify `npm test stream-blocks`
- [ ] 3.2 Render the streaming text part block by block in `LiveTurnView`, re-rendering from the first changed block; move `lastStreamed` into the view and apply `fadeInFresh` to the tail block; verify two chats streaming in compare view fade independently

## 4. Translation

- [ ] 4.1 Mark live text containers so `walk` rejects them at the root and add the early exit for `characterData` records in `core/i18n.ts`; extend `core/i18n.test.ts` where the logic is pure; verify with R1.1's counter that streaming frames translate no answer text, and in Portuguese that the status line ("Thinking", "Working") still shows its Portuguese text

## 5. Verification

- [ ] 5.1 Run `await cortexPerf.replay()` (20,000 characters) in the release app and the `perf` journey; record the rows in `docs/performance.md`; verify the frame and sidebar budgets are met
- [ ] 5.2 Run the `multitask` and `checklist` journeys (`e2e/user-journeys/run.sh multitask checklist`); verify they pass, including the running dot and unread mark
- [ ] 5.3 By hand, in light and dark themes: stream a long real answer with a table, a code block and a Mermaid diagram; check the final transcript matches; take screenshots for the PR
- [ ] 5.4 Confirm no user-facing string was added (`npm run check:i18n` shows no catalog change)

## 6. Checks

- [ ] 6.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`); all pass
