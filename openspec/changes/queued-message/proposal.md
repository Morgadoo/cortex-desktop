## Why

R2 (Chat). In a trial on 22 December a message sent while the assistant worked was marked "Queued". When the reply failed it stayed there, with no way to send, edit or remove it. When the app closed it was gone, with no word. The message box also said that Enter "sends it now", while the message in fact waited for the task's next step. Once reopened, a chat without an answer no longer said why.

## What Changes

- Guidance sent to a running task is kept on this device until the task has it. If the turn ends first, it joins the messages already queued for that chat, where it can be sent, edited or removed.
- After a failure, a stop, a limit or a restart, nothing in that queue goes by itself, also not after a later turn.
- A temporary chat's messages and drafts stay in memory.
- The message box, the note and the button say what really happens: the message joins the task at its next step, or goes when the task ends. The second now also holds when the person is looking at another chat.
- A chat keeps how its last turn ended without an answer, and its card says it: the reason of the failure, that the person stopped it, or that Cortex closed.

Out of scope: retrying for longer during an outage, the state of a provider in Settings, guidance given to a run started outside the window, and what is being typed and was not sent yet.

## Capabilities

### New Capabilities
- `chat/waiting-messages`: what happens to a message written while a turn runs, and what a chat without an answer says.

## Impact

The queue the window already keeps, the turn loop and one optional field in the saved conversation, which older versions ignore. Five translations. No new setting or network request. The behaviour is the same on Linux, macOS and Windows; for now it is verified on Linux only, by the owner's decision of 22 December.
