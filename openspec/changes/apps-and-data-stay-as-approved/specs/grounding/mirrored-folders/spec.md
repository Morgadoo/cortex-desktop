## Purpose

Say what a folder mirrored into a library covers.

## ADDED Requirements

### Requirement: A mirrored folder covers only what is in it
A library SHALL read only files that are in the folder the person chose. A link in it that leads to another place SHALL NOT be followed, and the result of the sync SHALL name it. The check SHALL be made on the file that is opened, as far as the system allows.

#### Scenario: A link to a file elsewhere
- **WHEN** the folder has a link to a file outside of it
- **THEN** the file is not in the library, and the sync says that the link was left out

#### Scenario: A link to a folder elsewhere
- **WHEN** the folder has a link to a folder outside of it
- **THEN** nothing in that folder is in the library

#### Scenario: A document becomes a link
- **WHEN** a mirrored file is replaced by a link that leads outside
- **THEN** its document leaves the library and the file it leads to is not read

### Requirement: A mirrored folder that was replaced is not read
When a link that a program can change is in the place of the folder that was chosen, the library SHALL keep its documents as they are, read nothing, and ask the person to choose the folder again. Its page SHALL say so also when the sync ran by itself.

#### Scenario: The folder became a link
- **WHEN** the mirrored folder is replaced by a link to another folder
- **THEN** no document changes and the sync says to choose the folder again

#### Scenario: The person chooses a link
- **WHEN** the person picks a folder that is reached by a link
- **THEN** the folder it leads to is mirrored
