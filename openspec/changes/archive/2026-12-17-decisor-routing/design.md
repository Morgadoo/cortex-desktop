## Context

- R5.7 left the Decisor (`chat/models/decisor.rs`) with tiers (heuristics, the built-in `llama-server` through `SidecarSource`, Haiku 5.5 through `CloudModel`), a typed `Choice` trait, calibration and a sealed log with `label` and `refit`. Its only question, `Effort`, mirrors `router::route`.
- "Auto" (`auto/router`) exists only when the advanced "Auto model" card pins a fast and a strong model. `turn/engine/routing.rs::auto_route` swaps the reference before `profile_route` and writes "Auto chose X: reason." as a notice before the reply.
- Profiles (R2.4) resolve per turn in `profiles::resolve`; with Privado on they resolve only to models on this computer. `profiles::runs_here(reference)` says whether a concrete model is local.
- The privacy filter (`cortex-kernel/src/privacy.rs`) recognises emails, phone-shaped numbers (9 or more digits, which also covers a NIF), IBANs and card numbers (`Redactions::redact`), and passwords, keys and tokens (`sensitive_kinds`). Report 05 §4.5 adds a Decisor privacy question ("does the text have personal data or secrets?", `noul`) that blocks escalation to the cloud when p(yes) ≥ 0.3; §8.1 sends a private chat to local models only.

## Goals / Non-Goals

**Goals:** Automático routed by typed Decisor questions with each decision logged; a privacy block that no probability can override; the reason by each reply, correctable, feeding calibration; no change for an explicit model or profile.

**Non-Goals:** switching pillars (chat/code/agent) by mode; re-running an answer on a better model; starting or downloading a decision model.

## Decisions

### D1. Automático is `auto/router`, with profiles as its rungs

One idea, one place: the existing Auto reference becomes "Automático" and is always available. Its rungs are Rápido, Equilibrado and Inteligente (`profile/fast|balanced|smart`), resolved by `profiles::resolve` (so Privado applies). The advanced pins, when set, replace Rápido (fast pin) and Inteligente (strong pin); with Privado on, a pin that is not on this computer is ignored. `router::model_view` always lists Automático; `connect_model` sends an errand on Automático to Rápido's model (or the fast pin) as before.

### D2. Typed questions (`decisor/routing.rs`, layer 1 `models`)

- `Mode { Fast, Balanced, Smart }`, id `mode`, threshold 0.70 (report 05 §4.5, "modo"). Heuristic from `router::route`: a concrete signal (code, attachment, image, length, several questions, analysis words) gives Inteligente 0.9; otherwise Rápido 0.6, Equilibrado 0.3, Inteligente 0.1, below the threshold, so a model tier is asked.
- `Escalate { Answer, Escalate }`, id `escalate`, threshold 0.75 ("responder já vs escalar"). No heuristic: the concrete signals already chose Inteligente. Asked only when the chosen model runs on this computer and the strong rung is a different model. Escalate when a tier answered and p(Answer) < 0.75; when no tier answered (`Tier::None`), keep the chosen model, so a setup without a decision model behaves as the keyword router did.
- `Sensitive { No, Yes }`, id `sensitive` ("privacidade", block at p(Yes) ≥ 0.3). Heuristic: any hit of the privacy filter (redaction patterns or `sensitive_kinds`) is Yes at 1.0; otherwise no opinion. Asked of a Decisor with no cloud tier, ever: asking the cloud whether text may go to the cloud would send it there. `Tier::None` counts as No: only the filter and a local model can flag.

Reasons shown to the person come from a closed enum `RouteReason` (simple, everyday, hard, code, attachment, image, long, questions, analysis, escalated, sensitive, private), serialised as camelCase strings; the heuristic tier gives the signal's reason, a model tier gives the reason of the option it chose.

### D3. Which tiers run in the app

