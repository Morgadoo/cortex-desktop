# Tasks: decisor-routing

## 1. Questions and the routing decision

- [x] 1.1 Add `decisor/routing.rs`: the `Mode`, `Escalate` and `Sensitive` choices with their heuristics, `RouteReason`, the `Rungs` trait (what each profile resolves to, and on this computer), `route` (Mode, then Escalate) and `enforce` (the privacy rule) (design D2, D4)
- [x] 1.2 `deciders`: the guard Decisor (heuristics and local tier only) and the router Decisor (plus Haiku 5.5 only when allowed), both recording to the log unless the chat is temporary (D3)
- [x] 1.3 Tests with fake tiers: a simple message goes to Rápido and a hard one to Inteligente with their reasons; a model tier's answer gives the option's reason; a local Rápido escalates when the local tier says it cannot answer, and does not when no tier answers; each decision is in the log

## 2. The privacy block

- [x] 2.1 `enforce` keeps text with personal data off cloud models in Privado and in local mode, replacing the model with the local rung or stopping with a clear sentence; Privado never uses a cloud model
- [x] 2.2 Test "Texto com dados pessoais não vai para a cloud": NIF, IBAN, phone, email and a password stay local even when the Decisor says to escalate with certainty; health data stays local when the local tier flags it; the guard never calls the cloud tier; the same text without personal data does go to the cloud

## 3. Wiring into turns

- [x] 3.1 `router.rs`: Automático always listed; its rungs (pins or profiles); `connect.rs` errands on Automático use Rápido's model
- [x] 3.2 `cortex-store`: `RouteNote`, `Conversation.routes`, `Turn.route`, shifted and dropped with edits like notices; regenerate the TypeScript types
- [x] 3.3 `turn/engine/routing.rs::auto_route` uses the Decisor (async), passes the route through `TurnRequest.route`, and `apply_request` stores it by the reply (keeping `engine.rs` within its budget); the stop sentence becomes the turn's error
- [x] 3.4 Tests: an explicit model and an explicit profile are left untouched and nothing is logged; a turn on Automático stores its route on the reply

## 4. The why in the interface and the correction

- [x] 4.1 `chat_correct_route` command: labels the decision, refits, stores `corrected` (D6); test that a correction is logged as corrected and a confirmation as confirmed
- [x] 4.2 `chat/route-reason.ts`: the info button (simple mode) or pill (advanced) with the reason and "Should have used"; in the reply's action row; CSS on tokens
- [x] 4.3 The model picker offers Automático above the profiles
- [x] 4.4 UI test for the reason pill and the info button
- [x] 4.5 Strings: `node scripts/ui-strings.mjs` and translations in pt (tu), es, fr, de, ar

## 5. Docs and checks

- [x] 5.1 `docs/architecture.md` (routing in `models/`), track.md and the plan row R5.8 in progress
- [ ] 5.2 Run the checks of CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate decisor-routing --strict`
- [ ] 5.3 Try it in the app: Automático on a simple and a hard question with their reasons; a fake NIF in Privado stays local or is refused with a clear sentence
