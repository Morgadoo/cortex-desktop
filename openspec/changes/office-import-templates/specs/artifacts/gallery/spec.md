## MODIFIED Requirements

### Requirement: Each card says what the artifact is and where it came from
Each card SHALL show the type, the title, where the artifact came from (its chat, and the chat's project when it is in one, or the file it was imported from), when it last changed, and a preview where one is cheap: an image's thumbnail, or the first lines of a text artifact; other types show their type's icon.

#### Scenario: A document made in a chat
- **WHEN** the assistant creates a document titled "Store budget" in the chat "Shop plans" and the user opens Library → Artifacts
- **THEN** a card shows "Store budget", the type "Document", "From the chat Shop plans", when it changed, and the document's first lines

#### Scenario: The chat was deleted
- **WHEN** the chat an artifact came from has been deleted
- **THEN** the card still shows the artifact, with "From a deleted chat"

#### Scenario: An imported file
- **WHEN** the person imports `budget.xlsx` from the gallery
- **THEN** the sheet's card says "Imported from budget.xlsx"

### Requirement: The Create menu starts an artifact in a chat
The gallery SHALL offer a Create menu with Document, Presentation, Sheet, App and Image; with advanced options on it SHALL also offer Diagram and Code. Choosing one of these types SHALL open a new chat with the canvas option (or, for an image, image creation) on and a first sentence for the user to finish; nothing is created until the user sends. Below the types, the menu SHALL offer the built-in templates under "From a template" and "Import a file…", in simple and advanced mode alike.

#### Scenario: Creating a document
- **WHEN** the user chooses Create → Document
- **THEN** a new chat opens with the canvas option on and the message box reading "Write a document about ", focused

#### Scenario: Simple mode
- **WHEN** advanced options are off
- **THEN** the Create menu lists Document, Presentation, Sheet, App and Image only as the types to start in a chat

#### Scenario: Templates and import in the menu
- **WHEN** the user opens the Create menu
- **THEN** it lists, under "From a template", Report, Letter, Meeting notes and Simple presentation, and then "Import a file…"
