## Purpose

Say which copy of a file stays when the same data is kept on several computers.

## ADDED Requirements

### Requirement: An older copy changes nothing
Sync SHALL take a copy or a deletion from the shared folder only when it was made after the version on this device. A copy or deletion that came before it SHALL be ignored, and the version of this device SHALL be sent again. Dates SHALL NOT decide this.

#### Scenario: An earlier copy is back in the shared folder
- **WHEN** a file was changed and synced, and the shared folder has its earlier copy again
- **THEN** the file on this device stays, and the shared folder gets it again

#### Scenario: An earlier deletion is back
- **WHEN** a file was deleted, made again and synced, and the shared folder has the deletion again
- **THEN** the file stays

#### Scenario: A deleted file is back in the shared folder
- **WHEN** a file was deleted on this device and synced, and the shared folder has an earlier copy again
- **THEN** the file does not come back

### Requirement: Both versions are kept when neither came after the other
When a file changed on two devices, or the order cannot be told, sync SHALL keep both versions and say so in its result. The later one by its date SHALL stay in place. The other SHALL become a chat of its own when it is a chat with other messages, or be kept in `chat/sync-kept`. A deletion SHALL NOT remove a version that changed. A chat that only went on from the other version SHALL stay one chat.

#### Scenario: A chat changed on two devices
- **WHEN** the same chat got messages on two devices before they synced
- **THEN** both chats are listed and the result says that two versions were kept

#### Scenario: Another file changed on two devices
- **WHEN** the memories changed on two devices before they synced
- **THEN** the later ones are used, and the others are in `chat/sync-kept`

#### Scenario: Deleted on one, changed on the other
- **WHEN** a file is deleted on one device and changed on the other before they synced
- **THEN** the changed file stays on both

#### Scenario: A chat went on, on one device only
- **WHEN** one version of a chat has all the messages of the other and more
- **THEN** the longer one stays and there is no second chat

### Requirement: What is kept as several files stays whole
Sync SHALL NOT delete a file that an artifact on this device still names, or a file of a skill that changed on either device since they last synced. It SHALL send that file again. While an artifact here cannot be read, sync SHALL delete no stored content that may be its own, and Settings SHALL name the artifact. Sync SHALL NOT send the damaged manifest of an artifact over the one of another device.

#### Scenario: An artifact deleted on one device, with a new version on the other
- **WHEN** one device deletes an artifact and the other saves a new version of it before they synced
- **THEN** the artifact opens on both, with all its versions

#### Scenario: Two artifacts share a file
- **WHEN** an artifact is deleted on one device, and another artifact on the other device uses one of its files
- **THEN** the other artifact opens on both

#### Scenario: A task list is damaged on one device
- **WHEN** the manifest of a task list is cut short on one device and both sync
- **THEN** the other device keeps its list, and the damaged one is left as it is and named

#### Scenario: An artifact is damaged
- **WHEN** an artifact on this device cannot be read and another one was deleted elsewhere
- **THEN** the stored content stays, Settings names the damaged artifact, and the deletion is made at the first sync after that artifact is repaired or removed

### Requirement: Earlier versions stay in view on every device
When two devices have a different index of which artifact has the versions of each agent, workflow, tool, page and memory list, sync SHALL join both by name, and the shared entry SHALL stay. After a sync the index SHALL name every such artifact in the store.

#### Scenario: A new computer that saved something first
- **WHEN** a computer that already saved a workflow joins devices where another workflow has a version marked as production
- **THEN** both workflows have their versions on every device, and the marked version still runs

### Requirement: A device that joins replaces no list
When a device that never synced has a list of projects, agents, knowledge pages or memories of its own, the shared list SHALL stay and the records that only the device has SHALL be added by their id. Its version of a record that is in both SHALL be set aside. A copy of a data folder on another computer SHALL count as another device where the system can tell.

#### Scenario: A new computer with one project
- **WHEN** a computer with one project of its own joins devices that have ten
- **THEN** every device has the eleven

### Requirement: Other files and running replies do not stop sync
A file in the sync folder that Cortex did not name SHALL be left alone and named in Settings, and the rest SHALL sync. A chat that is answering SHALL wait for the next sync.

#### Scenario: A copy made by the sync service
- **WHEN** the sync service leaves a second copy of an item under another name
- **THEN** the other items sync, and Settings names the copy

#### Scenario: Messages arrive during a reply
- **WHEN** another device added messages to a chat that is answering here
- **THEN** after the reply both devices have the messages of both

### Requirement: What sync reads has a limit
Sync SHALL read an item only up to the size that the largest synced file needs, and items only up to 4 GB together. When one item or all of them are larger, it SHALL send, take and delete nothing, and Settings SHALL say why in the person's language. Files that Cortex did not name SHALL NOT count.

#### Scenario: The largest file
- **WHEN** a file of 25 MB is synced
- **THEN** it arrives whole on the other device

#### Scenario: An item is too large
- **WHEN** an item in the shared folder is larger than any that Cortex makes
- **THEN** no file is taken for deleted on any device, and after the item is put right the sync goes on

### Requirement: Sync stays in its folders
Sync SHALL read, write and delete only files that are in the shared folder and in Cortex's data folder. It SHALL NOT follow a link that is in the place of one of those files or folders.

#### Scenario: A folder of the data is a link
- **WHEN** a folder that sync writes to is a link to another place
- **THEN** nothing is written or deleted there, and the result says which file was left
