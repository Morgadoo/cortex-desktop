## Why

Roadmap phase **R6 (Agentes)**, package R6.21 `needs-you-messenger` (plan row added on 2026-12-17 at the owner's request, inspired by Raycast Agents' approvals from the phone). The owner's focus is the personal app: an agent working on the person's computer often stops on an approval card while the person is away from the desk. Telegram is already linked (Ligações → Messengers → Telegram, paired with a one-time code), but today it can only start chats; an approval waits in the app until its time runs out.

## What Changes

- **A request on the phone.** When an approval card is waiting, the person has paired a Telegram account and turned on "Ask for approval through the messenger" (off by default, behind "Mostrar opções avançadas"), Cortex sends one message per paired account: a short, plain description (the agent, the task, the tool it wants to use) and two buttons, ✅ Approve and ❌ Refuse. The message never carries the call's arguments, secrets or confidential content: for a chat that read confidential content, or while Privado is on, it says only "the agent X needs your approval — open the app", with no buttons.
- **Who can answer.** Each button carries a single-use, unguessable token bound to that approval and to the paired chat it was sent to. Only that chat can use it; a replayed or forged callback is refused. The first decision wins, from the app or from Telegram; the other side follows (the app's card closes, the message is edited to "Approved in the app", "Refused in the app" or "Expired").
- **Irreversible actions stay in the app.** A call that is irreversible or always asks (it deletes, sends, pays, submits, touches the app's own data, or the Decisor rates it hard to undo) is never approvable from Telegram by default: the message says "open the app to approve it". An advanced setting allows it, off by default, with a warning.
- **Audit.** The activity log (R6.11) records that an approval came from the messenger: channel `telegram`, which chat, and when. App decisions record channel `app`.
- **Both approval paths.** The chat's card (`base/approval.rs`) and the connectors' gate (`tools/approvals.rs`).

## Out of scope

- Scheduled runs: today they refuse instead of waiting (`Unattended`, `Autonomous`). R6.19 (`schedule-run-policy`, in parallel) makes them pause on an approval; this change leaves the hook (every waiting approval is offered to the messenger) and a TODO in design.md. Runs started from Telegram itself stay unattended.
- Slack and Discord approvals (the hook is messenger-neutral; only Telegram is built).
- "Always allow" from the messenger: only approve once or refuse.
- Any server or relay: Cortex keeps polling Telegram itself, so nothing reaches this computer from outside, and it works only while Cortex runs.

## Capabilities

### New Capabilities

- `connections/messenger-approvals`: answering an approval card from the linked messenger, what the message may say, who may answer, what stays in the app, and how the decision is recorded.

### Modified Capabilities

None.

## Impact

- `src-tauri/src/chat/base/remote_approval.rs` (new, layer 0), `chat/base/approval.rs`, `tools/approvals.rs`.
- `src-tauri/src/chat/integrations/telegram.rs`, `telegram_approvals.rs` (new, layer 3), `chat/commands/settings_commands.rs`.
- `chat/storage/audit` (`Channel`, `by`), the activity log view, the Telegram card in Ligações → Messengers.
- New strings in five languages.
