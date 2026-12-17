# Tasks: decisor-approval-risk

## 1. The order in the kernel

- [x] 1.1 `cortex-kernel/src/approval.rs`: `Level` (Allow < Ask), `RiskLevel`, `RiskScore::raise`, `with_decisor` as `max` (design D1)
- [x] 1.2 Tests: a property test over many random and malformed scores (the final gate is never below the base); a destructive call's base is Ask and stays Ask in every mode with a 0% score; `raise` only passes at P(routine) ≥ 0.9

## 2. The question and asking it

- [x] 2.1 `chat/models/decisor/risk.rs`: `Choice` for `RiskLevel` and its heuristic (D2); tests for its signals and for silence on routine calls
- [x] 2.2 `chat/turn/approval_risk.rs`: `assess` with the 400 ms limit, no cloud tier, recording outside temporary chats (D3)
- [x] 2.3 `turn/tools.rs::execute`: base gate, `assess`, the `asked` argument; the runner passes it; terminal `start` in Auto consults it
- [x] 2.4 Tests: a destructive call asks in every mode whatever the Decisor says (scripted Decisor at 0%); a raised ask in Full auto and Edits on its own; timeout and failure fall back to the base gate; no Decisor card after a card already shown; Plan, Unattended and Autonomous never consult it

## 3. The card

- [x] 3.1 `exposure.rs`: split `gate` into a read-only `assess` and the counting `gate`; `ToolRegistry::untrusted_reason`; tests that the look counts no link and matches `admit`
- [x] 3.2 `base/approval.rs`: `Why` and `request_approval_why`; `Host::approve_why` (default, `TauriHost`, sub-agents); payload `reason.kind = "decisor"` with `level`, and `untrusted`
- [x] 3.3 `webview/pages/app/chat/approvals.ts` and `core/api.ts`: the Decisor's sentence by level and the untrusted-content line; a test that the sentence is shown
- [x] 3.4 Translate the new strings into pt (tu), es, fr, de and ar; `npm run check:i18n`

## 4. In the app

- [x] 4.1 On :99 with a fresh home and Haiku 5.5: a file deletion asks in Full auto; a Decisor-raised ask shows its sentence; screenshots

## 5. Review and checks

- [x] 5.1 Security review of the diff (caching, the confirmed flag, mode shortcuts, always-allowed); write the findings under "Revisão de segurança" in design.md and fix what it finds
- [x] 5.2 track.md and the plan row R5.9 in progress
- [x] 5.3 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate decisor-approval-risk --strict`; all pass

## 6. "Always ask before sending messages and paying"

- [x] 6.1 `AccountSettings.always_ask_to_send` (off), `settings::always_ask_to_send`, `approval::sends_or_pays` shared with the heuristic, `always_asks` in `turn/tools.rs` (D5)
- [x] 6.2 The switch under Tools (advanced) in the schema and `permissions.ts`; strings in five languages
- [x] 6.3 Tests: off keeps today's behaviour (Decisor asks in Full auto, Autonomous sends); on asks in Ask, Edits on its own and Full auto and stops Plan, Unattended and Autonomous, even with a 0% Decisor score
- [x] 6.4 App check on its own display (:117): the switch is under Tools and access behind "Show advanced options", off by default, found by searching "pagar"; turning it on saves `always_ask_to_send: true` to the account file. All checks rerun after the rebase onto 28b7e367 (1,367 Rust tests, 328 interface tests)
