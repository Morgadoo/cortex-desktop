## Why

A person who asks "show me a chart of the sales" or "put a 5-minute timer on" gets either text or a whole mini app written by the model (hundreds of lines, slow, an `iframe`). The widget study of 18/12 (`answer-widgets-proposal.md`, sections 2–5, package W1) proposes a cheap middle: the model fills a few parameters and the app draws a native widget in the answer. Simple for normal users (owner, 18/12): nothing to set up, it just appears when it helps. Roadmap: **before versão pessoal 1**, as plan row **W1** (beside the R2 "simple and advanced" work it extends); W2 adds the kinds that need data.

## What Changes

- **One model tool, `show(kind, params)`**, offered with every request while widgets are on. Its catalogue is one line per kind in the description (about 200 tokens), validated in Rust (`chat/toolkit/widgets.rs`): closed enums with `deny_unknown_fields`, limits per kind, a wrong call answered with what to send.
- **W1 kinds:** `chart` (bar, line or pie from a small table), `timer`, `clock` (local time or IANA zones), `countdown` (to a date or local date-time) and `stat` (one to six key figures). `map`, `weather`, `events` and `contact` are named in `WidgetKind` and answered "not available yet": they are W2.
- **What the model reads back is one line** ("Shown: bar chart "Vendas" (3 labels, 1 series). Don't repeat what it shows."), never the data.
- **Stored without a new format:** the call stays a `Part::Tool` in the conversation as today; a new optional list `widgets` on the conversation keeps, per call id, the version, when it was shown and the person's changes (a paused timer). The conversations format stays at 2 and the artifact envelope at v1; old chats load as they were.
- **Drawn natively in the webview** (`chat/widgets/`): no HTML from the model, no `iframe`. One frame for every kind with the app's tokens in light, dark and glass, the motion tokens from #172, a text alternative for screen readers, Copy and the Markdown export, and a readable error state when the parameters cannot be drawn.
- **A timer** runs in the answer, pauses, takes a minute more, restarts, keeps its state with the chat (`chat_widget_state`) and notifies when it ends while the app runs.
- **One advanced setting, "Widgets in answers"** (on), in Profile: off takes the tool out of every request (cost 0). In five languages.

## Capabilities

### New Capabilities

- `chat/answer-widgets`: the `show` tool, its kinds and checks, what the model reads back, how a widget is kept, drawn, read aloud, copied and exported, and the setting.

### Modified Capabilities

None.

## Impact

- Rust: new `chat/toolkit/widgets.rs` (layer 1) and its tests; `base/tool_names.rs` (`SHOW`), `turn/builtins.rs` and `builtins/schemas.rs` (dispatch and definition), `turn/engine/steps.rs` (record and the three-per-answer limit), `turn/state_cache.rs`, `settings.rs` and `settings/schema.rs` (the setting), `commands.rs` (export), `commands/conversations_commands.rs` (`chat_widget_state`), `cortex-store` (`WidgetRecord`, `Conversation.widgets`, `Part::Tool.widget`). Published schemas in `docs/schemas/widgets/`.
- Window: new `chat/widgets/` (spec, frame, chart, time, stat, index) and `styles/app/chat/answer-widgets.css`; `chat/transcript.ts`, `chat/tool-labels.ts`, `settings/general.ts`, `core/api.ts`; three icons (chart, timer, trend) from Phosphor; generated types and commands; translations.
- e2e: the test model answers `[mock:widget]` with a `show` call; a step in `everyday`.
- No new dependency, network destination or process-wide static. The lean request grows by about 203 tokens; the system prompt does not change.

## Out of scope

- The W2 kinds (map, weather, events, contact), anything that needs the network or the person's calendars and contacts, and "Save as artifact".
- W3 (convert, checklist, sources, compare) and real map tiles.
- A timer that rings while the app is closed (it notifies while the app runs, in the tray too).
- Changing the 31 artifact types or the envelope: a widget is part of a message, not an artifact.
