## Purpose

Say what an encrypted profile accepts, and how turning encryption on is finished.

## ADDED Requirements

### Requirement: Turning encryption on is finished
Turning encryption on SHALL encrypt the files that are there and record when all of them are. Until then plain files SHALL be read as before, and each start SHALL go on encrypting them. A file that cannot be encrypted SHALL NOT stop the others.

#### Scenario: Interrupted
- **WHEN** Cortex closes while it is encrypting and starts again
- **THEN** the chats open, and the rest of the files are encrypted

#### Scenario: One file cannot be encrypted
- **WHEN** one file cannot be encrypted
- **THEN** the others are, the window names that file and why, and the next start tries again

### Requirement: A plain file in an encrypted profile waits for the person
Once everything is encrypted, Cortex SHALL refuse to read or replace a file of its own that is not encrypted. The window SHALL name it and offer to encrypt it and use it. Cortex SHALL NOT delete it or encrypt it by itself. Files that other programs keep in the folder SHALL NOT be asked about.

#### Scenario: A plain file appears
- **WHEN** a plain file is in the place of an encrypted one
- **THEN** it is not used, it stays as it is, and the window asks what to do

#### Scenario: A settings file waits
- **WHEN** the file of the model settings or of the privacy settings is refused
- **THEN** Private and the privacy filter count as on, and Settings says why

#### Scenario: The person accepts it
- **WHEN** the person chooses "Encrypt and use them"
- **THEN** the file is encrypted and Cortex uses it

### Requirement: A failure to encrypt is an error
When a file cannot be encrypted, Cortex SHALL write nothing and SHALL say so. No copy of the data that Cortex makes in its folder SHALL be plain while encryption is on.

#### Scenario: Sync sets aside a version of an artifact
- **WHEN** encryption is off and sync keeps the other version of an artifact's file
- **THEN** that version is encrypted, as artifacts are

#### Scenario: Saving without the key
- **WHEN** the key is not available and something is saved
- **THEN** the save fails with an error and no plain file is written

#### Scenario: The copy before a migration
- **WHEN** a migration copies a plain file of an encrypted profile
- **THEN** the copy is encrypted
