## Why

R13.8a (phase R13, review of 19 December §5, item 14; `docs/roadmap-agentes.md` §3.7 and row V7). Automatic is meant to work alone inside what the person allowed and to stop at the edge. Today at least nine places decide whether a call asks, and they disagree: the same action runs, asks or is refused depending on where the turn started. Some answers fail open:

- `browser_act` submits forms with the person's saved logins without a card in Automatic, and also accepts `file://` addresses.
- Automatic in Code runs scripts on this computer, with the network, when nothing isolates them, and treats an unanswered risk check as "no explicit risk".
- A built-in tool nobody classified counts as one that only reads.
- Inside an agent's machine, a click asks only if the model says that it sends something.

The current specs also contradict each other: `permissions/code-auto` runs local work "regardless of isolation", while `permissions/approval-risk` says Automatic asks when no sandbox can run. R13.8b must not make this mix the promised default. The full list of differences, with file and line, is in `design.md`.

## What Changes

- **One decision.** One pure function in the kernel answers Run, Ask or Refuse for every tool call the engine makes: Chat, Code, workers, routines, messengers and the command line. The other gates become facts it reads or are removed.
- **Facts, not intentions.** The app works out a call's effect, place and target from the tool, its arguments and the real sandbox state. What the model says about its own action can add a card, never remove one. An unknown effect asks.
- **Inside the scope, no cards.** Reads, reversible edits and commands in the sandbox run. Sending, publishing, paying, deleting without a way back, administrator commands and secrets ask every time.
- **Missing isolation asks once per chat.** Where nothing isolates the work, one card explains it and covers that chat until revoked. The behaviour chosen on 20 December (never ask in an approved Code folder) stays as an advanced option.
- **Acting on a website asks once per site and chat**, for the assistant's browser, and once per chat for an agent's machine that can reach the network.
- **Revoking works at the next call.** Folders, grants and agent rules are read again before each call, not once per turn. Revoking also stops the background commands the grant allowed.
- **Workers use the task's grants**, instead of losing them with their temporary chat.

## Capabilities

### New Capabilities

- `permissions/automatic-scope`: the single decision, its inputs, what is in scope, and how scope is granted and revoked.

### Modified Capabilities

- `permissions/code-auto`: the approved folder replaces repeated cards, not isolation.
- `permissions/approval-risk`: sending and paying always ask when someone is watching; missing isolation asks once per chat; deleting in a task's own copy follows its restore point.
- `agents/machine-computer-use`: the stated intent no longer decides alone.

## Impact

`cortex-kernel/src/approval*`, `chat/turn/tools*`, `chat/turn/engine/{runner,handlers,steps}*`, `chat/turn/{external_turn,subagents}.rs`, `chat/storage/grants.rs`, `chat/toolkit/{sandbox,webpage}.rs`, `chat/cli/`, one advanced setting, a few card sentences in five languages and the related tests. No new dependency, service, network destination or stored file.

Linux is the target (owner decision of 22 December). macOS and Windows keep compiling and get the "missing isolation" path; checking them in the app is deferred.

## Size and split

M. A second package, R13.8a2 `automatic-scope-unattended`, S, finishes the row before R13.8b:

- a per-routine and per-messenger permission, off by default, to send messages and act on websites without asking. Until then, "Allow changes" keeps permitting that, as `permissions/approval-risk` says today; payments, publishing and unknown effects are already refused here;
- a routine that read untrusted content is refused at once instead of leaving a card nobody can see.

R13.8a is complete, and R13.8b can start, only when both are merged.

## Out of scope

- Changing or explaining the default mode (R13.8b). Chat and Code already start in Automatic in the code; R13.8b must confirm and explain it, not switch it on.
- Running ordinary Code folders in a sandbox. It would remove the "missing isolation" card on Linux and deserves its own package.
- What a search query can reveal to the configured search service. Confidential reads already block it (R5.10b).
- Confining external agent programs. Cortex sees only the permissions they ask for.
- A card that approves a whole plan with its scope (`plan-then-auto`).
