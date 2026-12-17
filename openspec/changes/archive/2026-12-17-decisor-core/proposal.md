## Why

Roadmap phase **R5 (Modelos)**, package R5.7, from report 05 §4.5 and §9 phase 4, and report 10 §6.2 (row R5: "a reusable choice-question interface in the Decisor"). The canonical vision names one Decisor (Laya local first, Haiku 5.5 in the cloud) for chat, voice, approvals and agents, and R5.8, R5.9, R7.6, R9.1 and R9.6 all need it. Today the only decision in the app is `router.rs`, which picks "fast vs strong" by keywords and cannot say how sure it is.

## What Changes

- A new Decisor in `chat::models`: `decide(state, questions)` returns, for each question, a probability per option, the chosen option, the tier that answered and a short reason.
- Three tiers, tried in order, each skipped when it is unavailable or not confident:
  1. **Heuristics** (free, instant), such as the existing keyword router.
  2. **Local model**: first-token probabilities from a local OpenAI-compatible server (llama.cpp's `llama-server`): options numbered, question before state, the answer prefilled, a GBNF grammar that only allows the option numbers, option token ids read from the server's own tokenizer, the probabilities read by token id and renormalised over the options. This is report 05 §4.5's path for servers without `/v1/systemone`.
  3. **Cloud** (Claude Haiku 5.5): asked for a probability per option in JSON.
- A typed "choice question" interface: a question is an enum of options with a stable id, an English question, a confidence threshold and an optional heuristic.
- Calibration fitted from labelled decisions (corrections and confirmations): a temperature per tier and option count, a bias per option, and an automation threshold per question bounded by an exact binomial test. A decision says whether it may act without asking.
- A local decision log, sealed like other app data, with every decision and any later correction. It keeps a hash of the state, never its text.
- Port of the calibration logic from `edgelesssys/privatemode-decisions` (MIT), with its notice in the file and in a new `THIRD-PARTY-NOTICES.md`.

## Capabilities

### New Capabilities

- `models/decisor`: answering choice questions with calibrated probabilities across heuristic, local and cloud tiers, and logging decisions and their corrections.

### Modified Capabilities

None.

## Impact

- New `src-tauri/src/chat/models/decisor.rs` and `decisor/` (heuristics, local tier, cloud tier, calibration, log, tests). Layer 1 (`models`).
- New data file `chat/decisor-log.json` (sealed when encryption at rest is on); `docs/architecture.md` lists it.
- `router.rs`, `local_models.rs` and `local_models/server.rs` are not changed: the local tier takes its endpoint through a small trait that R5.2's managed `llama-server` implements later.
- No new dependency, no user-facing string, no setting. No network call unless a caller passes a local endpoint or a cloud model the user set up.

## Out of scope

- Wiring the Decisor into routing, privacy escalation or the "why" in the interface (R5.8), and into approvals (R5.9). Nothing in the app calls it yet besides its tests.
- `/v1/systemone` and the Laya and Kev-4B models themselves: they need the managed `llama-server` (R5.2) and a download (R5.4). The local tier works with any generative model the server runs.
- Conformal prediction sets, rotated option orders and the "cost" prompt layout from privatemode-decisions.
- Fine-tuning Laya on the log (report 05 §4.5 principle c, later).
