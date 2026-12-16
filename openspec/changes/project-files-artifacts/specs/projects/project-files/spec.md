# Spec Delta: projects/project-files

## Purpose

Defines the project page's Files tab: the project's artifacts beside its reference files and its sources, the plain-text copy of its artifacts in a folder the user chooses, and the project's `sources` field.

## ADDED Requirements

### Requirement: The Files tab lists the project's artifacts
The Files tab of a project's page SHALL show, in a section of its own, the artifacts that belong to the project, with the gallery's cards and miniatures, and only those. An artifact SHALL belong to a project when its envelope's `projectId` names it, else when its `origin.projectId` names it, else when the chat it was made in is in the project now. An artifact SHALL open in the panel beside the cards. The tab's count SHALL be the number of the project's artifacts plus its reference files.

#### Scenario: Only this project's artifacts
- **WHEN** project A's chat made a document, project B's chat made a sheet, and a chat outside any project made a diagram
- **THEN** A's Files tab lists the document only, and B's lists the sheet only

#### Scenario: Older artifacts follow their chat
- **WHEN** an artifact whose origin names no project was made in a chat that is now in project A
- **THEN** A's Files tab lists it

#### Scenario: Opening one
- **WHEN** the user chooses an artifact's card in the Files tab
- **THEN** the artifact opens in the panel beside the cards

#### Scenario: Nothing made yet
- **WHEN** the project has no artifact
- **THEN** the section says none was made yet and that what the project's chats make shows there, and the reference files are still listed

### Requirement: A new artifact records its project
An artifact made in a chat that is in a project SHALL name that project in its origin (`origin.projectId`) when it is created.

#### Scenario: Made in a project's chat
- **WHEN** the assistant creates a document in a chat of project A
- **THEN** the document's envelope has `origin.projectId` equal to A's id

### Requirement: The reference files stay
The Files tab SHALL keep listing the project's reference files with "Add files", as before, in a section of its own.

#### Scenario: Adding a file
- **WHEN** the user adds a file with "Add files"
- **THEN** it is listed under the reference files and the tab's count grows by one

### Requirement: A plain-text copy in a folder the user chooses
A project SHALL be able to keep, on this computer, a plain-text copy of its artifacts in a folder the user chooses, while the store stays encrypted. Turning it on SHALL take the user's click, a confirmation that says the copy is not encrypted and that Cortex never deletes files there, and the system folder picker; no model tool SHALL reach it. The setting SHALL be kept per computer and not synced.

#### Scenario: Turning it on
- **WHEN** the user chooses "Save in a folder of my choice", confirms, and picks a folder
- **THEN** each artifact of the project is written to its own folder there, and the tab says the copy is kept there in plain text

#### Scenario: Cancelling
- **WHEN** the user cancels the confirmation or the picker
- **THEN** nothing is written and the copy stays off

#### Scenario: The data folder or a .git folder
- **WHEN** the picked folder is inside Cortex's data folder or inside a `.git` folder
- **THEN** it is refused with a sentence saying why, and nothing is written

### Requirement: The Files tab says when the copy is on
While the copy is on, the Files tab SHALL say where it is kept and that it is plain text, and SHALL offer to change the folder and to turn it off.

#### Scenario: On
- **WHEN** the copy of project A is on
- **THEN** A's Files tab names the folder, says the copy is not encrypted, and offers Change folder and Turn off

### Requirement: The copy is readable and kept up to date
Each artifact SHALL be copied to a folder named after its title and the end of its id, fixed once made, holding its manifest (`artifact.json`), its current files as they are (Markdown, Mermaid, CSV, HTML, images…) and its recorded exports. The copy SHALL be written again whenever an artifact of the project is created, saved, restored or exported. A failure to copy SHALL NOT fail the save.

#### Scenario: Readable outside Cortex
- **WHEN** the copy is on and the project has a document "Plano"
- **THEN** `plano-<8 hex>/source/document.md` in the folder holds the document's Markdown as plain text

#### Scenario: An edit updates the file
- **WHEN** the user edits the document and saves
- **THEN** the copied file holds the new text

#### Scenario: An export is copied
- **WHEN** the user exports the document as DOCX
- **THEN** `plano-<8 hex>/exports/document.docx` is written in the folder

#### Scenario: A new title keeps the folder
- **WHEN** the document is renamed "Plano final"
- **THEN** its files are written in the same `plano-<8 hex>/` folder

### Requirement: The copy stays inside the chosen folder
Every file of the copy SHALL be written inside the chosen folder: a path that is absolute, climbs out with `..`, goes into `.git` or uses a name some system forbids SHALL be refused; a symbolic link on the way or at the file SHALL be refused and not followed. A refused file SHALL be skipped and the others written.

#### Scenario: A link in the folder
- **WHEN** an artifact's folder in the copy has been replaced by a symbolic link to another place
- **THEN** nothing is written through the link

#### Scenario: Climbing out or into .git
- **WHEN** a file would be written at a path with `..` or inside `.git`
- **THEN** it is refused and nothing is written there

### Requirement: Turning the copy off stops it and deletes nothing
Turning the copy off SHALL stop every later write to the folder and SHALL leave the files already there. Deleting an artifact, changing the folder or deleting the project SHALL leave the copied files too, and the gallery's delete question SHALL say that an artifact's plain-text copy stays.

#### Scenario: Off
- **WHEN** the user turns the copy off and then edits an artifact of the project
- **THEN** nothing in the folder changes, and the files copied before are still there

#### Scenario: Deleting an artifact that has a copy
- **WHEN** the user deletes, from the gallery, an artifact whose project keeps a copy
- **THEN** the question says the plain-text copy stays, and after deleting, its folder in the copy is still there

### Requirement: The project's sources
A project SHALL keep a list of sources, the folders, libraries and links it draws on, each with its kind, its target (an absolute folder path, a library id or an `http`/`https` address), an optional name and when it was added. The Files tab SHALL list them and let the user add and remove them, and SHALL say that chats do not read them. A source with a relative folder path, an address that is not `http` or `https`, or a library that does not exist SHALL be refused when the project is saved.

#### Scenario: Adding a link
- **WHEN** the user adds the link `https://dre.pt` to the project's sources
- **THEN** it is listed under Sources and is still there after the app restarts

#### Scenario: A bad address
- **WHEN** a source link is `javascript:alert(1)`
- **THEN** it is refused and the project is not saved with it

#### Scenario: Round trip
- **WHEN** a project with a folder, a library and a link source is saved and read again
- **THEN** the three sources come back with their kind, target, name and date
