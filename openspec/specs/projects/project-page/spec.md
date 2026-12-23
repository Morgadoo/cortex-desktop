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
The Rules tab SHALL list rule check results and retain a Decisions section with all operations and citation links defined by `projects/decision-log`. Until it has content, the section SHALL say that the project has no decisions yet and how one is recorded. The Notebook tab SHALL show the project's notebook as capability `projects/project-notebook` defines it.

#### Scenario: The Notebook before it exists
- **WHEN** the user opens the Notebook tab of a project with no notebook
- **THEN** it says Cortex writes the notebook from the project's chats and offers to write it or update it now

#### Scenario: Decisions before they exist
- **WHEN** the user opens the Rules tab of a project with no decision
- **THEN** it says no decisions are recorded and how to record one, and offers a field to type one

#### Scenario: Follow a decision citation
- **WHEN** a person follows a decision citation from chat
- **THEN** Rules opens at the cited decision in the Decisions section

### Requirement: The tabs work from the keyboard and for assistive technology
The tabs SHALL be a tab list: the selected tab is marked selected and is the only one in the Tab order; ← and → move the focus between visible tabs (wrapping), Home and End to the first and last; Enter or Space opens the focused tab. The focused tab SHALL show a visible focus ring, and the tab's content SHALL be a tab panel labelled by its tab.

#### Scenario: Arrow keys
- **WHEN** the focus is on the Chats tab and the user presses → and then Enter
- **THEN** the Memories tab is selected, its panel shows, and the focus stays on the Memories tab

#### Scenario: Wrapping
- **WHEN** the focus is on Memories and the user presses →
- **THEN** focus moves to Overview

### Requirement: Back and Forward walk the project's tabs
Opening a tab SHALL be recorded in the navigation history, so Back returns to the previously open tab and Forward reopens it; switching tabs SHALL keep the header and an instructions edit in progress.

#### Scenario: Back after a tab switch
- **WHEN** the user opens the Memories tab from the Chats tab and presses Back
- **THEN** the Chats tab is open again, and Forward opens Memories

#### Scenario: Back from a chat
- **WHEN** the user opens a chat from the Chats tab and presses Back
- **THEN** the project's page is shown at the Chats tab

### Requirement: Project appearance
The header and settings SHALL offer searchable built-in icons, ten colours and reset, stored with the project.

#### Scenario: Reset
- **WHEN** a saved choice is reset
- **THEN** the project shows the same folder as a project without an icon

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

### Requirement: Project overview and sections
Projects SHALL open on Overview unless an explicit section or advanced Notebook preference applies. The visible order SHALL be Overview, Tasks (open count), Code when linked or enabled, Agents, Notebook, Rules, Files, Notes, Chats and Memories, retaining available counts. Overview SHALL link to the project's pending requests, open tasks, agents at work, recent chats and activity. A searchable project switcher SHALL change the project without moving work.

#### Scenario: Switch during a run
- **WHEN** the person switches from Garden with a running agent to an empty project
- **THEN** the new overview offers a first chat or task and shows no Garden data, while the run continues in Garden

### Requirement: Global views resolve the same owners
Each repository and agent SHALL belong to at most one project. Code and Agents SHALL group by project and filter by All, one project or No project. Project Code SHALL open each linked repository's existing board, tasks, worktrees and review. Detaching SHALL preserve files, tasks and history and grant no permission.

#### Scenario: Two repositories
- **WHEN** Garden links Site and API and the person opens API from global Code filtered to Garden
- **THEN** the board matches Garden → Code → API and Back restores the filtered list

#### Scenario: Detach
- **WHEN** Site is detached
- **THEN** Site appears under No project with its tasks intact and API remains in Garden

### Requirement: Project agents carry execution choices
Each project agent SHALL have a role, model and harness, defaulting to Cortex. Launch SHALL identify the project, agent, target and effective execution choices and require explicit submission. An unavailable or forbidden combination SHALL block launch without substitution. Runs SHALL retain their original attribution across later edits.

#### Scenario: Selecting a repository
- **WHEN** a person delegates a code task from Garden with both Site and API linked and no repository chosen
- **THEN** the person must select one of the two before starting work, while a web research request requires neither

#### Scenario: Ownership changes before submission
- **WHEN** Site moves to another project while a Garden developer request is being drafted
- **THEN** submission is blocked, the draft stays in Garden and the other project receives no instructions or attachments

#### Scenario: Missing adapter
- **WHEN** a reviewer requires an unavailable ACP adapter
- **THEN** the draft remains editable with an explanation and no agent starts

#### Scenario: Review from project home
- **WHEN** the developer finishes a code change and the person opens its activity from Overview
- **THEN** the original task review opens with the correct repository and worktree and no automatic merge

### Requirement: Review stays bound to its source
The review SHALL identify project, repository, task, branch and revision. A reviewer request or approval SHALL apply only to that task and revision. A merge SHALL require separate confirmation.

#### Scenario: Two tasks with the same title
- **WHEN** the person switches from reviewing Site to API where a task has the same title
- **THEN** API's task list opens with no inherited review action or approval

#### Scenario: Updated branch
- **WHEN** the reviewed branch advances before approval
- **THEN** the old review is marked out of date and the new diff must be inspected before approval

### Requirement: Consistent project membership and home
The editor, dialog and Agents tab SHALL use the same project owner and the tab SHALL show role and icon.

#### Scenario: Assign through editor
- **WHEN** a user assigns an agent and opens the project
- **THEN** the agent is already selected and listed, with one Agents entry point, one Activity heading and no duplicate latest chat
