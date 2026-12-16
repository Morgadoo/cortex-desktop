# Design: decision-log

## Context

`master` at `234e57cf` (R4.1 to R4.3 and R4.5 merged, not archived):

- R4.2: each shared project chat keeps a `ChatCard` (`found`/`open` lines, each citing message indexes) in its conversation; the index carries it (`index::project_cards`, `index::project_chats`). `chat_cards::prompt_section_kept` renders siblings' cards as "(messages 1, 2)".
- R4.3: the notebook is a `project-notebook` artifact; `Record.cortex` lists Cortex's sections by heading and fingerprint; `turn/engine/notebook.rs::run` consolidates in the background; `project_context` builds the notebook and cards sections within `PROJECT_BUDGET = 2_400` and the "Using:" record (`ContextInUse`).
- R4.5: `search_project` fuses per-source rankings (chats, library, notebook); cite tags `[chat:<8 hex>#<n>]`; `chat/chat-citations.ts::openCitation` and `turn-actions.ts::openChatAt` open a chat at a message.
- The artifact vocabulary has an internal type `decision`.
- Built-ins get hidden arguments set by the engine (`_project`, `_conversation`), never chosen by the model.

## Goals / Non-Goals

**Goals:** a log per project with source, author, date and state, sealed with history; three ways in, nothing active without the person; replace and withdraw; retraction of a chat that stops sharing and of a withdrawn decision, in cards, notebook and search; active decisions in the prompt within the shared budget, counted by "Using:"; decisions in `search_project` with a clickable citation; the Alfama case.

**Non-Goals:** see the proposal's Out of scope.

## Decisions

### D1. One `decision` artifact per project holds its log

`grounding/decision_log/stored.rs` keeps the log as one artifact of type `Decision`, origin `projectId` = the project, source `source/decisions.json` (`application/json`). Every change saves one version with a message ("Added", "Proposed", "Accepted", "Declined", "Replaced", "Withdrawn") by the person (`user:local`) or by Cortex (`agent:cortex-decisions`, with the model when one proposed). It is found as the notebook is (type + origin; the oldest when two raced), not listed in the gallery (internal type), and deleted with its project.

*Rejected:* one artifact per decision. Replacing a decision changes two records at once; one file keeps the chain consistent in one version, and the turn reads one head per project.

```rust
pub struct Decision {
    pub id: String,                 // "d" + 7 hex, unique in the log; cited [decision: <id>]
    pub text: String,               // what was decided, ≤ 300 characters
    pub decided_at: DateTime<Utc>,  // when it was recorded (accepted, for a proposal)
    pub source: Option<Source>,     // { chat, title, message }
    pub by: DecidedBy,              // Person | Cortex { model }
    pub status: Status,             // Proposed | Active | Superseded | Withdrawn | Declined
    pub superseded_by: Option<String>,
    pub changed_at: DateTime<Utc>,
}
```

`by` says who first wrote it: a proposal by Cortex that the person accepted stays `Cortex` and shows "Suggested by Cortex, accepted by you"; only `Active` decisions are decided.

### D2. The log's operations (pure, `grounding/decision_log.rs`, layer 1)

- `add(text, source)` by the person → `Active`.
- `propose(text, source, model)` → `Proposed`, unless a decision that is not declined or withdrawn already has the same text (compared on letters and digits, lower-cased) or a proposal already cites the same message; a declined text is never proposed again. At most 20 proposals wait; more are dropped.
- `accept(id, text?)` (the person may edit) → `Active`, `decided_at` = now. `decline(id)` → `Declined`.
- `replace(id, text)` on an active decision → a new active decision by the person with the old one's source, and the old one `Superseded` with `superseded_by`.
- `withdraw(id)` on an active decision → `Withdrawn`.
- Any other transition is refused with a message.

### D3. Three ways in

1. **The person marks**: an answer's action "Mark as decision" (turn entry `decision`, after `bookmark`, so simple mode lists it in ⋯; shown only in a project chat) asks for the text, prefilled with the answer's first sentence, and records an active decision citing the turn's message. The Decisões tab lists the `found` lines of the project's shared chats' cards that are not decisions yet, each with "Mark as decision" (the line's text, citing its first message). The person types one in the tab's field.
2. **The model proposes**: `propose_decision { text }` (offered with `search_project`, only in a project chat; `Effect::Memory`: it writes Cortex's own notes and never asks, since nothing it writes is decided). The engine sets `_project`, `_conversation` and `_message` (the turn's user message). The card update's JSON gains `"decisions": [{"text","messages"}]` — only what the user decided, not suggestions; after a card is saved, each is proposed with the chat as source and the card's model as author.
3. Each change emits `ChatEvent::Decisions { project_id }`; an open Decisões tab and the chat's "Using:" line reload.

### D4. Retraction

A **source key** is `chat:<id or 8+ hex prefix>` or `decision:<id>`. `CardItem.from: Vec<String>` (new, serde default) lists the keys of the cite tags (`[chat:…#n]`, `[decision: …]`) found in the raw text of the messages the line cites; `chat_cards` fills it after a model's update and in the extract. The sibling cards in the prompt now show their lines' citations as tags (`[chat:1a2b3c4d#3]`) and ask the model to cite them, as R4.5's tool output does, so an answer that uses a sibling's fact carries the tag into its own card.

