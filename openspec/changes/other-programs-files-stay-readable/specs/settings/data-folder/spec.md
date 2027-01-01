## ADDED Requirements

### Requirement: The app starts only on a folder that is ready
When the data folder is refused, cannot be set aside or cannot be marked with its version, the app SHALL NOT read the key, encrypt a file or start on it. It SHALL say why and what to do, and quit. An old folder SHALL stay in its place, or go back to it, with every file.

#### Scenario: Newer data that is encrypted
- **WHEN** the folder was written by a newer version and encryption is on
- **THEN** no file in it changes

#### Scenario: An old folder cannot be moved
- **WHEN** a release build cannot rename a folder from before v1
- **THEN** the app says so and quits, and the next start tries again

#### Scenario: The version cannot be written
- **WHEN** the disk is full at the first start
- **THEN** the app says so and quits, and nothing is taken for old data later
