## ADDED Requirements

### Requirement: An isolated command starts only in the folder that was checked
Before an isolated command starts, the app SHALL compare what is mounted for it with the folder that it checked. When they are not the same, the command SHALL NOT start and the person SHALL read that the folder has to be chosen again.

#### Scenario: The same folder
- **WHEN** a command starts in an allowed folder, in Bubblewrap or in a container
- **THEN** it runs with its own arguments, output and exit code

#### Scenario: Another folder by then
- **WHEN** another folder has the path when the command's folder is mounted
- **THEN** the command does not start and nothing in that folder is read or changed
