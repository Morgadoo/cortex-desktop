## ADDED Requirements

### Requirement: What Cortex keeps for itself is versioned in the store
Agents, workflows, script tools, the memory list, knowledge pages, instructions, an agent's notebook and scheduled tasks SHALL keep their versions as internal artifacts of the store, every version kept with no limit and sealed like every artifact. `chat/versions/` SHALL be neither written nor read.

#### Scenario: Editing an agent twice
- **WHEN** an agent's instructions are saved, then changed, then changed again
- **THEN** its history lists the two earlier versions, newest first, each with when it was saved
- **AND** no file is written under `chat/versions/`

#### Scenario: More than thirty changes
- **WHEN** the memory list is changed forty times
- **THEN** its history holds forty versions and the first is still readable

#### Scenario: Sealed with the switch off
- **WHEN** a knowledge page containing a known phrase is changed with "Encrypt data on this computer" off
- **THEN** no file under the store contains that phrase in the clear

#### Scenario: Not in the gallery
- **WHEN** an agent and a workflow have been changed
- **THEN** the Artefactos gallery lists neither

### Requirement: Items are found through a versioned index
The store SHALL find these artifacts by a name Cortex gives them through an index at its root, `items.json`, which carries a `formatVersion`. The index SHALL be derived from the manifests.

#### Scenario: The index is lost
- **WHEN** `items.json` is deleted and an agent is saved again
- **THEN** the index is rebuilt from the manifests and the agent's earlier versions are still listed

#### Scenario: An index of a newer format
- **WHEN** `items.json` has a `formatVersion` newer than the app knows
- **THEN** saving an item fails with an error and the index is not rewritten

### Requirement: Restoring an item's version keeps the one it replaces
Restoring an earlier version of an item SHALL save its content again as a new version, so the version it replaces stays in the history and the restore can itself be undone.

#### Scenario: Restoring the memory list
- **WHEN** the person restores the memory list as it was two changes ago
- **THEN** the memories are those of that version and the history gains the list they replaced

### Requirement: A workflow's production version is a channel on a version
Marking a version as production SHALL set the `production` channel on that version of the workflow's artifact and remove it from every other version; clearing it SHALL remove it from all. A value not yet among the versions SHALL be saved as a version first. What runs SHALL be the version with the channel while one has it.

#### Scenario: Marking, then editing
- **WHEN** a workflow is marked as production and then edited and saved
- **THEN** the production version is still the marked one and the edit is the head

#### Scenario: Clearing
- **WHEN** the mark is cleared
- **THEN** no version of the workflow has the channel and the saved workflow runs

### Requirement: The Biblioteca's versions are simple by default
The Versions dialog of memories and knowledge pages SHALL show each version's date and a Restore button. The content of each version and "Show changes" SHALL appear only with "Mostrar opções avançadas" on.

#### Scenario: A person without advanced options
- **WHEN** the person opens Versions on Memórias with advanced options off
- **THEN** each row shows a date and "Restore", and no JSON

#### Scenario: Advanced options on
- **WHEN** advanced options are on
- **THEN** each row also shows the version's content and "Show changes"
