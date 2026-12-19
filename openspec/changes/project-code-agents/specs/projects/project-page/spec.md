# Spec Delta

## REMOVED Requirements

### Requirement: The page has six tabs, Tasks first
**Reason**: The default destination now summarises the project across sections.
**Migration**: Replace the fixed tab set with the project overview and sections below; keep direct tab destinations and the Notebook preference.

## MODIFIED Requirements

### Requirement: The tabs work from the keyboard and for assistive technology
The tabs SHALL be a tab list: the selected tab is marked selected and is the only one in the Tab order; ← and → move the focus between visible tabs (wrapping), Home and End to the first and last; Enter or Space opens the focused tab. The focused tab SHALL show a visible focus ring, and the tab's content SHALL be a tab panel labelled by its tab.

#### Scenario: Arrow keys
- **WHEN** the focus is on the Chats tab and the user presses → and then Enter
- **THEN** the Memories tab is selected, its panel shows, and the focus stays on the Memories tab

#### Scenario: Wrapping
- **WHEN** the focus is on Memories and the user presses →
- **THEN** focus moves to Overview

## ADDED Requirements

### Requirement: Project overview and sections
Projects SHALL open on Overview unless an explicit section or advanced Notebook preference applies. The visible order SHALL be Overview, Tasks (open count), Code when linked or enabled, Agents, Notebook, Decisions, Files, Chats and Memories, retaining available counts. Overview SHALL link to the project's pending requests, open tasks, agents at work, recent chats and activity. A searchable project switcher SHALL change the project without moving work.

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
