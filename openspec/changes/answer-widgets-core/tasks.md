# Tasks: answer-widgets-core

## 1. The tool and its data (D1–D4)

- [x] 1.1 `chat/toolkit/widgets.rs`: `WidgetKind` (W2 kinds named, not built), `Widget` and one struct per kind with `deny_unknown_fields`, `check()`, the description and parameters, the one-line summary, the text for the export, `TimerState` and `set_state`
- [x] 1.2 `tool_names::SHOW`, dispatch in `builtins::run`, the definition in `builtins/schemas.rs` behind `TurnState::answer_widgets`
- [x] 1.3 `cortex-store`: `WidgetRecord`, `Conversation.widgets`, `Part::Tool.widget`; `steps.rs` records a shown widget and refuses a fourth per answer
- [x] 1.4 The Markdown export writes a widget's facts; command `chat_widget_state`
- [x] 1.5 `docs/schemas/widgets/*.v1.schema.json` from the types
- [x] 1.6 Tests: each kind, unknown fields and kinds, limits, the summary without data, the export text, the tool's size, the published schemas, three per answer, the timer's state; a chat from before widgets loads and a newer record loads (`cortex-store`); the lean-request delta and the setting off (`lean_tools_tests.rs`)

## 2. The window (D5–D7)

- [x] 2.1 `chat/widgets/spec.ts` (reading, text alternative), `frame.ts`, `chart.ts`, `time.ts`, `stat.ts`, `index.ts`; the transcript draws `show` calls and copies their text; a corrected refusal stays in the activity list
- [x] 2.2 `styles/app/chat/answer-widgets.css` with the app's tokens, glass, and the motion tokens; icons chart, timer and trend
- [x] 2.3 Tests (`widgets.test.ts` with `testing/fake-dom.ts`): reading and refusing, the text alternative, the axis, bars and slices, the timer's arithmetic, the countdown, each kind drawn in its frame with its region, name and description, the error frame

## 3. Setting and translations (D8)

- [x] 3.1 "Widgets in answers" (schema, advanced, Profile), `AccountSettings.answer_widgets_off`, the row in `settings/general.ts`
- [x] 3.2 New strings in pt, es, fr, de and ar; `npm run check:i18n`

## 4. Journeys, the app and checks

- [x] 4.1 The test model answers `[mock:widget]` with a `show` call; a step in `everyday`
- [x] 4.2 In the real app on a private display, with claude-haiku-5-5 through the gateway: "mostra um gráfico das vendas: jan 10, fev 14, mar 9" and "põe um temporizador de 5 minutos"; screenshots in light, dark and glass
- [x] 4.3 Plan rows W1 and W2; changelog
- [x] 4.4 CONTRIBUTING "Before you push", `check-network`, `measure-plan --check`, `LC_ALL=C generate-types --check`, `generate-commands --check`, `openspec validate answer-widgets-core --strict`

## 5. Review fixes

- [x] 5.1 Confirm widgets after the batch save; test pending, cancelled and refused calls and live controls.
- [x] 5.2 Isolate timers by chat, validate the kind and preserve pauses across turn saves; test reload and independent alarms.
- [x] 5.3 Recover unreadable chats on save, discard orphaned records before new calls and move timer writes off the main thread. Test recovery, reused ids and the saved record at event emission.
- [x] 5.4 Release detached widgets' entry and edit state, keep background alarms and restore test globals and live chats after the timer test.
