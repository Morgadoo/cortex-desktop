# Design: incremental-streaming-render

## Context

See proposal.md for why. Current behaviour, `master` at `836e100`:

- Every `chat://event` ends in `changed()` (`webview/pages/app/shell/main.ts:258`). `changed()` (`core/state.ts:104-111`) batches on `requestAnimationFrame` and then calls every listener. The only listener (`shell/main.ts:194-197`) runs `renderSidebar()` and `renderMain()` on every frame.
- `renderSidebar()` (`shell/sidebar.ts:76`) rebuilds the whole sidebar with `clear(...)`. From a live turn the sidebar shows only one thing: a "running" dot per chat (`shell/nav.ts:32`).
- `renderMain()` (`shell/main.ts:75-80`) calls the cached view's `update()`. `ChatView.update()` (`chat/chat-view.ts:347-365`) redraws the header (`renderHeader`), replaces the live slot with `renderLiveTurn(...)` (line 350), redraws the plan panel, the approval overlay and the composer bar.
- `renderLiveTurn` (`chat/live-turn.ts:11-14`) calls `renderParts` (`chat/transcript.ts:482`), which builds every part again; a text part runs `markdown(part.text)` on the **whole** text (`transcript.ts:561-570`). `markdown()` (`ui/markdown.ts:141`) runs `marked.parse`, `DOMPurify.sanitize`, math rendering and a citation tree walk over the full answer.
- `fadeInFresh` (`transcript.ts:588`) compares with a module-level `lastStreamed` to fade in the new characters.
- Translation (`core/i18n.ts:176-186`) is a `MutationObserver` that walks every added node. It already skips `.markdown` and other user text (`USER_TEXT`, lines 16-50) and does not re-walk unchanged nodes; its cost during streaming comes from the sidebar, header, status line and tool steps being recreated each frame, not from translating the answer. **This corrects report 02 §1.7 point 3**: the fix is to stop recreating nodes, and the translation layer needs only a cheap early exit.
- `compare-view.ts:137` uses `renderLiveTurn` too.
- Interface unit tests run in Node without a DOM (`scripts/test-webview.mjs`), so the testable logic must live in pure functions.

## Goals / Non-Goals

**Goals:**
- Per-frame work proportional to what arrived in that frame, not to the answer's length.
- Sidebar untouched while one answer streams, except when a turn starts or ends.
- Same final result as today: when the turn ends the saved transcript is rendered in full, as now.
- Meet the budget R1.1 set from its baseline (`docs/performance.md`, which replaces the provisional ≤ 16 ms proposed here): re-render p95 ≤ 4 ms per frame (baseline 12 ms) and last-quarter p95 ≤ 1.5 × first-quarter p95 (baseline 2.8 ×) for 20,000 characters; Markdown characters parsed ≤ 50 × the answer's length (baseline 500 ×); ≤ 2 sidebar renders per answer (baseline 1001), and main-view full renders likewise bounded; fewer translated nodes per frame (baseline 28).

**Non-Goals:**
- A virtual DOM or a UI framework.
- Changing what the live turn shows.

## Decisions

### D1. `changed(topic)` with "everything" as the default

`core/change-topics.ts` (pure, `core/` layer) defines `type Topic = 'all' | { live: string }` and `merge(pending, topic)`. `changed(topic = 'all')` accumulates topics until the frame; listeners receive the merged set. `subscribe(listener)` keeps its signature; the listener gets `(topics: Topics)` and may ignore it.

In `shell/main.ts` the subscriber becomes:

```ts
subscribe((t) => {
  if (t.all || sidebarInputsChanged()) renderSidebar();
  if (t.all) renderMain(); else if (t.live.size) renderLive(t.live);
});
```

`onChatEvent` (from R1.1) calls `changed({ live: id })` for `text`, `reasoning`, `steered`, `toolPending` and `subagent` events (`eventTopic` in `core/state.ts`) and plain `changed()` for `started`, `done`, `error`, a tool's start and end, questions, approvals and anything else; an event that creates the chat's live turn (text arriving for a turn the page had not seen start) is `all` too. `sidebarInputsChanged()` compares the set of running chat ids (`state.live` keys without an error) with the last rendered set; that is the only sidebar input a streaming event can change.

*Rejected:* a signature (hash) of every state field the sidebar reads, compared each frame. The sidebar reads a dozen fields across several modules; a missed field would freeze it silently. With topics, any caller that does not opt in still redraws everything, so the risk is only on the few streaming paths this change touches.

### D2. A live-turn view that patches parts

