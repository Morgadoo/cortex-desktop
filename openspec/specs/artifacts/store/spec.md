# artifacts/store Specification

## Purpose

Defines the one local store every artifact is kept in: the envelope manifest and content-addressed blobs on disk, unlimited versions, sealing at rest by default, and how canvases read and write through it.

## Requirements

### Requirement: Artifacts are kept in one store with their envelope
Cortex SHALL keep artifacts in one store under its data folder (`chat/artifact-store/`), each in its own folder named when it is created (`artifacts/<year>/<id>/`), holding a valid `artifact.json` and the current content's files, and SHALL read an artifact only through a manifest that passes envelope validation.

#### Scenario: Creating a document
- **WHEN** a document is created in the store
- **THEN** its folder `artifacts/<year>/<id>/` holds `artifact.json` with one version and `source/document.md` with the text

#### Scenario: The folder name hides the title
- **WHEN** an artifact titled "Plano secreto" is created in the app's store
- **THEN** no file or folder name in the store contains the title

#### Scenario: Reopening after a restart
- **WHEN** the store is opened again on the same folder after the app restarts
- **THEN** every artifact, its versions and each version's content read back unchanged

### Requirement: Content is stored once, as blobs named by their hash
Every file of every version and every version tree SHALL be stored as a compressed blob at `blobs/sha256/<first two hex>/<64 hex>` of its SHA-256, written once, and checked against its hash when read.

#### Scenario: Identical files share a blob
- **WHEN** two artifacts are saved with byte-identical content
- **THEN** the store holds one blob for that file

#### Scenario: A damaged blob is not returned as content
- **WHEN** a blob's bytes no longer match its name
- **THEN** reading that version fails with an error and returns no content

### Requirement: Versions are kept without limit
Each save whose content differs from the head SHALL add exactly one version, a save with content identical to the head SHALL add none, and the store SHALL keep every version.

#### Scenario: Unchanged save
- **WHEN** an artifact is saved with the same files as its head
- **THEN** no version is added and no blob is written

#### Scenario: More than fifty versions
- **WHEN** a canvas is changed sixty times
- **THEN** it has sixty-one versions and the first is still readable

### Requirement: The store is sealed by default
Every file of the app's artifact store SHALL be sealed by encryption at rest with default settings, whether or not "Encrypt data on this computer" is on; artifacts SHALL be written in the clear only in a store the person chose to keep plain; and when the key cannot be obtained the store SHALL refuse to save rather than write in the clear.

#### Scenario: Default settings
- **WHEN** the switch has never been turned on and a document containing a known phrase is created and edited
- **THEN** no file under the store contains that phrase or the title in the clear
- **AND** the document reads back with the key, and files elsewhere in the data folder stay plain

#### Scenario: Turning the switch off
- **WHEN** encryption at rest is turned on and then off
- **THEN** the rest of the data folder is written back in the clear and the artifact store stays sealed and readable

#### Scenario: No key
- **WHEN** the key cannot be read from the keychain
- **THEN** saving an artifact fails with a "locked" error and nothing is written in the clear

### Requirement: Canvases are artifacts in the store
Document, sheet and app canvases SHALL be saved and read through the store, with their chat as the artifact's origin; the `canvas` tool, targeted edits, the history, the comparison and restore SHALL work as before, and canvases saved before the store existed SHALL NOT be migrated.

#### Scenario: A targeted edit adds one version
- **WHEN** the model changes one word of a document with a targeted edit
- **THEN** the artifact has one more version, authored by the assistant, differing only in that word

#### Scenario: A multi-file app keeps its files
- **WHEN** the model creates an app with an HTML, a CSS and a JavaScript file
- **THEN** each is a file under `source/` and the app is served exactly as before

#### Scenario: Old canvases are not read
- **WHEN** the data folder has canvases in `chat/canvases/` from before the store
- **THEN** they are left on disk unchanged and are not listed

### Requirement: The store remembers when each artifact was last opened
The store SHALL keep, per artifact, when it was last opened in the artifact panel, in one file of the store written like the rest of it (sealed in a sealed store), holding only ids and times. Deleting an artifact SHALL remove its entry. A file that cannot be read SHALL read as no times, not stop the gallery.

#### Scenario: Opening is recorded and sealed
- **WHEN** the user opens a document of the app's store in the panel
- **THEN** the store gives that time for the document, and the file holding it is sealed and names no title

#### Scenario: Deleting forgets it
- **WHEN** that document is then deleted
- **THEN** the store no longer has a time for its id
