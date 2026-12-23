## Why

R13.8a2 (phase R13, split from R13.8a; review of 19 December §5, item 14; owner decision of 22 December in `docs/reports/DECISOES.md`). A routine with "Allow changes" may today also send messages and act on websites. The switch says "write files or run commands", so a person who wanted a report saved in a folder also gave leave to write to other people. The two are different trusts and need two answers.

A run with nobody there is also where content from outside needs the most care: what others wrote should not decide, unseen, what is sent and to whom.

## What Changes

- **A switch of its own**, "Send messages and act on websites", in each routine and each messenger. Off by default. It depends on nothing else: a routine can send without being allowed to change files, and the other way round.
- **"Allow changes" stops covering both.** With the new switch off, a routine that pauses asks, and one that refuses and continues leaves the step out and says so.
- **On, it sends and acts on websites without a card, and nothing more.** Publishing work, paying, changing a connected service and tools whose effect is unknown keep asking, or are left out.
- **On a website it stops before a payment** that the app can recognise, and says that the person has to do that step.
- **Content from outside asks once more.** After the run reads a page, a message, a feed or a connector's answer, sending asks, and so does acting on another website. A routine that cannot ask leaves the step out and says why. The pages of the website it is acting on do not count, as in R13.8a.
- **A routine that sends today says so itself, before it matters.** See below.
- **A messenger says in its reply** what it did not do and where to allow it. Today only the model is told.
- **A chat started from Telegram can ask there.** With "Allow irreversible actions from the messenger" on, a step that needs a yes arrives in that chat with everything it sends and the two buttons. Without that setting nothing changes.

### What happens to a routine that sends today

A routine with "Allow changes" that has sent something or acted on a website by itself stops doing it without asking. It is not switched on silently, and its person does not find out from a message that never arrived:

1. **When Cortex starts** after the update, one notification names the routine and says that it needs an answer. The same row is in "Needs you", in Activity.
2. **In Routines and on its agent's page**, its row says "It used to send messages or act on websites by itself. Choose if it still may", with one button, "Choose", which opens the routine at the switch. Saving the routine, on or off, is the answer, and the row goes back to normal.
3. **Until there is an answer, nothing is dropped.** If it runs first, it waits at that step with a card, even if it is set to refuse and continue, for as long as the routine lets a card wait. After the answer it follows its own setting again.

Only routines that did this are asked about. A routine with "Allow changes" that never sent anything, and a person who has none, see one more switch, off, and nothing else. A routine with "Always ask before sending messages and paying" on did not send by itself, so it is not asked about either.

For a messenger the person is in the conversation, so its first reply that leaves something out says it: what it did not send, and the name of the switch in Connections.

## Capabilities

### New Capabilities

- `permissions/unattended-sending`: the permission, what it covers, what content from outside does to it, and how a routine or a messenger says that it needs it.

### Modified Capabilities

- `permissions/approval-risk`: "Allow changes" no longer lets a routine send; the setting "always ask" wins over the new switch.
- `agents/unattended-trust`: the messenger's own words name the new switch.
- `agents/needs-you-list`: a routine that waits for this answer is listed.
- `connections/messenger-approvals`: a chat started from the messenger asks there, with what the step sends in full.
- `agents/machine-computer-use`: with the switch on, an action that says it sends runs; one that says it pays, or says nothing, still asks.

## Impact

`cortex-kernel/src/approval/decide.rs` (one rule), `chat/turn/tools/{facts,admit}.rs`, `chat/turn/scope/current.rs`, `chat/base/scheduled_runs.rs`, `chat/automation/tasks*`, `chat/turn/engine/{scheduled,request}.rs`, `chat/integrations/{telegram,slack,discord}.rs`, `chat/toolkit/webpage.rs`, the routine editor and list, the three messenger cards, Activity, and new strings in five languages. No new dependency, service or network destination.

One optional field on a routine and one on each messenger. Nothing stored is rewritten: a routine without the field is one whose person has not answered.

The switch is visible without "Show advanced options". A result that says "turn on this switch" must not name one the person cannot see, and it decides what leaves the computer.

Linux is the target (owner decision of 22 December). Nothing here depends on the system; macOS and Windows are not checked.

## Size

M rather than the S in the plan: the rule itself is small, and the notice and the payment stop are what make it safe to switch over.

## Out of scope

- A permission to publish or to change connected services with nobody there.
- **Recipients written in the instructions, and a routine's result sent to its person.** "Every morning read my mail and send me a summary" asks at each run, because it reads mail first. Both are R13.8a4, after R13.8b (`design.md`, D4).
- Buttons in Slack and Discord, which have none today.
- A restore point for a Code folder (R13.8a3) and the default mode (R13.8b).