`chat/live-turn.ts` gains `class LiveTurnView { el; turn; update() }`, replacing the function for both `ChatView` and `CompareView` (a new `LiveTurn` object gets a new view). `transcript.ts` splits `renderParts` into `segmentParts` (standalone parts and activity groups), `renderStandalone` and `renderGroup`, which `renderParts` and the live view share. It keeps one entry per segment: `{ node, key }`, where `key` is a cheap fingerprint (`partKey` in `stream-blocks.ts`: kind, text or argument length, output length, error, the shown duration, and a delegated run's sub-agent progress). On `update`, parts whose key is unchanged keep their node; a changed part is re-rendered with the existing per-part renderers from `transcript.ts` (exported for this); grouping of consecutive tool steps into one `details` element (`renderParts` lines 486-521) is kept by keying the group on its member keys. The status line and steer notes are small and re-rendered only when their text changes.

`ChatView` gets `updateLive()`: it calls `liveView.update(...)`, the plan panel and scroll-to-bottom, and does **not** redraw the header or the composer bar; `update()` (the full path) is unchanged for `all` frames.

### D3. Only the last Markdown block is converted again

`chat/stream-blocks.ts` (pure):

```ts
export function splitBlocks(text: string): string[]          // top-level blocks, raw text
export function extendBlocks(prev: string[], prevText: string, text: string): string[] // re-lex from the last block
export function diffBlocks(prev: string[], next: string[]): { keep: number } // first index that differs
```

`splitBlocks` uses `marked.lexer(text)` and returns each top-level token's `raw`, then merges tokens that the app's own pre-processing treats as one unit (an unclosed fenced code block, math between `$$` markers, the blocks `extractWriting` in `ui/markdown.ts` takes out) so a block never splits one. The streaming text part keeps the previous block list and one DOM node per block; on each frame it re-renders blocks from `diffBlocks(prev, next).keep` to the end, usually only the last one, by calling `markdown(block)` for each. Blank lines join the block before them, so a block ends where the next begins and only the last block can change when text is appended: `extendBlocks` keeps the others and runs the lexer again from the last block's start (lexing the whole answer each frame would grow with its length). A later line that changes the last block (a list gaining an item after a blank line) shows up as a changed `raw` and that block is redrawn. The pure first half of `markdown()` (writing blocks and maths out, Markdown to an HTML string) moves to `ui/markdown-source.ts`, so a Node test checks that the block-by-block conversion equals the whole one at every frame.

`fadeInFresh` is applied to the tail block only, with the previous text kept per `LiveTurnView` instead of the module-level `lastStreamed`, which today mixes two chats streaming at once in compare view.

When the turn ends, `chat.renderTranscript()` renders the saved message in full as today, so reference-style links defined at the end of an answer, which the block-wise live render cannot resolve, appear correctly in the final text.

*Rejected:* appending only the new characters to the DOM. Markdown is not append-only: closing a `**` or a code fence changes what came before it. Block-level re-render is the smallest unit that stays correct.

### D4. Translation: early exit for streamed text

The live text containers keep class `markdown`, already user text, so no `no-translate` class is needed. What is new is that blocks are now added *inside* an existing `.markdown`: `walk` exits at once for a root inside user text (translating only `APP_TEXT` marked in it, as before), and `characterData` records (from `fadeInFresh` splitting text nodes) skip text inside user text before reaching `translateText`. A `WeakSet` cache was not needed: the parents are new elements each frame. R1.1's counter shows translated nodes per frame; the target is zero on streaming frames apart from new status lines and tool steps.

### Platforms

Pure interface code; behaves the same in WebKitGTK (Linux), WKWebView (macOS) and WebView2 (Windows). `requestAnimationFrame` batching is unchanged.

### Safety

No command, file access, network call or model action is added. HTML from the model is still inserted only through `markdown()` in `ui/markdown.ts`, block by block, with the same sanitiser.

## How it is tested

Unit tests (Node, no DOM):
- `chat/stream-blocks.test.ts`: `splits paragraphs, headings, lists, tables and code into blocks`; `an unclosed code fence is one block to the end`; `math between $$ across a blank line stays one block`; `appending text changes only the last block`; `a list item after a blank line changes the list block, not the ones before`; `diffBlocks keeps the common prefix`; `streamed block by block, the answer converts as it does whole, at every frame` (mixed Markdown in pieces of 1, 7 and 20 characters); `the measurement corpus streamed block by block converts as it does whole`; `a growing tool argument changes the key`.
- `core/change-topics.test.ts`: `merging live topics keeps each chat`; `all wins over live`; `default changed() is all`.
- `core/state.test.ts` (existing file): `streaming events mark only their chat`; `a sent message counts as answering until its turn starts, and after`.

In the running app (light and dark themes, R1.1 perf mode on): `await cortexPerf.replay()` with 20,000 characters meets the budget and reports ≤ 2 sidebar renders; a real long answer (ask for a 4,000-word report with a table and code) streams smoothly, the final text matches the streamed one, and switching chats during streaming still shows the running dot and the unread mark (the `multitask` journey covers this and must still pass). Compare view with two models streaming at once still renders both.

## Risks / Trade-offs

- [A streaming path that should have redrawn something now does not] → only events listed in D1 use the live topic; `multitask` and `checklist` journeys run before merge.
- [Block re-render differs from full render at block boundaries (e.g. a loose list)] → the final transcript is a full render; differences can only be seen while streaming, and the unit tests pin the cases above.
- [Per-part keys miss a change (a tool step's arguments growing)] → the key includes the length of the streamed arguments; a test in `stream-blocks.test.ts` covers the key function too.
- [Two chats in compare view sharing `lastStreamed`] → fixed by moving it into each `LiveTurnView`.

### D5. A sent message is not "unanswered" before its turn starts

Found during R1.1: `send.ts` adds the message to the transcript (`addOptimistic`, or the new chat's view) before the turn's `started` event; with no live turn yet, `renderUnanswered` drew "No answer to this message", and streaming frames never redrew the transcript to remove it. `state.awaiting` holds chats whose send has not started yet (cleared by `started`, `done`, `error` or a failed send); `replyPending(id)` (live or awaiting) is what the transcript calls running, and `ChatView.update()` redraws the transcript when that value differs from the one it was drawn with.

## Migration Plan

None: no stored data changes.
