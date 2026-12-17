## Why

Roadmap phase **R5 (Modelos)**, package R5.9, from report 05 §4.5 (the "Risco de aprovação" row and principle d) and the R5 "Feito quando": a destructive action always asks for approval, whatever the Decisor says. R5.7 built the Decisor but nothing calls it. In Full auto and "Edits on its own", a call that changes something runs without a card unless it matches the kernel's list of calls that are hard to undo; a second opinion that can only add a card makes those modes safer without making them noisier for routine work.

R3.12 left a follow-up too: when the chat's approval mode asks about a call, the user's "yes" also answers the untrusted-content gate, but the card never says the chat read untrusted content.

## What Changes

- The kernel gains a gate order, Allow < Ask, and a risk score on the report's scale (0 routine … 3 destructive). The final gate is `max(base, decisor)`: the score can turn Allow into Ask and nothing else. A call the kernel already finds hard to undo (its existing `risk` list, deletions, the app's own data) asks in every mode in which someone is watching, as before, and the Decisor is not even consulted for it.
- A new action-risk question for the Decisor, with a heuristic tier taken from the criteria Auto mode's check already uses (sending or publishing, spending money, system and credential files), and the local tier when a local model is being served. No cloud tier: tool inputs may hold personal data and the answer must come within a few hundred milliseconds.
- The chat's tool path asks the Decisor about a call that can change something and that the mode would let run, with a 400 ms limit. A failure, a timeout or no answer leaves the base gate unchanged. Scheduled runs, where nobody can answer, do not consult it.
- When the Decisor raises an ask, the approval card says why in one short sentence (one per level), translated into the five languages.
- An advanced setting, "Always ask before sending messages and paying", off by default (the owner's rule: where several behaviours are valid, the user chooses). On, a tool that sends messages or pays (by name, one kernel definition the Decisor's heuristic also uses) asks in every mode and is refused in scheduled runs. It only adds to the base gate.
- Every card the chat's approval mode shows also says when the chat read untrusted content and the untrusted-content gate would ask about the call, so the one "yes" that answers both gates is an informed one.

## Capabilities

### New Capabilities

- `permissions/approval-risk`: the Decisor's risk score on tool calls, which can only add an approval, and what the approval card says about it and about untrusted content.

### Modified Capabilities

None.

## Impact

- `src-tauri/crates/cortex-kernel/src/approval.rs`: `Level`, `RiskLevel`, `RiskScore`, `with_decisor`.
- `src-tauri/crates/cortex-tools/src/exposure.rs` and `registry/dispatch.rs`: a read-only look at what the untrusted-content gate would say about a call.
- `src-tauri/src/chat/models/decisor/risk.rs` (new): the action-risk question and its heuristic.
- `src-tauri/src/chat/turn/approval_risk.rs` (new), `turn/tools.rs`, `turn/host.rs`, `turn/subagents.rs`, `turn/engine/runner.rs`, `base/approval.rs`: asking the Decisor and the card's reasons.
- `webview/pages/app/chat/approvals.ts`, `core/api.ts`: the Decisor's sentence and the untrusted-content line on the card; three new strings in five languages.
- `settings.rs`, `settings/schema.rs`, `webview/pages/app/settings/permissions.ts`: the new per-account switch under Tools (advanced), three new strings.
- No new dependency or network call. Decisions are logged to the Decisor's local log (a hash of the action, never its text), except in temporary chats.

## Out of scope

- The cloud tier for approvals, and the Decisor in routing (R5.8).
- Changing the kernel's list of destructive calls, or what Ask, Plan and the scheduled modes do.
- The code sandbox's `run_code` gate (its own isolation rules), the built-in tools' change gate, and an agent's per-tool policy: none of them is a connector call scored here.
- Labelling Decisor approvals from the user's answers (calibration from the log stays R5.7's).
