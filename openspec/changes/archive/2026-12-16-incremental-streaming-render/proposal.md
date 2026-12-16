# Proposal: incremental-streaming-render

## Why

Roadmap phase **R1 (Base)**, package R1.3. Report 02 §1.7 points 2–3 and §5.4 phase 1: while an answer streams, every animation frame rebuilds the whole sidebar and converts the whole answer's Markdown again, so the cost grows with the square of the answer's length, and the translation layer then walks every recreated node. A long answer makes the app stutter. The exit criterion of the phase is a stable render on a 20,000-character answer with the sidebar untouched; R1.1 (`perf-baseline`) gives the measure.

## What Changes

- **Change notifications carry what changed.** Streaming events (text, reasoning, tool progress) mark only the chat they belong to; the sidebar re-renders only when something it shows changed (a turn starting or ending, the chat list, the view, the mode). Every other caller of `changed()` keeps today's "everything" behaviour.
- **The live turn is patched, not rebuilt.** The streaming answer keeps one DOM node per part; a part is redrawn only when it changed, and the chat header and composer bar are not redrawn on streaming frames.
- **Only the last Markdown block is redrawn.** The streaming text is split into top-level Markdown blocks; finished blocks keep their DOM nodes and only the last, growing block is converted again on each frame.
- **Translation touches only new interface nodes.** With nodes no longer recreated, the translation observer sees only genuinely new nodes; streamed Markdown is marked so the observer skips it at once.
- The saved transcript shown when the turn ends is unchanged: it is still rendered in full from the stored conversation.

## Capabilities

### New Capabilities

- `chat/streaming-render`: how a streaming answer is drawn: what is redrawn per frame, what is left alone, and the result when the answer ends.

### Modified Capabilities

None.

## Impact

- `webview/pages/app/core/state.ts` (`changed`, `subscribe`), `shell/main.ts` (subscriber, `onChatEvent` from R1.1), `chat/chat-view.ts` (`update`), `chat/live-turn.ts`, `chat/transcript.ts` (`renderParts`, `fadeInFresh`), `chat/compare-view.ts` (same live renderer), `core/i18n.ts`.
- New pure modules with tests: `chat/stream-blocks.ts`, `core/change-topics.ts`.
- Depends on R1.1 for `onChatEvent` and the replay measurement.
- No new user-facing string; no backend change.

## Out of scope

- Virtualising long transcripts (rendering only what is on screen).
- Rendering speed of the finished transcript, of code highlighting or of math once rendered.
- Replacing the DOM-based translation layer with translated source strings (the R2.18 rule on whole sentences goes in that direction, separately).
- The "Follow answers as they stream" preference (report 02 §5.3 proposes deleting it; that is not this change).
