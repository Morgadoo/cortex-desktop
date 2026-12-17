## Why

Roadmap phase **R5 (Modelos)**, package R5.8, from report 05 §4.5 (the decision table: mode, "answer now or escalate", privacy) and §8.1 (hybrid local/cloud routing). R5's "Feito quando" asks that the Decisor route a request, show why, and record its decisions. The Decisor (R5.7) exists but nothing calls it: "Auto" still picks fast or strong by keywords, only when two models were pinned in advanced settings, shows its reason as a notice line, and can send a message from a private or local setup to a cloud model.

## What Changes

- **Automático** (the existing `auto/router` reference, named "Automático" in the interface) is offered in the model picker next to Rápido, Equilibrado and Inteligente, and works without pinned models: it answers each message with one of the three profiles. The advanced "Auto model" fast and strong pins, when set, still stand in for Rápido and Inteligente.
- Each message in Automático asks the Decisor typed questions:
  - **Mode**: Rápido, Equilibrado or Inteligente.
  - **Answer or escalate**: when the chosen model runs on this computer and a stronger one is set up, whether the local answer is enough.
  - **Sensitive**: whether the text has personal data or secrets, asked only of the existing privacy filter and the local model, never of the cloud.
  Every decision goes to the Decisor log (R5.7).
- **Hard privacy rule**, applied after the Decisor and regardless of its probabilities: with Privado on, or when Automático starts on a model on this computer, a message with personal or sensitive data never goes to a cloud model. It stays on the local model, or, with none, the turn stops with a sentence saying why.
- **The why in the interface**: a reply chosen by Automático carries a short reason ("Rápido — pergunta simples"). In simple mode it sits behind a small info button by the reply's actions; in advanced mode it is a small pill. From it the person can say which profile it should have used; the correction labels the decision in the Decisor log and refits the calibration.
- A model or profile the person picked explicitly is not touched: the Decisor only acts in Automático.

## Capabilities

### New Capabilities

- `models/automatic`: Automático's routing with the Decisor, the privacy block, the reason shown by a reply and its correction.

### Modified Capabilities

- `models/profiles`: the picker also offers Automático.

## Impact

- `src-tauri/src/chat/models/router.rs` (Automático's models and reason codes), new `chat/models/decisor/routing.rs` (questions and the routing decision), `chat/turn/engine/routing.rs` (`auto_route` uses it), `chat/models/connect.rs` (errands on Automático use Rápido), `chat/models/decisor.rs` (no longer dead code).
- `cortex-store`: `Conversation.routes` and `Turn.route` (the reason by a reply), shifted with edits like notices.
- One new command, `chat_correct_route`, in `conversations_commands.rs` (26 commands in that permission).
- `webview/pages/app/chat/route-reason.ts` (new), `turn-actions.ts`, `composer/pickers.ts`, CSS on tokens, strings in five languages.
- No new dependency, setting or data file. The only new network call is the Decisor's cloud tier: Claude Haiku 5.5 on the cloud provider the person set up, only when it serves that model, Privado is off and the filter finds no personal data.

## Out of scope

- The "mode" of report 05 §4.5 in the sense chat / code / agent / research / vision (switching pillars): here mode means which profile answers.
- Approval risk (R5.9), tool choice, document extraction.
- A "Tentar com modelo melhor" button that re-runs the answer; the correction only teaches the Decisor.
- Downloading or starting a local decision model (Laya, R5.4): the local tier uses whatever the built-in server is already serving.
- No data migration: older conversations simply have no route reasons.