`decisor::routing::deciders(config_dir, cloud, record)` builds two Decisors, both recording to the log unless the chat is temporary; `cloud_reference(config_dir, state)` says which cloud model, if any, the router may use:

- **guard** (Sensitive): heuristics and the local tier (`SidecarSource`), never cloud.
- **router** (Mode, Escalate): heuristics, the local tier and, only when Privado is off, the filter found nothing, and the cloud provider the profiles use lists `claude-haiku-5-5`, the cloud tier on that model (`cloud::model_reference`). Otherwise no cloud request is made.

The cloud tier adds one short Haiku request when the heuristic is unsure (about a second); it never names Opus or Fable (R5.7 D5).

### D4. The hard privacy rule

After the Decisor has chosen, `enforce` runs on the concrete model:

1. Local mode is Privado on, or Automático's Rápido rung runs on this computer.
2. If the model is a cloud model and local mode holds: with Privado on, the cloud model is replaced (Privado never sends to the cloud); otherwise, when the filter or the guard flags the text as sensitive, it is replaced.
3. The replacement is the most capable rung on this computer (the chosen profile's local model, else Rápido's local model). With none, the turn stops with: "Not sent: this message has personal data, and Private keeps it on this computer, but there is no model here to answer it. Set one up under Settings → Model, or remove the personal data." (or the variant without Private).

`enforce` reads no probability: a confident Escalate or a cloud Mode cannot get past it. The decision log keeps what the Decisor chose; the route records the sensitive or private reason.

### D5. The reason by the reply (`cortex-store`)

`Conversation.routes: Vec<(usize, RouteNote)>` keyed like `notices` (index of the reply's first message), shifted and dropped with them on edits. `RouteNote { profile, model, reason, decision, corrected }`: `decision` is the Mode decision's log id (none for a temporary chat), `corrected` the profile the person said it should have used. `turns()` puts it on `Turn.route`. It replaces the old "Auto chose X" notice. The engine passes it through `TurnRequest.route` (replacing `route_note` for Automático only; other notes keep `route_note`); `apply_request` stores it with the reply. `deciders` takes the cloud model from the engine (`Host::connect_model`), since `models` cannot reach the turn layer.

### D6. Correcting

`chat_correct_route(id, index, profile)` (thin, in `conversations_commands.rs`): finds the route at `index`, calls `decisor::log::label(decision, profile)` and `log::refit`, stores `corrected`, saves. A route without a decision id (temporary chat) is stored but not logged. Returns whether it was a correction or a confirmation.

### D7. Interface (`webview/pages/app/chat/route-reason.ts`)

`routeReason(conversation, turn)` returns, for a turn with a route: in simple mode a small icon button ("Why this model?") in the reply's actions row; in advanced mode a pill "Rápido — pergunta simples". Both open a popover with the reason sentence and "Should have used:" Rápido · Equilibrado · Inteligente; picking one calls the command and shows "Thanks. Automático will learn from this." The label and the short reason are separate translated strings shown side by side, never concatenated. CSS uses tokens only. The composer's model picker gets an "Automatic" row above the profiles.

## Approval and sandbox

Nothing runs commands, reads files or lets a model act. The Decisor returns probabilities; the privacy rule can only keep data on the computer, never send more out.

## Platforms

Pure Rust and the existing webview: the same on Linux, macOS and Windows.

## Risks / Trade-offs

- [Phone-shaped numbers over-match: an order number with 9 digits counts as personal data] → the block keeps the message local, which errs on the safe side; it only applies in local mode.
- [Health data has no pattern] → only the local tier can flag it; without a local decision model it is not caught. Said in the docs; Laya (R5.4) improves it.
- [A cloud Decisor call per unsure message] → only Haiku 5.5, only on the person's provider, skipped in Privado or with personal data.
- [Rewriting the log per decision] → two or three decisions per message; R5.7's risk note stands.

## Migration Plan

None: older conversations have no routes; the old notices stay as they were.
