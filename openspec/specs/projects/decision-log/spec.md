# projects/decision-log Specification

## Purpose

Defines each project's decision log: what a decision records, how decisions get in (by the person, or proposed by Cortex and accepted by the person), how they are replaced and withdrawn, how active decisions reach the project's chats and its search, and how what a chat or a decision contributed is retracted.

## Requirements

### Requirement: Each project keeps a decision log with sources and states
Each project SHALL have a decision log stored as one `decision` artifact in the app's sealed store, every change a version. Each decision SHALL record its text, when it was decided, its source chat and message when it has one, who decided it (the person, or Cortex's suggestion that the person accepted) and its status: proposed, active, superseded (with a link to the decision that replaced it), withdrawn or declined.

#### Scenario: Adding a decision
- **WHEN** the person types "Ficamos em Alfama" on the Decisions tab
- **THEN** the log has an active decision with that text, decided by the person, dated now, and a new version of the artifact

#### Scenario: Sealed
- **WHEN** a decision is recorded
- **THEN** the log is kept in the app's sealed artifact store, whose folders do not show the project's name, and the Artefactos gallery does not list it

### Requirement: Nothing proposed is active until the person accepts it
The model SHALL be able to propose a decision through the `propose_decision` tool, offered only in a project chat, and through the card update. A proposal SHALL wait in the Decisions tab's "Para rever" box and SHALL NOT reach any prompt until the person accepts it; the person MAY edit it when accepting, or decline it, and a declined text SHALL NOT be proposed again.

#### Scenario: Accepting a proposal
- **WHEN** the model proposes "Ficamos em Alfama" in chat A and the person accepts it
- **THEN** the decision is active, cites chat A's message, and says it was suggested by Cortex and accepted by the person

#### Scenario: A proposal is not decided
- **WHEN** a proposal waits in "Para rever"
- **THEN** no chat's prompt contains it

#### Scenario: Declined stays declined
- **WHEN** the person declines a proposal and the model proposes the same text again
- **THEN** no new proposal is added

### Requirement: The person can mark a decision where it was said
In a project chat, an answer SHALL offer "Mark as decision", which records an active decision citing that answer's message. The Decisions tab SHALL list the lines of the project's shared chats' cards that are not decisions yet, each with "Mark as decision".

#### Scenario: Marking an answer
- **WHEN** the person marks an answer of chat A as a decision
- **THEN** the log has an active decision whose source opens chat A at that answer

### Requirement: Decisions are replaced and withdrawn, never silently changed
An active decision SHALL be replaceable by a new one, which becomes active while the old one becomes superseded and links it, and SHALL be withdrawable. Other transitions SHALL be refused.

#### Scenario: Replacing
- **WHEN** the person replaces "Ficamos em Alfama" with "Ficamos na Graça"
- **THEN** "Ficamos na Graça" is active and "Ficamos em Alfama" is superseded and links it

#### Scenario: Withdrawing
- **WHEN** the person withdraws an active decision
- **THEN** it is withdrawn and no chat's prompt contains it

### Requirement: Project chats receive the active decisions first
A turn in a chat of a project SHALL add the project's active decisions to its system prompt, each with its cite tag, within 800 tokens, ahead of the notebook and the sibling cards, all within the project's 2,400-token budget. Proposed, superseded, withdrawn and declined decisions SHALL NOT be added.

#### Scenario: Only active decisions
- **WHEN** a project has one active, one proposed, one superseded and one withdrawn decision
- **THEN** a chat's prompt contains only the active one

#### Scenario: The Alfama case
- **WHEN** chat A decided "Ficamos em Alfama", the person accepted it, and a new chat B asks where they are staying
- **THEN** B's prompt contains the decision and B can answer Alfama and cite it

### Requirement: Project search finds decisions and the citation opens them
`search_project` SHALL search the project's active decisions as one more source and cite each as `[decision: <id>]`. In an answer, that citation SHALL be clickable and open the decision on its project's Decisions tab. A decision's source on the tab SHALL open its chat at its message.

#### Scenario: Searching a decision
- **WHEN** an active decision says "Ficamos em Alfama" and a chat searches the project for "Alfama"
- **THEN** the results include it cited as `[decision: <id>]`, and a withdrawn decision with the same words is not returned

### Requirement: What a chat or a decision contributed is retracted
When a chat's "Share with the project" switch is turned off, or a decision is withdrawn, what came from it SHALL stop reaching the project's other chats: card lines of other chats that cite it SHALL NOT be given to other chats, and `search_project` SHALL NOT return them. A card line cites a chat or a decision through a cite tag in the messages it cites, or by citing a withdrawn decision's source message.

#### Scenario: Sharing turned off
- **WHEN** chat B's card has a line citing a message of B that cites `[chat:<A>#2]` and A's sharing is turned off
- **THEN** chat C's prompt does not have B's line and a search does not return it

#### Scenario: A decision withdrawn
- **WHEN** a decision cited by a line of chat B's card is withdrawn
- **THEN** that line no longer reaches other chats or the search

### Requirement: The notebook drops what came only from a retracted chat
When a chat's sharing is turned off or a decision is withdrawn, a consolidation of the notebook SHALL start at once; it SHALL drop the sections Cortex built only from chats that no longer share, keep the person's sections, and tell the model which decisions were withdrawn.

#### Scenario: A section built from a chat that stops sharing
- **WHEN** a notebook section was built only from chat A's card and A's sharing is turned off
- **THEN** after the consolidation the notebook no longer has it, and chat C's prompt does not either

#### Scenario: The person's section stays
- **WHEN** the person wrote a notebook section and the chat it talks about stops sharing
- **THEN** the section stays
