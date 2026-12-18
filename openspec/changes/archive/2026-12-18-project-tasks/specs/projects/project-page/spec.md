## REMOVED Requirements

### Requirement: The page has five tabs in the canon's order
**Reason**: The page gains a Tasks tab, first, and a project opens there (roadmap R4.9, UX audit U3-03).
**Migration**: None. Replaced by "The page has six tabs, Tasks first".

## ADDED Requirements

### Requirement: The page has six tabs, Tasks first
The page SHALL show the tabs Tasks, Notebook, Decisions, Files, Chats and Memories (Tarefas, Caderno, Decisões, Ficheiros, Chats, Memórias), in that order, with a count on a tab whose content the page has counted; the Tasks tab SHALL count the open tasks. A project SHALL open at the Tasks tab, unless the person chose, in the project's settings behind "Mostrar opções avançadas", that projects open at the Notebook.

#### Scenario: Opening a project
- **WHEN** the page of a project opens
- **THEN** the six tabs show in order and the Tasks tab is selected

#### Scenario: The person prefers the Notebook
- **WHEN** the person set projects to open at the Notebook and opens a project
- **THEN** the Notebook tab is selected
