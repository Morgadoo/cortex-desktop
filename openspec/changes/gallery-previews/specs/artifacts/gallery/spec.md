# Spec Delta: artifacts/gallery

## MODIFIED Requirements

### Requirement: Each card says what the artifact is and where it came from
Each card SHALL show a miniature of the artifact in a framed area at its top, the title on one line under it, and a time line saying when the artifact was last opened or edited (requirement "The time line says when an artifact was last opened or edited"). The type SHALL be a labelled badge on the miniature. Where the artifact came from (its chat, and the chat's project when it is in one) SHALL be shown in the list view and be part of the card's accessible description in the grid view.

#### Scenario: A document made in a chat
- **WHEN** the assistant creates a document titled "Store budget" in the chat "Shop plans" and the user opens Library → Artifacts
- **THEN** a card shows a small page with "Store budget" as its heading, its date and its first lines, the title "Store budget" under it, the type badge "Document" and "Edited just now"
- **AND** in the list view its row reads "Document", "From the chat Shop plans" and the time line

#### Scenario: The chat was deleted
- **WHEN** the chat an artifact came from has been deleted
- **THEN** the card still shows the artifact, and its source reads "From a deleted chat"

### Requirement: The Create menu starts an artifact in a chat
Above the artifacts, the gallery SHALL offer a "Create something new" row, which replaces the former Create button: one tile per type it can create (Document, Presentation, Sheet, App and Image; with advanced options also Diagram and Code) and a "+" tile for anything else. A type SHALL open a new chat with the canvas option (or image creation) on and a first sentence to finish; "+" SHALL open one with the canvas option on and an empty message box. Nothing is created until the user sends.

#### Scenario: Creating a document
- **WHEN** the user chooses the Document tile
- **THEN** a new chat opens with the canvas option on and the message box reading "Write a document about ", focused

#### Scenario: Simple mode
- **WHEN** advanced options are off
- **THEN** the row shows Document, Presentation, Sheet, App and Image tiles, then "+"

#### Scenario: Something else
- **WHEN** the user chooses "+"
- **THEN** a new chat opens with the canvas option on and an empty, focused message box

### Requirement: An empty gallery says how artifacts are made
With no artifacts, the gallery SHALL say "You have no artifacts yet. Ask for a document, a sheet or an app in a chat and it shows here." under the "Create something new" row.

#### Scenario: New user
- **WHEN** the store holds no artifact and the user opens Library → Artifacts
- **THEN** the row of Create tiles is shown, and under it that sentence

### Requirement: A code task's artifact says its task and repository
The source of an artifact whose origin names a code task SHALL read as the task and its repository ("Task Login refactor · shop-api"), in place of the chat, wherever the gallery shows the source (the list view and the card's description). When the task no longer exists it SHALL say so, with the repository's name while the repository is still listed.

#### Scenario: A diagram made in a task
- **WHEN** the assistant creates a diagram in the chat of the task "Login refactor" of the repository "shop-api" and the user opens Library → Artifacts in the list view
- **THEN** the diagram's row says "Task Login refactor · shop-api"

#### Scenario: The task was deleted
- **WHEN** the task an artifact came from no longer exists and its repository is still listed
- **THEN** its source reads "From a deleted task · shop-api"

## ADDED Requirements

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
