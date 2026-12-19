## Context

The study (`answer-widgets-proposal.md`, 18/12) and its mock (tokens and Phosphor icons of the app, WebKitGTK captures) were checked against master at 08606cf5:

- A tool call is kept verbatim in the conversation (rig `Message`s) and reaches the page as `Part::Tool` with its arguments and output; `todo-cards.ts` already draws a known tool's call as a native card. That is the precedent: no new message format is needed.
- The conversation struct does not refuse unknown fields, so an optional field is read by an older build and ignored.
- The lean request (audit M4, `lean_tools_tests.rs`) measures tokens as a quarter of the serialized characters; a plain "Olá" sends 24 tools, about 3,130 tokens of definitions.
- `steps.rs` pushes the assistant message before it runs its tool calls, and handles every call's outcome in one loop before the results are stored: the one place to record a widget and count them per answer.
- The interface has no DOM in its unit tests; `h()` and `icon()` build elements through `document`.

## Goals / Non-Goals

Goals: a chart, a timer, a clock, a countdown and key figures in an answer, cheap in context, safe (no markup from the model), accessible, exportable, and invisible as a setting. Non-goals: the W2 kinds and anything that needs the network or the person's data (proposal, Out of scope).

## Decisions

### D1. One `show` tool, catalogue in its description (layer 1, `chat/toolkit/widgets.rs`)
Option A of the study: one tool with `kind` (an enum of the built kinds) and `params` (a free object), one line per kind in the description. Measured here: about 200 tokens with five kinds (the test `the_tool_costs_about_two_hundred_tokens` caps it at 250), against about 550 for one tool per kind and 430 for a `oneOf`, which `llama-server` and some providers accept badly. It is always sent (not deferred through `find_tools`): an extra step costs more than the tokens saved, and the model forgets to load it. The system prompt does not change.

The module sits in `toolkit/` (layer 1) beside the canvas; it uses only `base` and `storage`. The tool is a built-in (`tool_names::SHOW`, `builtins::run`) with the default `Reads` effect: it changes nothing outside the chat, so it never asks for approval and needs no sandbox.

### D2. Checked in Rust with closed types
`Widget` is an adjacently tagged enum (`kind`/`params`) of one struct per kind, each `deny_unknown_fields`; `check()` adds what types cannot say (label and series counts, values per label, a pie's single non-negative series, timer bounds, IANA zones through `chrono-tz`, a countdown's date, text lengths). A wrong call gets the reason and the kind's line from the description (about 30 tokens), not the full JSON Schema the study suggested (about 50): the same facts, cheaper. Small models put the parameters beside `kind` or send `params` as a JSON string; both are read, since nothing is lost by it. `WidgetKind` names the W2 kinds so a call to one is answered "not available yet" rather than "unknown"; `built()` is the one switch to flip when each lands.

The JSON Schemas of the kinds' parameters, generated from the types with `schemars`, are published in `docs/schemas/widgets/<kind>.v1.schema.json`; a test fails when they drift (`CORTEX_WRITE_WIDGET_SCHEMAS=1` writes them). They document the parameters a chat keeps.

### D3. The model reads one line
The result is `Shown: <what> . Don't repeat what it shows.`: the kind, title and size, or a timer's end time. The data stays in the call's arguments, which the model already wrote, and on screen. This is the `content`/`_meta` split of MCP Apps and OpenAI's `widgetDescription`.

### D4. Kept as a `Part::Tool` plus an optional `widgets` list, no format change
`Conversation.widgets: Vec<WidgetRecord>` (`#[serde(default, skip_serializing_if = "Vec::is_empty")]`) in `cortex-store`, where `WidgetRecord { callId, v, at, state? }` ignores unknown fields. `steps.rs` adds a record when a `show` call succeeds (so `at` is when it was shown) and refuses a fourth one since the person's last message. The page receives the record on its call (`Part::Tool.widget`, optional). The conversations format stays 2 and `data-format.json` does not change: per the V1.2 rules (`docs/data-formats.md`), a new optional field read by older builds is not a format change, and before v1 there are no migrations anyway. The artifact envelope is untouched: a widget is part of a message, not an artifact (report 09 §5.1 test: nobody comes back to "the tea timer" a month later). Each branch has its own calls, so its own records.

