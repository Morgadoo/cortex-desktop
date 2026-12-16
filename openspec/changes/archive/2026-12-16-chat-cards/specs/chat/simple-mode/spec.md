# Spec Delta

## MODIFIED Requirements

### Requirement: The conversation menu shows six entries in simple mode
With advanced options off, a conversation's ⋯ menu (from the chat's title or a sidebar row) SHALL show Rename, Pin, Move to project, Share or export, Archive and Delete; Share or export SHALL open a menu with Export as Markdown, Print or save as PDF, Export as image and Copy link. With advanced options on, it SHALL show all its entries. In both modes, a chat that belongs to a project SHALL also show the "Share with the project" switch right after Move to project.

#### Scenario: Conversation menu in simple mode
- **WHEN** advanced options are off and the user opens a conversation's ⋯ menu
- **THEN** it shows Rename, Pin, Move to project, Share or export, Archive and Delete

#### Scenario: Conversation menu in advanced mode
- **WHEN** advanced options are on
- **THEN** it shows every entry it showed before this change, including Export as JSON, Tags and Chat settings

#### Scenario: A chat in a project
- **WHEN** the user opens the ⋯ menu of a chat that belongs to a project, in either mode
- **THEN** "Share with the project" follows Move to project, switched on unless the user turned it off for that chat
