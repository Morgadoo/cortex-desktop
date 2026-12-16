# Spec Delta

## MODIFIED Requirements

### Requirement: The page has five tabs in the canon's order
The page SHALL show the tabs Notebook, Decisions, Files, Chats and Memories (Caderno, Decisões, Ficheiros, Chats, Memórias), in that order, with a count on a tab whose content the page has counted. A project SHALL open at the Notebook tab.

#### Scenario: Opening a project
- **WHEN** the page of a project opens
- **THEN** the five tabs show in order and the Notebook tab is selected

### Requirement: Notebook and Decisions promise nothing
Until it has content, the Decisions tab SHALL say that the project has none yet and point to the instructions, without promising a feature the app does not have. The Notebook tab SHALL show the project's notebook as capability `projects/project-notebook` defines it.

#### Scenario: The Notebook before it exists
- **WHEN** the user opens the Notebook tab of a project with no notebook
- **THEN** it says Cortex writes the notebook from the project's chats and offers to write it or update it now

#### Scenario: Decisions before they exist
- **WHEN** the user opens the Decisions tab
- **THEN** it says no decisions are recorded and points to the instructions