The engine emits a successful widget `ToolEnd` with its record only after saving the batch. Until then the page shows a preparation step without controls or alarms. Refused and cancelled calls have no record. The next model step can still stream while the person uses the widget.

`chat_widget_state` delegates to `widgets::set_state`, which checks both the original `show` call's timer kind and the `TimerState` (`running{endsAt}` or `paused{leftMs}`, `deny_unknown_fields`). The edit reads and writes under the store's per-file lock. Other conversation saves take the same lock and retain the saved state of matching records (call id and `at`). This covers the turn's intermediate and final writes, without reviving removed widgets. A failed edit shows a translated error.

### D5. Drawn natively, the arithmetic apart (`webview/pages/app/chat/widgets/`)
`spec.ts` reads a call again defensively (a chat saved by another build can hold anything) and gives the text alternative; `chart.ts`, `time.ts` and `stat.ts` hold the geometry and arithmetic as plain functions and build elements with `h()` and SVG; `frame.ts` is the shared frame; `index.ts` ties them to the transcript, the timer's persistence and its alarm. Everything enters as text: nothing the model sent becomes markup, as CONTRIBUTING rule 8 asks. Model text in a widget is `no-translate`; the app's own words are translated by the page as usual, and the text alternative is a whole template sentence ("Chart {0}: {1}").

The chart is SVG, not the Chart.js the app serves to mini apps: a few dozen shapes need no library, follow the theme through CSS variables, and need no CSP change. Series colours are the accent and the artifact-kind colours; every mark has its value as a tooltip, and the numbers are in the text alternative too.

### D6. One ticker, one entry
`time.ts` runs one `setInterval` for every widget on screen (each drawer drops out when its element leaves the page) and stops when none is left. Clocks and countdowns redraw on the minute. A widget gets the entry animation (`--dur-slow`, `--ease-out`, `--motion-distance`) the first time it is drawn in the session, so the saved answer that replaces the live one does not enter again; glass adds one glint along the top edge, never repeated. With Animations reduced there is no movement; off, nothing moves (the tokens are 0 ms).

### D7. The timer
It counts from the confirmed record's `at` even during streaming; Pause, Resume, "+1 min" and Restart write a `TimerState`. Entry, edits and alarms are keyed by conversation and call id. Running timers are kept in a registry the same ticker reads, so the end is notified (`chat_notify` and the chime) from any page, as long as the app runs, also in the tray. A timer already over when its chat opens shows "Ended at …" and does not ring. The end is announced once through a polite live region.

### D8. Setting (doubt becomes a setting)
Widgets are right for nearly everyone, so they are on with nothing to set up. The owner's rule (17/12) puts the alternative behind advanced options: "Widgets in answers" in Profile beside "Suggest follow-ups", stored as `answer_widgets_off` in the account's settings (so the default on needs no file) and read by the turn through `TurnState::answer_widgets`. Off removes the tool (cost 0) and refuses a call by name.

## Risks / Trade-offs

- [The model uses widgets for everything] → "when it helps more than text" in the description, three per answer, a one-line result that asks not to repeat. Checked with claude-haiku-5-5 through the gateway.
- [A small local model writes bad parameters] → a precise error with the kind's line; lenient reading of flattened or stringified `params`.
- [Context grows with each kind] → one line per kind, the lean-request test caps the delta at 250 tokens; with the setting off it is 0.
- [Platforms] → nothing platform-specific: SVG and DOM in the webview, `chrono-tz` in Rust; the notification uses the existing `chat_notify` on Linux, macOS and Windows.
