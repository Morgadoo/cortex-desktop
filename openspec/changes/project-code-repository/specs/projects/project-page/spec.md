## ADDED Requirements

### Requirement: A project can remember a Código board
The project page SHALL let the user choose one repository listed in Código or none. It SHALL remember the choice and offer to open the corresponding board while the repository is listed. Linking and unlinking SHALL leave files, tasks and permissions on both sides unchanged.

#### Scenario: Return to a linked project
- **WHEN** the user chooses a repository, reopens the project and opens the board
- **THEN** Código displays the chosen repository's task board

#### Scenario: Clear a link
- **WHEN** the user selects None and reopens the project
- **THEN** no board shortcut appears and both sets of files and tasks remain intact

#### Scenario: Repository removed from Código
- **WHEN** the saved repository is missing from the list
- **THEN** the user can clear or replace the link without opening a different board
