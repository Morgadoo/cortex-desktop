## Why

Roadmap phase **R6 (Agentes)**, polish after the real runs of R6.4 (`machine-computer-use`), R6.5 (`machine-live-screen`) and R6.6 (`machine-take-control`). Their screenshots showed five things a person notices at once:

- The approval card for a click in the agent's machine read "Permitir Computer to use Computer?": English pieces glued into a Portuguese frame, naming a tool as if it were the actor.
- The card's reason was half English: "Pergunta mesmo no modo atual: it sends something to other people or services." The kernel says why a call asks in English (R5.9); the page translated the frame but not the reason.
- Tool rows in the transcript showed raw names, "Computer" above all, and a few other built-in tools as humanized identifiers.
- Agent avatars were empty boxes in the sidebar and on the agent page: the avatar is an emoji, emoji are the system's since R8.1 removed the Fluent pack, and a system without an emoji font draws a box.
- After the agent page was opened and the chat opened again during a run (the R6.6 pause and resume), the agent's messages of the running turn showed twice.

The R6.6 design also moved the countdown bar to the top after it covered the composer; at the top it covered the chat's title.

## What Changes

- The approval card asks a whole sentence that names who acts and what it would do: "Allow the agent {0} to click on its machine's screen?", "Allow the assistant to write a file?", and for a Ligação's tool "Allow the assistant to use {0} from {1}?" with the tool's own name. Five languages; pt with "tu".
- Every reason the kernel gives for asking in every mode is interface text, so the card's "This asks even in the current mode: {0}." is translated whole. A webview test keeps the list in step with the kernel.
- Built-in tools get human labels and icons in the transcript ("Used the screen", "Read a document", …); a Ligação's tools keep their names.
- An agent's avatar tile shows its emoji when the system can draw it and the agent's initial otherwise; a list option leaves the emoji out instead of showing a box.
- While a turn runs, the chat draws its steps once, from the live view: the stored copy, saved after each step, is left out until the turn ends.
- The countdown bar sits under the chat header.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `permissions/approval-risk`: the card's question names the actor and the action; reasons are translated.
- `chat/streaming-render`: a running turn's steps are drawn once.
- `ui/appearance`: an emoji avatar the system cannot draw falls back to the initial.

## Impact

- Webview only: new `chat/approval-title.ts`, `chat/live-overlap.ts`, `ui/avatar-text.ts` and their tests; `chat/approvals.ts`, `chat/approval-reasons.ts`, `chat/tool-labels.ts`, `chat/transcript.ts`, `chat/chat-view.ts`, `styles/app/pages/agent-machine.css`, and the avatar call sites (`pages/agent-list.ts`, `pages/agents.ts`, `pages/tasks.ts`, `pages/agent-market.ts`, `chat/home-view.ts`, `chat/conversation-menu.ts`, `chat/composer/menus.ts`, `shell/search.ts`).
- About 80 new strings in five languages; ten old pieces ("writing a file", "Allow {0}?") are gone.
- No Rust change, no stored data, no setting, no network call.

## Out of scope

- Translating Auto's own reason: it is the check model's sentence, in whatever language it wrote.
- Bundling an emoji font: emoji stay the system's (R8.1).
- The approval card in messengers (R6.21) and schedules (R6.19), which other changes own.
