## Why

Roadmap phase **R6 (Agentes)**, package R6.11 `audit-log`, from the alignment audit of 2026-12-17 §7 ("Auditabilidade do produto"), report 07 §6.8 ("Auditoria") and report 09 §6.6 ("Registo de auditoria"). The owner's brief: auditability matters most in an AI app.

Cortex already keeps an activity log (`chat/audit/<year-month>.jsonl`), but the audit found it cannot answer "what did the AI do, and what left this computer?":

- Nothing records what was sent to a cloud provider (which provider, which model, how much, which artifacts).
- The log can be edited or cleared without a trace, and it stops writing in silence at 50,000 entries a month (`audit.rs:69`).
- Approvals do not say who decided: the `agent` field is always empty (`base/approval.rs:127`), a timed-out card is recorded as "denied", the same as the person's refusal, and approval arguments skip the vault mask.
- "Always allow" lives only in memory, per chat (`state.rs:40`): no list, no way to revoke, gone at the next start.
- External agents' (ACP) tool calls, the route and model of each answer, and scheduled agent runs are not in the log.
- It is encrypted only when the app's general switch is on (off by default), and a tool's result, 300 characters of it, can quote a confidential artifact read by a local model.
- There is no view in the interface: only counts.

## What Changes

- **One log, more events.** The existing activity log (`chat/storage/audit`) becomes the one audit record for every AI action (no second mechanism). Each entry has a closed `kind`: `tool`, `approval`, `route`, `egress`, `grant`, `revoke`, `agent_run`, `external_tool`, `cleared`, `retention`.
  - Tool calls keep tool, redacted arguments and a short result; after the turn read confidential or restricted content, only ids and a hash are kept.
  - Each turn records its route: model, local or cloud, profile, the Decisor's reason and its decision id.
  - Each request to a cloud model records provider, model, message count, byte count, a hash of the request and the ids of artifacts sent; never content.
  - Approvals record who decided (`user` or `timeout`), when, the agent, and the outcome (`approved`, `approved_always`, `denied`, `timed_out`), for both approval paths (the chat's card and the connectors' gate).
  - Scheduled and manual agent runs record start and end, with a field for R6.8's run report.
  - ACP agents' tool calls are recorded as `external_tool`.
- **Integrity.** Every entry carries the previous entry's hash; the log rotates into numbered segments instead of stopping; a head file anchors the chain across rotation and retention. Verification detects an edited, deleted or reordered entry and a missing segment or tail, and says where.
- **Privacy.** `chat/audit` is always sealed with the at-rest key (like the artifact store, decision B5), whatever the general switch says. Every text field passes the vault mask and the secret-shape mask.
- **Retention.** Default 90 days (report 09 §6.6), shown in the card; 30 days, a year and forever behind advanced options. Clearing leaves a `cleared` entry that continues the chain.
- **"Always allow" grants** are persisted per chat (`chat/grants.json`), honoured on every path that offers the button, listed in Settings → Privacy with a way to revoke each, and recorded when granted and revoked.
- **Interface.** The Activity log card moves to Settings → Privacy (advanced, because the basic level holds fifteen settings; "Your data", which is basic, gets an "Activity log" button so everyone can reach it) and opens a "Registo de atividade" view: filters (chat or agent, tool, cloud only, approvals), whether the chain verifies, export as JSON Lines with the chain head (CSV stays for spreadsheets).
- **Security and privacy review** of the change, written in design.md.

## Capabilities

### New Capabilities

- `permissions/activity-log`: what the activity log records, how it is protected, kept, verified, shown and exported, and the "Always allow" grants.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/storage/audit.rs` becomes `chat/storage/audit/` (`mod.rs`, `chain.rs`, `export.rs`); new `chat/storage/grants.rs`.
- `cortex-store/src/at_rest.rs`: `chat/audit` joins `ALWAYS_SEALED`; the lock without a key covers every always-sealed folder.
- Call sites: `turn/engine/runner.rs`, `turn/engine/steps.rs`, `turn/engine.rs`, `turn/host.rs`, `turn/external_turn.rs`, `turn/tools.rs` (one guard), `turn/engine/scheduled.rs`, `models/connect.rs`, `models/acp.rs`, `models/artifact_gate.rs`, `base/approval.rs`, `tools/approvals.rs`, `chat/state.rs` (the in-memory grants go).
- Commands: `chat_audit_summary` (verification and retention), new `chat_audit_view` and `chat_grants`; `chat_export_audit` writes JSON Lines.
- Settings schema: `activity-log` moves to Privacy (advanced), new `allowed-in-chats` and `activity-log-retention` (Privacy, advanced); "Your data" (basic) opens the log. Webview: `settings/activity-log.ts` (new), `settings/profile.ts`; five languages.

## Out of scope

- Computer-use replays (screenshots, video): report 07 §6.8 asks for them; they belong with R6.4's actions and a replay package. R6.4's computer actions are recorded as ordinary tool calls.
- Artifact lifecycle events (create, export, share, delete) from report 09 §6: R8.9/R8.26.
- Egress from voice, image generation, embeddings and the local API server (`api_server`): they are named in design.md as not yet recorded.
- An external anchor for the chain (a signature, a remote witness): a local hash chain detects tampering by anything without the at-rest key; it cannot stop someone holding the key from rewriting the whole log. Stated in design.md.
- The Decisor's own log (`decisor-log.json`) stays where it is; route entries link to it by decision id.
- No data or settings migration: old `AAAA-MM.jsonl` files are left in place and ignored.
