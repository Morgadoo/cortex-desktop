# artifacts/gallery Specification

## Purpose

Defines the Artefactos gallery in the Library: what it lists, how each artifact reads on its card, how the person finds one (type, search, date), what they can do with it (open, export, open its chat, delete), the Create menu, the empty state, and how deleting removes an artifact from the store.

## Requirements

### Requirement: The gallery lists every artifact of the store
The Library's Artifacts tab SHALL list every artifact in the store whose type is one a person makes (documents, presentations, sheets, apps, images, diagrams, code and the later user types), one card each, newest change first. Skills SHALL be listed only when the person chooses Skills in the Type filter, each with its origin; a skill's card SHALL offer its classification but no Delete.

#### Scenario: Internal types are not listed
- **WHEN** the store holds an artifact of an internal type, such as a skill, and the Type filter is on All types
- **THEN** it does not appear in the gallery

#### Scenario: Skills under the Type filter
- **WHEN** the store holds the skill `weekly-report`, saved by the assistant in the chat "Friday", and the person chooses Skills in the Type filter
- **THEN** a card for `weekly-report` is listed, and its source reads "From the chat Friday"

### Requirement: Each card says what the artifact is and where it came from
Each card SHALL show a miniature of the artifact at its top, the title on one line under it, and a time line saying when it was last opened or edited. The type SHALL be a labelled badge on the miniature. Where the artifact came from (its chat and the chat's project, or the file it was imported from) SHALL be shown in the list view and be part of the card's accessible description in the grid view.

#### Scenario: A document made in a chat
- **WHEN** the assistant creates a document titled "Store budget" in the chat "Shop plans" and the user opens Library → Artifacts
- **THEN** a card shows a small page with "Store budget" as its heading, its date and its first lines, the title "Store budget" under it, the type badge "Document" and "Edited just now"
- **AND** in the list view its row reads "Document", "From the chat Shop plans" and the time line

#### Scenario: The chat was deleted
- **WHEN** the chat an artifact came from has been deleted
- **THEN** the card still shows the artifact, and its source reads "From a deleted chat"

#### Scenario: An imported file
- **WHEN** the person imports `budget.xlsx` from the gallery
- **THEN** the sheet's card shows a miniature of its grid, and in the list view its source reads "Imported from budget.xlsx"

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
Above the artifacts, the gallery SHALL offer a "Create something new" row in place of a Create button: one tile per type (Document, Presentation, Sheet, App and Image; with advanced options also Diagram and Code), the "From a template" and "Import a file" tiles, and "+" for anything else. A type SHALL open a new chat with the canvas option (or image creation) on and a first sentence to finish; "+" one with an empty message box. Nothing is created until the user sends.

#### Scenario: Creating a document
- **WHEN** the user chooses the Document tile
- **THEN** a new chat opens with the canvas option on and the message box reading "Write a document about ", focused

#### Scenario: Simple mode
- **WHEN** advanced options are off
- **THEN** the row shows Document, Presentation, Sheet, App and Image tiles, then "From a template", "Import a file" and "+"

#### Scenario: Something else
- **WHEN** the user chooses "+"
- **THEN** a new chat opens with the canvas option on and an empty, focused message box

### Requirement: An empty gallery says how artifacts are made
With no artifacts, the gallery SHALL say "You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here." under the "Create something new" row.

#### Scenario: New user
- **WHEN** the store holds no artifact and the user opens Library → Artifacts
- **THEN** the row of Create tiles is shown, and under it that sentence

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
The source of an artifact whose origin names a code task SHALL read as the task and its repository ("Task Login refactor · shop-api"), in place of the chat, wherever the gallery shows the source (the list view and the card's description). When the task no longer exists it SHALL say so, with the repository's name while the repository is still listed.

#### Scenario: A diagram made in a task
- **WHEN** the assistant creates a diagram in the chat of the task "Login refactor" of the repository "shop-api" and the user opens Library → Artifacts in the list view
- **THEN** the diagram's row says "Task Login refactor · shop-api"

#### Scenario: The task was deleted
- **WHEN** the task an artifact came from no longer exists and its repository is still listed
- **THEN** its source reads "From a deleted task · shop-api"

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

### Requirement: A card's miniature draws the artifact itself
A card's miniature SHALL be drawn from the artifact's current version as stored: a document as a small page (title heading, date, start of the body), a presentation as its first slide, a diagram drawn, a sheet as a grid of its first rows and columns, an app as a static snapshot of its page or a "Runs when opened" placeholder, an image as the image, code as its first lines. Other types, and content that cannot be read or drawn, SHALL show the type's icon.

#### Scenario: A presentation
- **WHEN** the gallery shows a presentation whose first slide is titled "Q3 plan"
- **THEN** its card's miniature shows that slide with its title, as the panel draws it

#### Scenario: A diagram
- **WHEN** the gallery shows a flowchart diagram
- **THEN** its card's miniature is the drawn flowchart, not its Mermaid text

#### Scenario: An app built by its script
- **WHEN** an app's page has an empty body that its script fills
- **THEN** its card shows the app placeholder "Runs when opened"

### Requirement: Miniatures run no script and use no network
Drawing a miniature SHALL NOT run any script of the artifact, SHALL NOT make a network request, and SHALL leave nothing in a card that can be focused or clicked other than the card's own controls. A document's images and links SHALL NOT be loaded or followed in its miniature.

#### Scenario: An app with a script and a CDN stylesheet
- **WHEN** an app's page has an inline script and a stylesheet from a CDN, and its card is shown
- **THEN** the script does not run, the stylesheet is not fetched, and the snapshot shows the page's static content

#### Scenario: A document with a remote image
- **WHEN** a document contains `![x](https://example.com/x.png)` and its card is shown
- **THEN** no request is made for the image

### Requirement: Miniatures are kept in memory only
Miniatures SHALL be drawn from the content read and decrypted in memory and cached in the window's memory for as long as it is open; no miniature, and no part of an artifact's content drawn for one, SHALL be written to disk. A new version of an artifact SHALL be drawn again.

#### Scenario: No plaintext on disk
- **WHEN** the gallery has shown the miniatures of a document containing a known phrase
- **THEN** no file in the data folder that the gallery wrote contains that phrase

#### Scenario: A new version
- **WHEN** an artifact gets a new version while the gallery is open and the gallery is shown again
- **THEN** its miniature shows the new version

### Requirement: The time line says when an artifact was last opened or edited
Each card SHALL say when the artifact was last opened in the artifact panel or last edited, whichever was later, as one whole sentence: "Opened just now", "Opened 5 min ago", "Opened 2 h ago", "Opened yesterday", "Opened 3 days ago", or "Opened on 4 Dec" for a week or more (with the year when it is not this year's), and the same with "Edited". Opening an artifact in the panel, from the gallery or a chat, SHALL count as opening it.

#### Scenario: Opened two hours ago
- **WHEN** the user opened a document two hours ago and it has not changed since
- **THEN** its card says "Opened 2 h ago" (in European Portuguese "Aberto há 2 h")

#### Scenario: Edited yesterday
- **WHEN** a sheet was last changed yesterday and opened before that
- **THEN** its card says "Edited yesterday" ("Editado ontem")

#### Scenario: Older
- **WHEN** an artifact was last changed ten days ago in this year
- **THEN** its card says "Edited on" and that day's date, without the year

### Requirement: The gallery has a grid and a list view
The gallery SHALL show, in one compact row, the filter by type (a select with each type's count), the search, the Origin filter (when shown), the sort and a Grid/List switch. The list view SHALL show one row per artifact with a small type tile, the title, the type, the source, the time line, Export and More. The chosen view SHALL be remembered on this computer.

#### Scenario: Switching to the list
- **WHEN** the user chooses List, leaves the Library and comes back
- **THEN** the gallery is still in the list view

#### Scenario: Keyboard
- **WHEN** the user moves through the gallery with Tab
- **THEN** each Create tile, control, card and card action is reached, and the card actions are visible while their card has focus

### Requirement: Miniatures are drawn only near the screen
The gallery SHALL draw a card's miniature only when the card comes near the visible area, ask for their content in batches, and keep few live frames, so that a gallery of 100 artifacts opens and scrolls smoothly.

#### Scenario: A hundred artifacts
- **WHEN** the store holds 100 artifacts of mixed types and the user opens the gallery and scrolls to its end
- **THEN** the cards appear at once, only the cards near the screen ask for content, and scrolling does not stall

### Requirement: Templates and imports start from the Create row
In simple and advanced mode alike, the "From a template" tile SHALL open a menu of the built-in templates and the "Import a file" tile SHALL open the file picker; each creates its artifact at once, without a chat, and opens it in the panel.

#### Scenario: Templates and import in the row
- **WHEN** the user chooses the "From a template" tile
- **THEN** a menu lists Report, Letter, Meeting notes and Simple presentation, and choosing one creates and opens the artifact
- **AND** choosing the "Import a file" tile opens the file picker for `.docx`, `.pptx` and `.xlsx`

### Requirement: A run's artifact says which agent made it
A card of an artifact whose origin names an agent run SHALL say "From a run of the agent {name}", with the agent's current name, or the recorded one when the agent is gone.

#### Scenario: A report's card
- **WHEN** the gallery lists the report of a run of the agent "Notícias"
- **THEN** its card says "From a run of the agent Notícias"

### Requirement: Artifacts are found by agent run
When some artifact came from an agent run, the Origin filter SHALL offer a group "Agent runs" with "All agent runs" and one choice per agent, each showing only the artifacts of those runs.

#### Scenario: Filter by agent
- **WHEN** the person picks the agent "Notícias" under Agent runs
- **THEN** only the artifacts of that agent's runs are shown
