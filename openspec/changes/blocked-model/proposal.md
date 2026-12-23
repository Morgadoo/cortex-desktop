## Why

On 22/12 the owner's chosen model ran out of quota. Fast, Balanced and Smart all pointed to it, and the failure card offered only Continue, which asked the same empty account again. The person could not tell that another model they already had would have answered. The card also waited through retries that could not help: a few seconds do not refill an account.

Roadmap phase R13 (finishing the personal version), from the owner's use of the app.

## What Changes

- A reply that fails for a reason another model can solve (out of credit, request limit, no access, model not allowed, region, service trouble, no answer) offers "Use another model" next to Continue.
- It opens the model picker on the models the person has configured, marks the one that failed and continues the same reply with the chosen one. The chat keeps that model; the default for new chats does not change.
- With Private on, or in a confidential chat, only models on this computer are offered. Nothing is sent until the person chooses.
- When there is no other model to offer, the card leads to Settings → Model.
- An out-of-credit answer is not retried. It goes to the backup model, when set, or to the card. Rate limits and overloaded services are retried as before.

## Out of scope

- Choosing another model automatically, beyond the backup model already set.
- Remembering which accounts are empty, or hiding their models elsewhere.
- Runs nobody watches (routines, headless): they keep ending with their report.
- A refused key: another model of the same service would fail too, and the sentence already says where to fix it.

## Capabilities

### New Capabilities

- `chat/model-recovery`: what a failed reply offers when another model can answer it.

### Modified Capabilities

None.

## Impact

`cortex-kernel` (classification), the turn engine (retry decision, which models failed, the error event), the model picker and the error card, five languages. No new network call and no stored data.
