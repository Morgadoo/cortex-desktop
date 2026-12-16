# Spec Delta

## MODIFIED Requirements

### Requirement: Project chats receive the notebook within a shared budget
A turn in a chat of a project SHALL add the project's notebook to its system prompt within 1,500 tokens as the context view measures them, leaving out whole sections that do not fit and saying how many; the active decisions, the notebook and the sibling cards together SHALL stay within 2,400 tokens, the decisions first, the notebook receiving what they leave (at most 1,500) and the cards what is left after both, at most their own 1,200. A chat outside the project SHALL NOT receive it.

#### Scenario: A new chat knows the notebook
- **WHEN** the notebook of a project says "Ficamos em Alfama" and the person starts a new chat in the project
- **THEN** the new chat's prompt contains the notebook with that sentence

#### Scenario: A long notebook
- **WHEN** the notebook is longer than 1,500 tokens
- **THEN** the notebook section stays within 1,500 tokens, keeps whole sections in order and says how many were left out

#### Scenario: Notebook and cards together
- **WHEN** the notebook takes 1,500 tokens and the project's other chats have many cards
- **THEN** notebook and cards together take at most 2,400 tokens

#### Scenario: Another project's chat
- **WHEN** a chat in another project, or in no project, starts a turn
- **THEN** its prompt does not contain the notebook

### Requirement: The chat says what it uses from its project
The header of a chat in a project SHALL say what the chat uses from the project, as "Using:" followed by the project's instructions, the number of active decisions, the notebook and the number of other chats whose cards it receives, each only when used; choosing it SHALL show the details: the decisions (opening the Decisions tab), the chats by title, when the notebook was updated, how many chats did not fit, and the context view.

#### Scenario: Instructions, notebook and two chats
- **WHEN** a chat's project has instructions, a notebook and two other shared chats with cards
- **THEN** the header shows "Using: Instructions + Notebook + 2 chats"

#### Scenario: A chat with sharing off is not counted
- **WHEN** one of those two chats turns its sharing off
- **THEN** the header shows "Using: Instructions + Notebook + 1 chat" and the details do not list it

#### Scenario: Nothing to use
- **WHEN** a chat's project has no instructions, no notebook and no other shared chat
- **THEN** the header shows no "Using:" line

#### Scenario: Decisions are counted
- **WHEN** the project also has two active decisions and one proposal
- **THEN** the header shows "Using: Instructions + 2 decisions + Notebook + 2 chats"
