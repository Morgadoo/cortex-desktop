## MODIFIED Requirements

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

## ADDED Requirements

### Requirement: Templates and imports start from the Create row
In simple and advanced mode alike, the "From a template" tile SHALL open a menu of the built-in templates and the "Import a file" tile SHALL open the file picker; each creates its artifact at once, without a chat, and opens it in the panel.

#### Scenario: Templates and import in the row
- **WHEN** the user chooses the "From a template" tile
- **THEN** a menu lists Report, Letter, Meeting notes and Simple presentation, and choosing one creates and opens the artifact
- **AND** choosing the "Import a file" tile opens the file picker for `.docx`, `.pptx` and `.xlsx`