`decision_log::retraction::Retracted { chats, decisions, messages, withdrawn }` is built for a project from the index (`index::project_unshared`: the project's chats whose sharing is off, never reading the asking chat, so a second turn reads no file) and the log (withdrawn decisions: their ids and their source messages). It hides:

- **cards**: a card line whose `from` names a retracted chat (by prefix) or decision, or that cites the source message of a withdrawn decision, is removed from the cards given to other chats (prompt, consolidation, search). The chat with sharing off is already left out (R4.2).
- **notebook**: `Written` gains `sources: Vec<String>` (the chat ids it was built from: the chats numbered in the model's `"chats": [n]` for the section, or every chat of that consolidation when it gives none; the extract's one chat; unioned on rewrite). `project_notebook::retract(markdown, record, chats, tainted)` removes each section that is still Cortex's and whose sources are all retracted; in a `Retract` run it also removes the sections built from a *tainted* chat (one whose card lost lines to the retraction), since their text may repeat those lines, and the consolidation that follows writes them again from what is left. The person's sections stay. (Found while testing with the extract: a sibling's section that only repeated a retracted chat stayed, because its own chat still shares.) `turn/engine/notebook.rs` gains `Mode::Retract`: it runs `retract` first, then consolidates every shared card (filtered) with the withdrawn decisions listed in the prompt ("remove them"). Turning a chat's sharing off (`chat_set_conversation`) and withdrawing a decision start it at once in the background; the notebook's next consolidation is that run.
- **search**: hidden card lines, messages that are a withdrawn decision's source or cite a retracted key, and withdrawn decisions are not documents.

A sibling that repeated a fact without a tag keeps it (proposal's Out of scope); the person sees and edits the notebook and can withdraw a decision, whose text the consolidation is told to remove.

### D5. Decisions in the prompt, ahead of the notebook

`DECISIONS_BUDGET = 800` tokens (report 08 §4.3). `decisions_section(log, budget)`: a header ("Decisions taken in this project, active now. Follow them; cite one with its tag when you rely on it; if the user wants to change one, suggest replacing it on the project's Decisions tab."), then active decisions newest first, `- [decision: d1a2b3c] Ficamos em Alfama (2026-12-16, chat "Viagem")`, whole lines while they fit, the rest counted. `project_context` gives decisions first, the notebook `min(1_500, 2_400 − decisions)`, the cards `min(1_200, what is left)`. Section `project decisions`, USEFUL, before `project notebook`. `ContextInUse.decisions: usize` (shown lines); "Using:" lists "{n} decisions" (plural) after the instructions; the details popover lists them and opens the Decisões tab. A built-in local model gets its brief only, as before.

The turn reads the log through `TurnState::project_decisions` (cached by manifest stamp, as D7 of R4.3); the retraction set from the index cache; no sibling file is opened.

### D6. Search and citation

`Origin::Decision { id }`, one document per active decision (text, with its chat's title), keyword-ranked as one more list in the fusion. Cite `[decision: <id>]`; JSON `kind: "decision"`, `id`, `text`, `date`. Decisions go to every chat of the project, so a project with sharing off still finds them (as the notebook). `ui/markdown.ts` turns `[decision: <id>]` into `span.cite.cite-decision[data-decision]`; `turn-actions.ts` makes it a button that opens the project's Decisões tab and highlights the decision (`core/decision-log.ts::DECISION_CITE`, `state.focusDecision`). A decision row's source is a button that calls `openChatAt` (R4.5).

### D7. The Decisões tab and the "Para rever" box

`pages/project-decisions.ts` (layer pages):
- A field "Record a decision…" + Add.
- **Para rever** (`ui/review-box.ts`, generic: title, items with text, meta line, source button, and Accept / Edit / Decline callbacks; R9.6 reuses it for Hub proposals): the proposals, with "Suggested by Cortex" and the source.
- **Active**: text, "Decided by you|Suggested by Cortex, accepted by you · {date}", the source chat button, Replace… (asks the new text) and Withdraw (confirm).
- **Earlier**: superseded ("Replaced by: <newer text>", which scrolls to it) and withdrawn, muted.
- **From the chats**: the card lines not yet decisions, with "Mark as decision"; hidden when there are none.
- Empty state: "No decisions yet" explaining the three ways. The tab count is the active decisions; reloads on the `decisions` event.

`core/decision-log.ts` (pure): `groups(decisions)`, `byline`, `DECISION_CITE`, `candidates` filtering. Tested in Node.

### D8. Commands (`commands/decision_commands.rs`, layer 3, own permission)

`chat_project_decisions(projectId) -> DecisionsView { decisions, candidates }`, `chat_add_decision(projectId, text, source?)`, `chat_accept_decision(projectId, id, text?)`, `chat_decline_decision(projectId, id)`, `chat_replace_decision(projectId, id, text)`, `chat_withdraw_decision(projectId, id)`; each returns the new view and emits `decisions`; withdraw starts the notebook's retraction. Granted to the chat window in `capabilities/`.

## Layers

- `grounding/decision_log.rs`, `decision_log/stored.rs`, `decision_log/retraction.rs`: layer 1 (storage below).
- `turn/builtins`, `turn/engine/*`: layer 2. `commands/decision_commands.rs`: layer 3.

## Approval and sandbox

Nothing runs a command or reads a file outside the app's data. `propose_decision` only adds a proposal to the chat's own project (set by the engine); a proposal changes no prompt until the person accepts it. The card model's proposed decisions are parsed as data. Decision text reaches the page only through `ui/markdown.ts`-free plain text nodes (`h()` text), and answers through `ui/markdown.ts`.

## Platforms

Linux, macOS and Windows alike: app data, the sealed store and the webview; no platform code.

## Risks

- A wrong proposal: it waits for the person; declining it stops it coming back.
- Retraction relies on cite tags: a sibling that repeated a fact without one keeps it. Mitigation: the prompts ask for tags; the notebook is told the withdrawn decisions; the person can edit.
- Budget: 800 tokens of decisions leave the notebook less room in a project with many decisions; the notebook is a summary and the decisions are what must hold.
