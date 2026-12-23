# artifacts/panel Specification

## Purpose

Defines the side panel every artifact opens in: one header for all types (title, type, version, View/Source, Export), and how the model's changes to an artifact are reviewed with Accept and Undo without losing history.

## Requirements

### Requirement: Every artifact type opens in the panel with the same header
The side panel SHALL show documents, sheets, apps, diagrams, code and images with one header that gives the title, the type, "Version N of M" for the version shown, a View/Source switch when the type has two views, and an Export menu listing what that type can be exported as.

#### Scenario: Header of a document
- **WHEN** a document with three versions is opened in the panel
- **THEN** the header shows its title, the type "Document", "Version 3 of 3", the View/Source switch and an Export menu with Markdown

#### Scenario: Header of an image
- **WHEN** an image artifact is opened in the panel
- **THEN** the header shows the type "Image", "Version 1 of 1", no View/Source switch, and an Export menu with the image file

#### Scenario: Export entries come from a list per type
- **WHEN** a new export entry is registered for documents
- **THEN** the Export menu of every document shows it after the existing entries, and other types do not

### Requirement: The model's changes open for review
When the model changes an existing artifact during the turn being shown live, the panel SHALL open that artifact for review, with "Accept" and "Undo". A document or a code file SHALL open on its changes, comparing the version before the change with the version the change saved; every other type SHALL open on the result. Re-drawing an earlier conversation SHALL NOT open a review.

#### Scenario: A targeted edit during a turn
- **WHEN** the model edits one sentence of a document during the live turn
- **THEN** the panel opens on that document showing the added and removed lines and the buttons Accept and Undo

#### Scenario: A change to an app during a turn
- **WHEN** the model changes an app during the live turn
- **THEN** the panel opens on the changed app itself, with the buttons Show changes, Undo and Accept

#### Scenario: Reopening the chat later
- **WHEN** the person opens a chat whose earlier turn edited a document
- **THEN** the panel does not open by itself

### Requirement: Undo restores the previous version as a new version
"Undo" SHALL make the content of the version before the model's change current again by adding a new version authored by the person, and SHALL keep every earlier version, including the model's; "Accept" SHALL save nothing.

#### Scenario: Undo
- **WHEN** a document has versions 1 (by the person) and 2 (by the model) and the person chooses Undo
- **THEN** the document has three versions, the third equal in content to the first and authored by the person, and version 2 is still in the history

#### Scenario: Accept
- **WHEN** the person chooses Accept after a model edit that saved version 2
- **THEN** the document still has two versions and version 2 is current

#### Scenario: Restoring an image version
- **WHEN** an earlier version of an artifact with binary content is restored
- **THEN** the new version's files are byte-identical to that version's

### Requirement: Images, diagrams and code are artifacts
Images made by `generate_image`, diagrams and code files made with the `canvas` tool SHALL be saved in the artifact store with the envelope types `image`, `diagram` and `code`, with the chat as their origin, and SHALL be listed, versioned and opened like other artifacts.

#### Scenario: A Mermaid diagram
- **WHEN** the model creates a canvas with `kind: diagram` and Mermaid source
- **THEN** the store holds a `diagram` artifact with `source/diagram.mmd`, and the panel draws it with the View/Source switch

#### Scenario: A code file
- **WHEN** the model creates a canvas with `kind: code` and `language: python`
- **THEN** the store holds a `code` artifact with `source/code.py`

#### Scenario: A generated image
- **WHEN** `generate_image` makes one image in a chat
- **THEN** the store holds an `image` artifact with that image's bytes and the chat as origin, and the tool's output names its id

### Requirement: The panel's text is whole translated sentences
The panel's version label and change summary SHALL be whole sentences in the catalog with a form for one and for several, and a more specific template SHALL be matched before a shorter one that also fits.

#### Scenario: Version label in Portuguese
- **WHEN** the interface is in Portuguese and the panel shows version 2 of 2
- **THEN** the label reads "Versão 2 de 2"

#### Scenario: Change summary in Portuguese
- **WHEN** the interface is in Portuguese and one line was added and one removed
- **THEN** the summary is the Portuguese translation of "1 line added, 1 line removed" with no English words

### Requirement: A review goes between the result and its changes
"Show changes" in a review SHALL switch between the result and the added and removed lines without saving anything. The review of an image, which has no lines, SHALL NOT offer it.

#### Scenario: Looking at an app's changes
- **WHEN** the person chooses Show changes in the review of an app and then chooses it again
- **THEN** the panel shows the added and removed lines, and then the app, and the artifact has the same versions as before
