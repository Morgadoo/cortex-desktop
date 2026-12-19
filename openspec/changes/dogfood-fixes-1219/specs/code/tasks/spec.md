## ADDED Requirements

### Requirement: Immediate task replies
The composer SHALL target the created task's conversation independently of list refresh and queue state.

#### Scenario: Creation with a slow refresh
- **WHEN** a person sends while the task is queued and summaries have not loaded
- **THEN** the message goes to the returned conversation with task isolation intact

### Requirement: Review source edits
Task review SHALL omit Git-ignored untracked output and untracked files under target, node_modules and dist while retaining tracked edits.

#### Scenario: Mixed build directory
- **WHEN** a build changes a tracked file and creates an untracked sibling under dist
- **THEN** only the tracked edit appears in the change list
