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

### Requirement: What Cortex keeps for itself is versioned in the store
Agents, workflows, script tools, the memory list, knowledge pages, instructions, an agent's notebook and scheduled tasks SHALL keep their versions as internal artifacts of the store, every version kept with no limit and sealed like every artifact. `chat/versions/` SHALL be neither written nor read.

#### Scenario: Editing an agent twice
- **WHEN** an agent's instructions are saved, then changed, then changed again
- **THEN** its history lists the two earlier versions, newest first, each with when it was saved
- **AND** no file is written under `chat/versions/`

#### Scenario: More than thirty changes
- **WHEN** the memory list is changed forty times
- **THEN** its history holds forty versions and the first is still readable

#### Scenario: Sealed with the switch off
- **WHEN** a knowledge page containing a known phrase is changed with "Encrypt data on this computer" off
- **THEN** no file under the store contains that phrase in the clear

#### Scenario: Not in the gallery
- **WHEN** an agent and a workflow have been changed
- **THEN** the Artefactos gallery lists neither

### Requirement: Items are found through a versioned index
The store SHALL find these artifacts by a name Cortex gives them through an index at its root, `items.json`, which carries a `formatVersion`. The index SHALL be derived from the manifests.

#### Scenario: The index is lost
- **WHEN** `items.json` is deleted and an agent is saved again
- **THEN** the index is rebuilt from the manifests and the agent's earlier versions are still listed

#### Scenario: An index of a newer format
- **WHEN** `items.json` has a `formatVersion` newer than the app knows
- **THEN** saving an item fails with an error and the index is not rewritten

### Requirement: Restoring an item's version keeps the one it replaces
Restoring an earlier version of an item SHALL save its content again as a new version, so the version it replaces stays in the history and the restore can itself be undone.

#### Scenario: Restoring the memory list
- **WHEN** the person restores the memory list as it was two changes ago
- **THEN** the memories are those of that version and the history gains the list they replaced

### Requirement: A workflow's production version is a channel on a version
Marking a version as production SHALL set the `production` channel on that version of the workflow's artifact and remove it from every other version; clearing it SHALL remove it from all. A value not yet among the versions SHALL be saved as a version first. What runs SHALL be the version with the channel while one has it.

#### Scenario: Marking, then editing
- **WHEN** a workflow is marked as production and then edited and saved
- **THEN** the production version is still the marked one and the edit is the head

#### Scenario: Clearing
- **WHEN** the mark is cleared
- **THEN** no version of the workflow has the channel and the saved workflow runs

### Requirement: The Biblioteca's versions are simple by default
The Versions dialog of memories and knowledge pages SHALL show each version's date and a Restore button. The content of each version and "Show changes" SHALL appear only with "Mostrar opções avançadas" on.

#### Scenario: A person without advanced options
- **WHEN** the person opens Versions on Memórias with advanced options off
- **THEN** each row shows a date and "Restore", and no JSON

#### Scenario: Advanced options on
- **WHEN** advanced options are on
- **THEN** each row also shows the version's content and "Show changes"

### Requirement: Registry versions come from the store
For registered script tools and skills, single and list reads SHALL report the manifest's version count, head version identifier and full head content hash. Traces SHALL keep no independent version counter or hash.

#### Scenario: Edit, promote and restore
- **WHEN** a script tool or skill is saved, edited, promoted and restored
- **THEN** each registry read agrees with the current manifest, including changes that leave the script or body unchanged

#### Scenario: Reopen and rebuild
- **WHEN** the app reopens after the derived item index is lost
- **THEN** rebuilding it preserves both artifacts' version identifiers and hashes

#### Scenario: No readable manifest
- **WHEN** a registered skill or script tool has no readable manifest
- **THEN** its measurements remain available with no version identifier or hash and a zero count

### Requirement: A repaired keychain unlocks the store without a restart
When the key could not be read at start, the app SHALL try again on each explicit send or provider save, one attempt at a time per profile, and SHALL NOT change the encryption switch.

#### Scenario: The default keychain appears
- **WHEN** the app started without a default keychain, the person creates one and sends a message
- **THEN** one key is kept in it and artifacts can be saved, with the encryption switch as it was

#### Scenario: No keychain at all
- **WHEN** the switch is off and the keychain stays unavailable
- **THEN** a local chat is answered and a provider without a key can be saved

### Requirement: Trying again never weakens the lock
A retry SHALL make a key only when no saved data needs the original one, SHALL check the key against the saved data before using it, and SHALL write nothing in the clear to the store. A key that does not open the saved data SHALL block every write to the profile.

#### Scenario: The keychain has no key for sealed data
- **WHEN** saved data needs a key that the keychain does not have
- **THEN** no key is created, the store stays locked and the sealed files are unchanged

#### Scenario: The keychain has another key
- **WHEN** the key in the keychain does not open the saved data
- **THEN** it is not used, writes are blocked and the sealed files are unchanged

#### Scenario: Another chat saves during the retry
- **WHEN** ordinary writes were allowed and the keychain is being tried again
- **THEN** another chat's reply is still saved
