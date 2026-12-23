## ADDED Requirements

### Requirement: A set-apart text can be saved alone
A text that a reply sets apart SHALL offer to save that text alone as Word, PDF or Markdown, and to print it, without creating a document in the app.

#### Scenario: Saving as Word
- **WHEN** the person chooses Export and then Word on a set-apart text, and picks a place
- **THEN** a Word file with that text and nothing else of the chat is written there

### Requirement: Save dialogs open where the person would look
A save dialog SHALL open in the folder the person last saved to since the app started, and otherwise in Documents.

#### Scenario: First save after start
- **WHEN** nothing was saved yet and the app was started from another folder
- **THEN** the dialog opens in Documents
