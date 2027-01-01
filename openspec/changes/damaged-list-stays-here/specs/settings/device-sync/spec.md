## ADDED Requirements

### Requirement: A damaged file stays on its device
Sync SHALL NOT send a file that cannot be read as what it should be, and SHALL NOT let it replace a readable one on any device. The other files SHALL sync. A list without entries SHALL sync as any change; an empty file in the place of a list SHALL count as damaged.

#### Scenario: A list became an empty file
- **WHEN** the file of the memories is empty on one device and both sync
- **THEN** the other device keeps its memories, and the other files sync

#### Scenario: The person deleted every entry
- **WHEN** the person deletes all memories on one device and both sync
- **THEN** the other device has none either

#### Scenario: A damaged list arrives
- **WHEN** the sync folder has a damaged list from an earlier Cortex, and this device has a good one
- **THEN** the good one stays and is sent again

### Requirement: A good copy takes the place of a damaged one
When the sync folder has a readable version of a damaged list, chat or skill, sync SHALL set the damaged file aside and use that version, and Settings SHALL say so. Without one, the damaged file SHALL stay as it is, and Settings SHALL name it. A confidential entry that comes back SHALL be confidential.

#### Scenario: The other device has a good copy
- **WHEN** a list is cut short on one device and the sync folder has it whole
- **THEN** the whole one is in use, and the damaged file is in the folder of what was set aside

#### Scenario: There is no good copy
- **WHEN** a list is damaged and was never synced
- **THEN** it is left as it is, and Settings says in plain words which one is damaged
