# Proposal

## Why

P0.1, a confidentiality fix for routines (R6; it completes the boundary of R5.10 and R5.10b). When a routine finished, its webhook received the text of the chat's last message, whatever that message was. The answer of a confidential or temporary chat, of another turn in the same chat, or of a failed run could leave the computer, and a redirect could carry it to an address nobody had chosen.

## What Changes

- Post the final answer only for a verified run whose exact turn is still what the chat and the routine have saved and, for an agent, whose results were published and read back.
- Post only how the run ended for every other run that is safe to mention.
- Post nothing for temporary or confidential chats, runs that read confidential or restricted content, results classified so, and runs whose identity cannot be confirmed.
- Make one request, without following redirects, and keep the address and the network error out of the log.
- Say it in the routine editor's help text and in `docs/network.md`.

Out of scope: webhook signatures, retries, a delivery history and activity-log receipts for webhooks, and hooks, connectors and other exits that R5.10b covers.

## Capabilities

### New Capabilities

- `agents/routine-webhook`: what a routine's webhook receives when a run ends, and when it receives nothing.

### Modified Capabilities

None.

## Impact

The scheduled run, the turn engine (it reports the gates and the end of the turn), the run result writer and the webhook sender, all in Rust, and one help text in the routine editor. The JSON fields stay the same; `answer` is empty when only the state is sent. No new dependency, service, setting or stored format. Verified on Linux; macOS and Windows share the code and their check is deferred by the owner's decision of 22 December 2026 to work on Linux only for now.
