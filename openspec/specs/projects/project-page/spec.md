# projects/project-page Specification

## Purpose

Defines the project page of the Projects pillar: when it opens, its header and editable instructions, its tabs (Notebook, Decisions, Files, Chats, Memories) and what each shows, how it answers the keyboard, and how it takes part in navigation.

## Requirements

### Requirement: A project opens its own page
Choosing a project in the sidebar, on the Projects page or in a chat's project crumb SHALL open that project's page, and creating a project SHALL open its page at once. The page SHALL belong to the Projects pillar.

#### Scenario: Creating a project
- **WHEN** the user creates a project named "Lisbon trip"
- **THEN** the page of "Lisbon trip" opens, with its tabs, and the sidebar selects Projects

#### Scenario: From the sidebar
- **WHEN** the user is in a chat and chooses the project "Lisbon trip" in the sidebar
- **THEN** the page of "Lisbon trip" opens and its sidebar row is marked as current

#### Scenario: From a chat's crumb
- **WHEN** the user is in a chat of "Lisbon trip" and chooses the project's name above it
- **THEN** the page of "Lisbon trip" opens

#### Scenario: The project is deleted
- **WHEN** the user deletes the project whose page is shown
- **THEN** the Projects page opens

### Requirement: The header shows the name, the instructions and New chat
The page SHALL show the project's icon and name, a New chat button that opens a new chat in the project, a way to the project's settings (name, icon, tone, sharing), and the project's instructions in sight. The instructions SHALL be editable on the page and saved when the user saves them; a project with no instructions SHALL say what they are for and offer to add them.

#### Scenario: New chat in the project
- **WHEN** the user chooses New chat on the page of "Lisbon trip"
- **THEN** a new chat in "Lisbon trip" opens with the message box focused

#### Scenario: Editing the instructions
- **WHEN** the user edits the instructions and saves
- **THEN** the page shows the new text and the project's next chat receives it

#### Scenario: Cancelling an edit
- **WHEN** the user edits the instructions and presses Escape
- **THEN** the saved text is shown unchanged

#### Scenario: No instructions
- **WHEN** a project has no instructions
- **THEN** the page says what instructions are for and offers to add them

### Requirement: The Chats tab lists the project's chats
The Chats tab SHALL list the project's chats that are not archived, newest first, and only those; choosing one SHALL open it. An empty Chats tab SHALL offer New chat.

#### Scenario: Only the project's chats
- **WHEN** "Lisbon trip" has two chats, another project has one and one chat is in no project
- **THEN** the Chats tab of "Lisbon trip" lists its two chats and no other

### Requirement: The Memories tab holds the project's facts
The Memories tab SHALL list the facts that apply only in this project and let the user add, edit and delete them; a fact added there SHALL apply only in this project. When memory is off, the tab SHALL say so.

#### Scenario: A fact added on the page
- **WHEN** the user adds "We travel in May" on the Memories tab of "Lisbon trip"
- **THEN** the fact is listed there, applies in the chats of "Lisbon trip" only, and the Memories tab's count grows by one

#### Scenario: Memory is off
- **WHEN** memory is turned off and the user opens the Memories tab
- **THEN** the tab says chats do not use these facts and offers to open the Library's Memories

### Requirement: The Files tab holds the project's reference files
The Files tab SHALL list the project's reference files and let the user add files. Opening it SHALL NOT create anything.

#### Scenario: Viewing files creates nothing
- **WHEN** the user opens the Files tab of a project with no files
- **THEN** the tab says files added here are read by the project's chats, and no file library is created until the user adds a file

### Requirement: Notebook and Decisions promise nothing
Until it has content, the Decisions tab SHALL say that the project has no decisions yet and how one is recorded, and otherwise SHALL show the project's decision log as capability `projects/decision-log` defines it. The Notebook tab SHALL show the project's notebook as capability `projects/project-notebook` defines it.

#### Scenario: The Notebook before it exists
- **WHEN** the user opens the Notebook tab of a project with no notebook
- **THEN** it says Cortex writes the notebook from the project's chats and offers to write it or update it now

#### Scenario: Decisions before they exist
- **WHEN** the user opens the Decisions tab of a project with no decision
- **THEN** it says no decisions are recorded and how to record one, and offers a field to type one

### Requirement: The tabs work from the keyboard and for assistive technology
The tabs SHALL be a tab list: the selected tab is marked selected and is the only one in the Tab order; ← and → move the focus between tabs (wrapping), Home and End to the first and last; Enter or Space opens the focused tab. The focused tab SHALL show a visible focus ring, and the tab's content SHALL be a tab panel labelled by its tab.

#### Scenario: Arrow keys
- **WHEN** the focus is on the Chats tab and the user presses → and then Enter
- **THEN** the Memories tab is selected, its panel shows, and the focus stays on the Memories tab

#### Scenario: Wrapping
- **WHEN** the focus is on the Memories tab and the user presses →
- **THEN** the focus moves to the Notebook tab

### Requirement: Back and Forward walk the project's tabs
Opening a tab SHALL be recorded in the navigation history, so Back returns to the previously open tab and Forward reopens it; switching tabs SHALL keep the header and an instructions edit in progress.

#### Scenario: Back after a tab switch
- **WHEN** the user opens the Memories tab from the Chats tab and presses Back
- **THEN** the Chats tab is open again, and Forward opens Memories

#### Scenario: Back from a chat
- **WHEN** the user opens a chat from the Chats tab and presses Back
- **THEN** the project's page is shown at the Chats tab

### Requirement: The page has six tabs, Tasks first
The page SHALL show the tabs Tasks, Notebook, Decisions, Files, Chats and Memories (Tarefas, Caderno, Decisões, Ficheiros, Chats, Memórias), in that order, with a count on a tab whose content the page has counted; the Tasks tab SHALL count the open tasks. A project SHALL open at the Tasks tab, unless the person chose, in the project's settings behind "Mostrar opções avançadas", that projects open at the Notebook.

#### Scenario: Opening a project
- **WHEN** the page of a project opens
- **THEN** the six tabs show in order and the Tasks tab is selected

#### Scenario: The person prefers the Notebook
- **WHEN** the person set projects to open at the Notebook and opens a project
- **THEN** the Notebook tab is selected
