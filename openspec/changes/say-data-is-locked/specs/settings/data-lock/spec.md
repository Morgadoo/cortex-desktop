## ADDED Requirements

### Requirement: Locked data is never shown as an empty Cortex
While everything saved is encrypted and its key is not in hand, the window SHALL show one page in place of the interface. The page SHALL say that nothing was deleted, why the data does not open and what to do, and SHALL ask the person not to delete the folder. It SHALL offer "Try again", and SHALL NOT offer a new chat, the welcome or the setup of a service.

#### Scenario: The keychain is locked after the computer starts
- **WHEN** Cortex starts with encryption on and the keychain does not answer
- **THEN** the page says that the keychain is locked or does not answer, and to unlock it

#### Scenario: The key is not in the keychain
- **WHEN** Cortex starts with encryption on and the keychain answers without the key
- **THEN** the page says that the key is not there, and to restore the old keychain

#### Scenario: Technical part
- **WHEN** the person opens "Details"
- **THEN** the page shows the data folder and the name of the key

### Requirement: Try again opens the data when the key is back
"Try again" SHALL ask the keychain once more. With a key that opens the data, Cortex SHALL start again and show the interface. Otherwise the page SHALL stay, say that the data is still locked and name the present cause.

#### Scenario: Still missing
- **WHEN** the person presses "Try again" and the key is still missing
- **THEN** the page says "Still locked." and no encrypted file changes

#### Scenario: Back
- **WHEN** the key is in the keychain again and the person presses "Try again"
- **THEN** Cortex starts again and the chats are listed

### Requirement: Locked artifacts are said where artifacts would be
With encryption off, when artifacts are locked because the key is missing, the artifacts page SHALL say that they are locked, why and what to do, with "Try again", in place of "No artifacts yet" and of the ways to make one. Chats SHALL keep working.

#### Scenario: Encryption off and no key
- **WHEN** the person opens the artifacts and the key is missing
- **THEN** the page says "Your artifacts are locked"

### Requirement: The missing key gets no substitute
Cortex SHALL NOT make a new key while encrypted data in the data folder, in its `data-backups`, or in a folder set aside beside it before v1 needs the missing one.

#### Scenario: Only a backup is encrypted
- **WHEN** the key is missing and only a file in `data-backups` is encrypted
- **THEN** no key is made

#### Scenario: Only the folder set aside is encrypted
- **WHEN** the key is missing and only the folder set aside before v1 has an encrypted file
- **THEN** no key is made

### Requirement: Nothing is cleaned or migrated while the key is missing
While the key is missing, Cortex SHALL NOT delete records of live runs by their age, and SHALL leave a pending data migration for the start that has the key.

#### Scenario: An old run
- **WHEN** a run ended more than a day ago and the key is missing
- **THEN** its folder stays

#### Scenario: A new version with a migration
- **WHEN** a version that migrates data starts while everything is locked
- **THEN** no file changes and the page about the locked data shows, not the one about a failed update

### Requirement: A reset that could not finish says so in the interface's language
When the reset asked for at the last quit fails at start, its dialog SHALL be in the interface's language, with "Retry later" and "Cancel reset".

#### Scenario: Portuguese
- **WHEN** the interface is in Portuguese and the reset fails
- **THEN** the title, the text and both buttons are in Portuguese
