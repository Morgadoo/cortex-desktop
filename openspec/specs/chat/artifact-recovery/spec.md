# chat/artifact-recovery Specification

## Purpose

End the turn cleanly when an artifact cannot be saved, and save it once after the person repairs the cause.

## Requirements

### Requirement: A failed artifact does not repeat its error
A turn SHALL stop at the first artifact save refused because the store is locked, and at the third artifact call in a row without content, even if the calls differ. It SHALL say the cause once, show one "Artifact not saved" card for the attempts and offer Continue once. The cause SHALL distinguish a missing default keychain from a keychain that is locked or not answering, without the system's diagnostic or a local path.

#### Scenario: No default keychain
- **WHEN** the system has no default keychain and the model saves an artifact
- **THEN** the turn stops after that one model request, says that no default keychain was found and what to do, and nothing is saved

#### Scenario: Content sent in the wrong field
- **WHEN** the model calls the tool three times in a row with a document in the title and no content
- **THEN** the turn stops, one card says the artifact was not saved, and the document is not shown as a title

#### Scenario: The model corrects itself
- **WHEN** a call without content is followed by one with content
- **THEN** the artifact is saved with one version, the turn goes on, and only the saved artifact has a card

### Requirement: Continue saves the artifact once after the repair
Continue SHALL send nothing to the model while the save would fail for the same reason, and SHALL then say the reason known at that moment and stay available. After the keychain is repaired, one Continue in the same chat SHALL save exactly one sealed version without a restart.

#### Scenario: Continue before the repair
- **WHEN** the person presses Continue and the keychain still does not give the key
- **THEN** no model request is made, the current cause is shown and Continue can be pressed again

#### Scenario: Continue after the repair
- **WHEN** the person sets up an unlocked default keychain and presses Continue
- **THEN** the same chat has one artifact with one encrypted version, the stop is gone, and the artifact opens after a restart

### Requirement: The cause of the stop is the same everywhere
Today, the board and Activity SHALL say that a task stopped because an artifact could not be saved, or because it was repeating itself, and SHALL NOT call either a turn limit.

#### Scenario: A code task stops on a locked store
- **WHEN** a code task's turn stops because the artifact store is locked
- **THEN** the task needs the person and its reason says an artifact could not be saved

### Requirement: An artifact is shown as created only when saved
The chat SHALL show an artifact as created or edited only with the store's confirmation for that artifact. A call that ended without it SHALL read as not saved, never as still loading.

#### Scenario: A reply without a receipt
- **WHEN** a finished turn has an artifact call with no confirmed version
- **THEN** its card says the artifact was not saved and offers nothing to open
