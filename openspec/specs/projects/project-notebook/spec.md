# projects/project-notebook Specification

## Purpose

Defines the project notebook: one living Markdown document per project, kept as an artifact with its history, consolidated in the background from the cards of the chats that share with the project, edited by the person (whose edits win), shown on the project page, given to every chat of the project within a token budget, and named in the chat's "A usar" line.

## Requirements

### Requirement: Each project has one notebook artifact with its history
A project's notebook SHALL be stored as one artifact of type `project-notebook` in the app's artifact store, with the project as its origin, its text as `source/notebook.md`, and every version kept with its author (Cortex or the person) and time. It SHALL NOT be listed in the Artefactos gallery, and deleting the project SHALL delete it.

#### Scenario: Created on the first save
- **WHEN** a project has no notebook and Cortex consolidates its chats' cards for the first time
- **THEN** the store holds one `project-notebook` artifact whose origin is the project, with one version authored by Cortex

#### Scenario: History
- **WHEN** Cortex writes the notebook, the person edits it, and Cortex writes it again
- **THEN** the notebook has three versions, by Cortex, by the person and by Cortex, and the first is still readable

#### Scenario: Restore
- **WHEN** the person restores version 1 of a notebook that has three versions
- **THEN** a fourth version with version 1's text is added and the other three are kept

#### Scenario: Sealed and private to its project
- **WHEN** a notebook is saved with default settings
- **THEN** no file of the store holds its text in the clear, and the Artefactos gallery does not list it

### Requirement: The notebook is consolidated in the background from shared cards
After a chat's card is updated, the app SHALL consolidate the project's notebook in the background, at most once per project for a burst of updates (after 30 seconds without a new one), without holding up any turn. Consolidation SHALL use only the cards of chats that share with the project, and SHALL only add or rewrite sections.

#### Scenario: The notebook updates after a chat
- **WHEN** a chat of a project decides "ficamos em Alfama" and its card is updated
- **THEN** after the quiet period the notebook contains the decision, in a version authored by Cortex

#### Scenario: A burst of turns
- **WHEN** three cards of the same project are updated within the quiet period
- **THEN** the notebook is consolidated once

#### Scenario: A chat with sharing off is not used
- **WHEN** a chat of the project has "Share with the project" off, or the project's sharing is off
- **THEN** nothing from that chat's card reaches the consolidation or the notebook

#### Scenario: Update now
- **WHEN** the person chooses "Update now" on the notebook
- **THEN** the notebook is consolidated at once from the cards of every chat that shares with the project

### Requirement: The notebook is written by a model the user set up, or by an extract
Consolidation SHALL be written by the model the Rápido profile resolves to, or by a chat's own model when a card to consolidate came from a chat whose model runs on this computer. When there is no such model, or it fails or answers something unusable, an extract made without a model SHALL write it. Consolidation SHALL NOT contact any service the user did not set up.

#### Scenario: No model available
- **WHEN** no provider is set up and a chat's card is updated
- **THEN** the notebook gets a section for that chat made by the extract, and no request is sent

#### Scenario: A local chat stays local
- **WHEN** a card to consolidate came from a chat whose model runs on this computer
- **THEN** that model writes the consolidation and Rápido is not asked

### Requirement: The person's edits win
A section the person wrote, or changed since Cortex last wrote it, SHALL belong to the person: consolidation SHALL NOT rewrite or remove it, and SHALL NOT add back a section the person deleted. A change of formatting alone SHALL NOT make a section the person's.

#### Scenario: An edit survives the next consolidation
- **WHEN** Cortex wrote the section "Alojamento", the person changes its text, and a later consolidation proposes a new "Alojamento"
- **THEN** the notebook keeps the person's text for "Alojamento" and other sections are still updated

#### Scenario: A deleted section stays deleted
- **WHEN** the person deletes a section Cortex wrote and a later consolidation proposes it again
- **THEN** the notebook does not contain that section

#### Scenario: The person edits while Cortex writes
- **WHEN** the person saves an edit while a consolidation is waiting for its model
- **THEN** the consolidation's save keeps the person's edit

### Requirement: The Caderno tab shows and edits the notebook
The project page's Notebook tab SHALL show the notebook rendered, say when and by whom it was last updated, and offer Edit (the document editor), History (each version with its author and time, viewable and restorable) and "Update now". With no notebook it SHALL say that Cortex writes it from the project's chats and offer to write it or update it now.

#### Scenario: Editing the notebook
- **WHEN** the person chooses Edit, changes a sentence and saves
- **THEN** the tab shows the new text and the history has one more version by the person

#### Scenario: Viewing an old version
- **WHEN** the person opens History and chooses version 1
- **THEN** version 1 is shown rendered, with "Restore this version"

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

### Requirement: Project search finds the notebook
`search_project` SHALL search the project's notebook section by section, as one more source ranked on its own and merged with the chats and the library with the same weight. A section found SHALL be cited by its heading. The notebook SHALL be searched whatever the project's sharing, as it goes to every chat of the project.

#### Scenario: A decision in the notebook
- **WHEN** the notebook has a section "Stay" saying "The Alfama apartment" and a chat of the project searches the project for "Alfama apartment"
- **THEN** the results include that section, cited as `[notebook: Stay]`

#### Scenario: Chats that do not share
- **WHEN** the project's sharing is off and a chat searches the project for words of the notebook
- **THEN** the results include the notebook's section and no other chat
