## MODIFIED Requirements

### Requirement: The chat header shows the essentials in simple mode
With advanced options off, the chat header SHALL show the title (which opens the conversation menu), a Code session's controls as capability `code/pillar` defines them (Changes and Terminal in the bar, Files in its ⋯ menu), and Share or export (in a Code session, inside ⋯). The token meter, Debug, outline, bookmarks, outputs and pin SHALL show only with advanced options on.

#### Scenario: Header in simple mode
- **WHEN** advanced options are off and a chat with bookmarks and more than two messages is open
- **THEN** the header shows the title and Share or export, and no meter, outline, bookmarks, outputs or pin button

#### Scenario: Header in advanced mode
- **WHEN** advanced options are on
- **THEN** the header shows every element it showed before this change

#### Scenario: A Code session in simple mode
- **WHEN** advanced options are off and a Code session in a git repository is open
- **THEN** the bar shows the folder, the title, Changes, Terminal and ⋯, and ⋯ lists Files and Share or export
