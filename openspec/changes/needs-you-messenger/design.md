## Context

An approval card waits in `base/approval.rs::request_approval_why` (the chat's card, 15 minutes) or in `tools/approvals.rs::InteractiveApprovalGate` (the connectors' gate, 120 seconds), both on `PendingApprovals`: `register` gives a request id and a oneshot receiver, `respond` delivers the first answer and removes the waiter under its lock, so a second answer gets `Answer::Unknown`. Both paths record the decision in the activity log through `approval::decided`.

Telegram (`integrations/telegram.rs`) long-polls `getUpdates`; pairing stores Telegram user ids in `chat/telegram.json` (`paired`). In a private chat with a bot the chat id is the user id, so "the linked chat" is a paired id.

## Goals / Non-Goals

Goals: approve or refuse a waiting card from Telegram, safely, with the same audit record; simple by default (off). Non-goals: scheduled runs (R6.19), Slack/Discord, "Always allow" from the phone, any server.

## Decisions

### D1. Two modules, one per layer

- `chat/base/remote_approval.rs` (layer 0): messenger-neutral. `Remote`, a `ChatState` part (no new static), holds the requests offered elsewhere, the tokens issued for them and who decided; `Card`, the facts a messenger may tell; the `Courier` trait a messenger implements. `approval.rs` and the connectors' gate call `Remote::offer` after `register` and `Remote::settle` after the decision, whatever the run is.
- `chat/integrations/telegram_approvals.rs` (layer 3): the Telegram courier. Formats the message in the interface's language (`ui_text`), sends it with an inline keyboard, edits it when the card is settled, and handles `callback_query` updates from the polling loop. Registered on `Remote` when the Telegram loop starts, removed when it stops.

Base never names Telegram; integrations call down into base and `PendingApprovals`. `scripts/check-layers.py` holds.

### D2. Tokens

Each button's `callback_data` is a token of 128 random bits (`rand::fill`, 32 hex characters, within Telegram's 64-byte limit), bound to (request id, approve or refuse, chat id). Tokens live only in memory, so a restart voids them. The first use of any token of a request removes all of that request's tokens: single use. A token from a chat other than its own is refused and not consumed (the real chat can still answer). An unknown token (replayed, forged, or for a request already settled) is refused with "This request is no longer waiting." The callback must also come from a paired user in its own private chat (`from.id == chat.id`, `from.id` in `paired`). Token lookup is a hash-map lookup; a timing side channel through Telegram's servers is not a practical attack on 128 bits.

### D3. First decision wins

`Remote::answer` holds `Remote`'s lock while it calls `PendingApprovals::respond` and, only when that returns `Delivered`, notes who decided. `Remote::settle`, called by the waiting side after its receiver fires, takes the same lock, so it always sees the note. If the app answered first, `respond` returns `Unknown` and Telegram is told the request is no longer waiting. Lock order is always `Remote` → `PendingApprovals`; nothing takes them the other way round.

The other side follows: a decision from Telegram emits `tool:approval_resolved` so the page drops the card; every settle tells the courier, which edits the message ("Approved in the app", "Refused in the app", "Approved here", "Refused here", "Expired: nobody answered in time") and removes the buttons. A message whose send finishes after the card settled is edited at once (the courier keeps the last settled ids).

### D4. What stays in the app

`remote_approval::irreversible` is true when the call is risky by the kernel's rules (deletes, rewrites history, formats…), always asks (`Why::always`: the app's own data, sending or paying under "always ask", a machine action that sends, pays or does not say what it does), sends or pays by its name (`sends_or_pays`), is marked irreversible inside a machine (R6.4 `machine_outbound`), or the Decisor rated it `hard_to_undo` or `destructive`. Such a card gets the message without buttons and "Open the app to approve it." The Telegram setting `approveIrreversible` (advanced, off, with a warning) gives them buttons too.

### D5. What the message says

