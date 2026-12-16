# artifacts/gallery Specification

## Purpose

Defines the Artefactos gallery in the Library: what it lists, how each artifact reads on its card, how the person finds one (type, search, date), what they can do with it (open, export, open its chat, delete), the Create menu, the empty state, and how deleting removes an artifact from the store.

## Requirements

### Requirement: The gallery lists every artifact of the store
The Library's Artifacts tab SHALL list every artifact in the store whose type is one a person makes (documents, presentations, sheets, apps, images, diagrams, code and the later user types), one card each, newest change first.

#### Scenario: Internal types are not listed
- **WHEN** the store holds an artifact of an internal type, such as a skill
- **THEN** it does not appear in the gallery

### Requirement: Each card says what the artifact is and where it came from
Each card SHALL show the type, the title, where the artifact came from (its chat, and the chat's project when it is in one), when it last changed, and a preview where one is cheap: an image's thumbnail, or the first lines of a text artifact; other types show their type's icon.

#### Scenario: A document made in a chat
- **WHEN** the assistant creates a document titled "Store budget" in the chat "Shop plans" and the user opens Library → Artifacts
- **THEN** a card shows "Store budget", the type "Document", "From the chat Shop plans", when it changed, and the document's first lines

#### Scenario: The chat was deleted
- **WHEN** the chat an artifact came from has been deleted
- **THEN** the card still shows the artifact, with "From a deleted chat"

### Requirement: Artifacts are found by type, words and date
The gallery SHALL offer a filter by type that lists only the types the user has, each with its count, a search that keeps the artifacts whose title, excerpt or source holds every word typed, ignoring case and accents, and a sort by date, newest or oldest first. With nothing matching it SHALL say that no artifact matches.

#### Scenario: Filtering presentations
- **WHEN** the user has three documents and one presentation and chooses the Presentations filter
- **THEN** only the presentation is listed, and the filter shows the count 1

#### Scenario: Searching
- **WHEN** the user types "orcamento loja" and has a document titled "Orçamento da loja"
- **THEN** that document is listed and artifacts without both words are not

#### Scenario: Oldest first
- **WHEN** the user chooses Oldest first
- **THEN** the artifact that changed longest ago is listed first

### Requirement: An artifact opens in the artifact panel
Choosing an artifact in the gallery SHALL open it in the artifact panel beside the gallery, with the panel's header (title, type, version, View/Source, Export), its versions and, for a document, editing, as in a chat. A card SHALL also offer to open the chat it came from.

#### Scenario: Opening a document from the Library
- **WHEN** the user chooses a document's card
- **THEN** the artifact panel opens beside the gallery with that document, "Version N of N" and its Export menu, without leaving the Library

### Requirement: An artifact exports from its card
Each card SHALL offer Export with the same entries the artifact panel's Export menu has for that type (Word and PDF for a document, PDF and Markdown for a presentation…), running the same exports, except those that need the drawing on screen, which stay in the panel.

#### Scenario: Exporting a document from the gallery
- **WHEN** the user chooses Export on a document's card
- **THEN** the menu lists Markdown, Copy text, Word and PDF, and Word writes the file where the user picks

### Requirement: Deleting an artifact is the person's confirmed action
A card SHALL offer Delete. Deleting SHALL first ask for confirmation, naming the artifact and saying that every version goes and its chat stays; only on confirmation SHALL the artifact, all its versions, its exports and the stored content no other artifact uses be removed from the disk. No tool of the model SHALL delete an artifact.

#### Scenario: Deleting with confirmation
- **WHEN** the user chooses Delete on "Draft letter", which has two versions, and confirms
- **THEN** the card goes, "Draft letter" is no longer in the store, its blobs are gone from the disk, and the chat it came from is unchanged

#### Scenario: Cancelling
- **WHEN** the user chooses Delete and then Cancel
- **THEN** nothing is removed

#### Scenario: Shared content stays
- **WHEN** two artifacts hold an identical file and one is deleted
- **THEN** the other still opens with that file

### Requirement: The Create menu starts an artifact in a chat
The gallery SHALL offer a Create menu with Document, Presentation, Sheet, App and Image; with advanced options on it SHALL also offer Diagram and Code. Choosing a type SHALL open a new chat with the canvas option (or, for an image, image creation) on and a first sentence for the user to finish; nothing is created until the user sends.

#### Scenario: Creating a document
- **WHEN** the user chooses Create → Document
- **THEN** a new chat opens with the canvas option on and the message box reading "Write a document about ", focused

#### Scenario: Simple mode
- **WHEN** advanced options are off
- **THEN** the Create menu lists Document, Presentation, Sheet, App and Image only

### Requirement: An empty gallery says how artifacts are made
With no artifacts, the gallery SHALL say "You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here." and offer the Create menu.

#### Scenario: New user
- **WHEN** the store holds no artifact and the user opens Library → Artifacts
- **THEN** the empty state shows that sentence and the Create menu

### Requirement: What is not an artifact stays reachable
Files a chat's code or downloads leave in its workspace are not artifacts: they SHALL stay listed in that chat's Outputs panel, and the gallery SHALL say so in one line.

#### Scenario: A CSV a chat's code wrote
- **WHEN** code run in a chat writes `report.csv` to its workspace
- **THEN** the file is listed in that chat's Outputs panel, not in the gallery

### Requirement: The gallery's text is translated
Every text of the gallery SHALL be a whole sentence in the five interface languages, with counts in each language's plural forms.

#### Scenario: Portuguese
- **WHEN** the interface is in European Portuguese and the gallery is empty
- **THEN** it reads "Ainda não tens artefactos. Pede um documento, uma folha ou uma aplicação num chat e ele aparece aqui."

### Requirement: A code task's artifact says its task and repository
A card of an artifact whose origin names a code task SHALL say where it came from as the task and its repository ("Task Login refactor · shop-api"), in place of the chat. When the task no longer exists it SHALL say so, with the repository's name while the repository is still listed.

#### Scenario: A diagram made in a task
- **WHEN** the assistant creates a diagram in the chat of the task "Login refactor" of the repository "shop-api" and the user opens Library → Artifacts
- **THEN** the diagram's card says "Task Login refactor · shop-api"

#### Scenario: The task was deleted
- **WHEN** the task an artifact came from no longer exists and its repository is still listed
- **THEN** the card says "From a deleted task · shop-api"

### Requirement: Artifacts are found by repository or task
When at least one artifact came from a code task, the gallery SHALL offer an Origin filter listing "All origins", each repository with such artifacts and, under it, each of its tasks with such artifacts. Choosing a repository SHALL keep the artifacts of all its tasks; choosing a task SHALL keep only that task's. The filter SHALL combine with the type filter, the search and the sort. With no artifact from a task, the filter SHALL NOT be shown.

#### Scenario: Filtering by task
- **WHEN** the gallery holds a diagram of task A, a document of task B in the same repository and a document from a plain chat, and the user chooses task A in the Origin filter
- **THEN** only the diagram is listed

#### Scenario: Filtering by repository
- **WHEN** the user chooses that repository in the Origin filter
- **THEN** the diagram and the task B document are listed, and the plain chat's document is not

#### Scenario: No task artifacts
- **WHEN** no artifact came from a code task
- **THEN** the gallery shows no Origin filter
