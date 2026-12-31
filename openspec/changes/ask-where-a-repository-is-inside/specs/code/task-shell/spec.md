## ADDED Requirements

### Requirement: A command asks where another repository is inside
Before an isolated command that is not known to only read, the app SHALL look for a Git repository inside the folder that the command can change, other than the folder's own. When there is one, or the folder cannot be read, the app SHALL ask first in every approval mode, and the card SHALL say that the command could change that repository. The answer SHALL cover that command only.

#### Scenario: Two repositories in one Code folder
- **WHEN** a chat in Automatic works in a Code folder with another repository inside, and a command would change files
- **THEN** a card asks and says why, and Decline runs nothing

#### Scenario: The next command
- **WHEN** the person allowed one command there and another follows
- **THEN** the other asks too

#### Scenario: A chat that asks about every command
- **WHEN** the person allows a command there in a mode that asks about every command
- **THEN** it runs, and no permission is kept for later commands
- **AND** the card counts as one about what cannot be undone, which the app alone answers by default

#### Scenario: A repository made while the card waits
- **WHEN** the card did not name a repository and one is there at the answer
- **THEN** the command does not run, and no permission is kept

#### Scenario: Reading
- **WHEN** a command there is known to only list or read files
- **THEN** it runs without a card

#### Scenario: Nobody to answer
- **WHEN** a routine runs such a command with nobody there
- **THEN** the command does not run, and the routine is told why