Only: the agent's name (or "The assistant"), the task (the chat's title, passed through the secret-shape mask, since the first message titles a chat until a title is made, and clipped to 80 characters), and the tool (`tool_name (connector)`). Never the arguments, the result or the reason's free text. Sent as plain text (no `parse_mode`), so a title cannot inject markup. When the chat is marked confidential (R5.10: it already let confidential or restricted content through; the flag is saved before tool calls run) or Privado is on, the message is only "{agent} needs your approval. Open the app." with no buttons: nothing about the work leaves the computer.

### D6. Audit

`audit::Entry` gains `channel` (`app` or `telegram`) and `by` (the Telegram chat id). `approval::decided` takes `Who` (`Person`, `Clock`, `Messenger(…)`) instead of a `timed_out` flag; a messenger decision keeps decider `user`, channel `telegram`, `by` the chat, and the entry's `at` is when it was decided. The CSV export gains `channel` and `by` columns; the activity log view says "From Telegram".

### D7. Settings (default plus a setting)

In `chat/telegram.json`: `approvals` ("Ask for approval through the messenger", off) and `approveIrreversible` (off). Both shown on the Telegram card only with "Mostrar opções avançadas". The polling loop runs when answering messages or approvals is on; with only approvals on, incoming messages are ignored and only button presses are read (`allowed_updates` adds `callback_query`).

### D8. Scheduled runs (hook for R6.19)

Scheduled runs today never wait: `Unattended` refuses a call that would ask, `Autonomous` refuses a risky one, in `turn/tools.rs`. Every card that does wait goes through `request_approval_why`, which offers it to `Remote`. **TODO(R6.19):** when `schedule-run-policy` pauses a scheduled run on an approval, it must wait through `request_approval_why` (or `Host::approve_why`); it then gets messenger approval with no change here. Interactive chats, manual agent runs and agents' chats work now.

## Security review

Done on the branch diff (`git diff master...`), the equivalent of `/security-review`: trust boundaries (Telegram's callbacks, the message leaving the computer), authentication of answers, races, leaks to Telegram and to the logs. Findings and answers:

- **Spoofed or replayed answers.** Only callbacks from Telegram's API reach the loop (Cortex polls with its own bot token). A callback must come from a paired user in its own chat and carry a live 128-bit token bound to that chat and request; tokens are single use and dropped when the card settles. Tests cover a forged token, a replay, another chat and a non-paired user.
- **Escalation through the phone.** Irreversible and always-ask calls are not approvable from Telegram by default (D4); "Always allow" is never offered there. A stolen phone with an unlocked Telegram can approve routine calls only while a card waits, the same reach as the existing "Allow changes" switch.
- **Leaks.** The message carries no arguments; confidential chats and Privado send only the agent's name (D5). The bot token is read from the keychain and never logged. Found in review: reqwest's error text includes the request URL, which holds the token (`/bot<token>/…`), and the polling loop logged it on a network error; `call` now drops the URL (`without_url()`) before it formats the error.
- **Races.** First decision wins by `PendingApprovals`' lock (D3); a double press gets "no longer waiting".
- **Denial of service.** A flood of callbacks costs a hash lookup each; nothing is written to disk for refused ones.
- **Network.** Only Telegram, which the person set up; nothing is sent while the setting is off.
- **Secrets in the title.** Found in review: before a title is made, a chat's title is its first message, which may hold a pasted key. The task line goes through the secret-shape mask (test: a pasted `sk-ant-…` key never reaches the card).
- **Verified in the app** (own Xvfb, fresh HOME, mock keyring, fake Bot API): a forged token and another chat's press were refused, Approve from the fake messenger let the run continue (the file was written), the replayed press was refused, the message was edited to "✅ Aprovado aqui."; a second card approved in the app edited its message to "✅ Aprovado na app." and the late Refuse was refused; the activity log showed "Pelo Telegram" on the first approval only and the chain verified; the app log never held the bot token.

## Real check

No Telegram bot is configured in the owner's environment, so the check used a fake Bot API (`CORTEX_TELEGRAM_API`) and no real person was messaged. Results are in the security review above.

## Risks / Trade-offs

- Telegram's servers see the agent's name, the chat title and the tool name of non-confidential cards. Accepted by turning the setting on; the setting's help says so.
- A message can stay with buttons if Cortex quits while a card waits; pressing one then answers "no longer waiting".
