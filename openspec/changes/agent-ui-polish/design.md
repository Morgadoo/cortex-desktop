## Context

The approval card (`webview/pages/app/chat/approvals.ts`) built its question from pieces: `Allow ${connector} to use ${tool}?` with the connector and the tool humanized from their ids, so the R6.4 computer tool (connector `computer`, tool `computer`) read "Allow Computer to use Computer?", and the built-in phrases ("writing a file") went into a "Allow {0}?" frame that no language but English can agree. The reasons come from `cortex_kernel::approval` as English fragments ("it sends something to other people or services") and fill the slot of "This asks even in the current mode: {0}."; the page's translation layer (`core/i18n.ts`) translates a slot's text only when that text is itself in the catalog, and these were not. The transcript labels tools through `chat/tool-labels.ts`, which had no entry for `computer` and a few other built-ins. Agent avatars are free text, usually an emoji; since R8.1 the app draws emoji with the system's font, and the dev toolbox (and any system without an emoji font) has none. The backend saves the conversation after every step of a turn (`turn/engine/steps.rs`), and `chat-view.ts` drew the stored turns and the live turn together.

## Goals / Non-Goals

**Goals:** a card question that is one translated sentence naming the actor and the action; translated reasons; human tool labels; a visible avatar on every system; a running turn drawn once.

**Non-Goals:** backend changes; a bundled emoji font; translating model-written text (Auto's reason).

## Decisions

### D1. Whole sentences per action, the agent's name in the slot (`chat/approval-title.ts`, webview `chat` layer)
`approvalTitle(request, asker)` returns one sentence from a closed table: each built-in call that asks has an assistant sentence and an agent sentence with the name in `{0}`; a `computer` call is grouped by its `action` (click, type or key, start_machine, anything else) and says "its machine's screen" when the agent has a machine (R6.3), "your screen" otherwise. A Ligação's tool keeps its humanized name and is named "from" its Ligação. The asker comes from the request's conversation: its `agentId`, then the agent in `state.agents`; no backend field is added, so `chat/base/approval.rs` is untouched (R6.21 works there). Pieces such as "writing a file" in "Allow {0}?" are dropped: R2.18 forbids sentences built from pieces, and Portuguese needs "Permitir que o agente X escreva…".

### D2. The kernel's reasons are catalog text (`chat/approval-reasons.ts`)
`KERNEL_REASONS` lists every reason the kernel gives for asking in every mode (`RISKY`, `risk`, `Outbound::why`, `PROTECTED`, `machine_asks`, and Auto's fallback). Being literals in the page's source, they land in the catalog; `translate()` already translates a slot whose text is exact catalog text, so the whole line comes out in the user's language. A webview test reads `cortex-kernel/src/approval.rs` (before its tests) and fails when a reason is added there and not here, or listed here and gone there. Considered: codes from the kernel instead of text, which would change the event and the audit log across layers for the same effect.

### D3. Labels for the built-in tools (`chat/tool-labels.ts`)
Every built-in tool in `base/tool_names.rs` and the toolkit constants gets a past-tense label and an icon, as the others have; `computer` (and `computer__computer`) reads "Used the screen" with the monitor icon, and the `computer` connector is "Screen". A Ligação's tool keeps its own humanized name. In `chat/transcript.ts` a step's title puts the Ligação, the label and the count ("×2") in separate texts, so the page translates the label (a template such as "{0} ×{1}" has too little text to match); a result row that shows the tool's label instead of an argument is marked as the app's text, since result rows are otherwise the user's.

### D4. An avatar the system can draw (`ui/avatar-text.ts`, webview `ui` layer)
`avatarText(avatar, name)` returns the avatar, unless it is a symbol (no letter or digit) the page cannot draw, then the name's initial. Whether it can be drawn is found once per text on a 32 px canvas: the text and a private-use character (which every system draws as the empty box) are drawn and compared; the same pixels, or none, mean a box. Letters are always shown. `avatarPrefix` does the same for a name in a list option. Every avatar call site uses them. The existing tile keeps its colour from the avatar (`avatarHue`). Fails open: when the check cannot run, the avatar is shown as before.

### D5. A running turn's steps are drawn once (`chat/live-overlap.ts`)
`settledTurns(turns, live)` drops the trailing assistant turns, those after the last message of the user, when the stored copy was read while the turn ran (`conversation.running`) and the chat has a live turn. The live turn holds every event since `started` (the window's own, or the backend's replay), so it draws those steps. When the turn ends, `turnEnded` deletes the live turn before the transcript is drawn again, and the stored turns come back whole. A chat with no message of the user (nothing marks where the turn began) keeps its turns. The result is a prefix of the turns, so indexes for versions and ratings stay valid.

### D6. The countdown bar (R6.6)
Checked in the running app: at `top: 24px` the bar no longer covered the composer, but it covered the chat's title in the header. It now sits under the header (58px high) with a small gap, centred, so it hides neither the title, the header's buttons nor the composer; it shows only while the agent's screen is hidden, for three to five seconds.

## Approval and sandboxing

Nothing here changes what asks or what runs: the card's text, the labels and the avatar are presentation. The reasons are fixed strings; model text (Auto's reason, tool output) is still never translated or interpreted. The live-overlap filter only hides stored turns while the live view draws the same steps.

## Platforms

All three: webview code only. The avatar fallback matters most on Linux systems without an emoji font; macOS and Windows have one, so the emoji shows there.

## Risks / Trade-offs

- A "Continue" after an interrupted answer keeps the partial answer in the stored turn; while the continuation runs after the chat was opened again, that partial is hidden until the turn ends. → It comes back when the turn ends; the live view shows the new part.
- The canvas check could call a rare emoji drawable on a system that maps private-use characters to a real font. → Then the emoji shows as it does today.
- An agent named like a catalog string would have its name translated inside the card. → Agent names are the user's words; the chance is small and the effect cosmetic.
