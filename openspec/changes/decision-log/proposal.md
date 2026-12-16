# Proposal: decision-log

## Why

Roadmap phase **R4 (Projetos)**, package R4.4. Report 08 §4.2 (the `Decision` record and its states), §4.3 points 2 and 4 (decisions extracted with their source, accepted by the person, superseded ADR-style; accepted decisions in every project chat's prompt, ≤ 800 tokens) and §4.4 (the Decisões tab: status, source and the chain of replacements); §7 phase 2. Report 09 §14 R4: the decision log is born in the artifact envelope. Report 10 §6.2 R4: the proposed → confirmed circuit and the "Para rever" box must be reusable by the Hub (R9.6). The plan's check for R4.4 is "the states are tested; repeat the Alfama case" (report 03, `ux-30`: the shared summary lost "Decidimos ficar em Alfama").

After R4.2 and R4.3 a decision lives only inside a card line or a notebook paragraph: a summary can drop it, nothing says who decided it, and nothing can take it back. R4.2's design names the gap as a known risk: what a chat shared keeps flowing to its siblings after its sharing is turned off, because the siblings' cards and the notebook repeat it. The decision log gives decisions a record of their own, with a source, an author and a state, and gives retraction a rule.

## What Changes

- **A decision log per project**: each decision records what was decided, when, its source (chat and message, shown as a clickable citation that opens the message with R4.5's code), who decided (the person, or a suggestion by Cortex that the person accepted) and its status: proposed, active, superseded (linking the decision that replaced it), withdrawn, or declined (a proposal the person turned down). Stored as one `decision` artifact per project in the app's sealed store, every change a version (R2.11), as the notebook is.
- **Three ways in**: the person marks an answer as a decision (the answer's ⋯ / action row, in a project chat), or marks a line of a chat's card on the Decisões tab; the model proposes one with a new built-in tool `propose_decision` or through the card update, which now also returns the decisions the user took; the person types one on the Decisões tab. **A proposal is never active until the person accepts it**: proposals wait in a "Para rever" box (a reusable component the Hub's R9.6 proposals will use) with Accept, Edit and Decline.
- **Replace and withdraw**: an active decision can be replaced by a new one (it becomes superseded and links the new one) or withdrawn.
- **Retraction** (R4.2's known risk): when a chat's sharing is turned off, or a decision is withdrawn, what came from it stops flowing to the project's other chats: siblings' card lines that cite it are no longer given to other chats; the notebook drops, at its next consolidation (started at once), the sections Cortex built only from chats that no longer share, and the model is told which decisions were withdrawn; `search_project` returns neither. Card lines learn where they came from through the cite tags in the messages they cite.
- **The prompt**: a project chat receives the project's active decisions, each with its cite tag, within the project's shared budget, ahead of the notebook and the cards (decisions ≤ 800 tokens; the notebook and the cards share what is left). "Using: …" counts them.
- **Search**: `search_project` also searches the active decisions, cited `[decision: <id>]`; the citation is clickable and opens the decision on the Decisões tab.
- **The Decisões tab** replaces R4.1's empty panel: add a decision, the "Para rever" box, the active decisions with source, author and date, Replace and Withdraw, the earlier ones (superseded and withdrawn) with their links, and the lines of the chats' cards that can be marked as decisions.
- Strings in five languages; CSS on tokens.

## Capabilities

### New Capabilities

- `projects/decision-log`: the log, its states and sources, the three ways in, the "Para rever" box, the prompt section, search and citation, and retraction.

### Modified Capabilities

- `projects/project-page` (R4.1): the Decisions tab shows the decision log.
- `projects/project-notebook` (R4.3): the project budget gives decisions their share first; "Using:" counts decisions.

## Impact

- New `src-tauri/src/chat/grounding/decision_log.rs` (+ `decision_log/stored.rs`, `decision_log/retraction.rs`, tests): the log and its operations, the prompt section, retraction; stored as a `decision` artifact.
- `cortex-store` `CardItem` gains `from` (the chats and decisions its messages cite); `grounding/chat_cards.rs`: card lines carry their cite tags in the prompt, the card update also returns proposed decisions, and `from` is filled.
- `grounding/project_notebook.rs`: each Cortex section records the chats it was built from; `retract` drops those built only from chats that no longer share; the consolidation prompt lists withdrawn decisions. `turn/engine/notebook.rs`: a `Retract` run.
- `grounding/project_search.rs`: `Origin::Decision`, and the retraction filter on chat documents.
- `turn/builtins` + `base/tool_names.rs`: `propose_decision`; `turn/engine/handlers.rs` sets its hidden arguments; `turn/engine/cards.rs` files the card's proposals; `turn/state_cache.rs` reads the log; `engine/prompt.rs` adds the section.
- `base/events.rs`: a `decisions` event.
- New `commands/decision_commands.rs`; `conversations_commands.rs` starts the retraction when sharing is turned off; `knowledge_commands.rs` deletes the log with its project.
- Window: `pages/project-decisions.ts` (new), `ui/review-box.ts` (new, the reusable "Para rever"), `core/decision-log.ts` (new, pure, tested), `ui/markdown.ts` and `chat/turn-actions.ts` (the `[decision: …]` citation and "Mark as decision"), `chat/simple-mode.ts`, `core/context-in-use.ts`, `chat/chat-view.ts`, `pages/project-panels.ts`, `pages/project-home.ts`, styles, generated types and commands, capabilities, strings.

## Out of scope

- Facts that are not decisions (report 08 §4.3's `facts[]`): the project's memories already hold facts.
- Accepting a proposal automatically when the user wrote "we decided" (report 08 §4.3 suggests it): every proposal waits for the person, as the brief for R4.4 requires.
- Detecting that a new decision is "on the same topic" as an old one and superseding it automatically: the person chooses Replace.
- Retracting what a sibling repeated *without* citing it: retraction follows cite tags and recorded sources; the prompts ask the model to cite.
- Retraction when a chat is moved out of the project or deleted; Hub proposals in the "Para rever" box (R9.6).
- Data migrations: none (rule "Sem migrações").
