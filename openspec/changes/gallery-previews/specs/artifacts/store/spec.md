# Spec Delta: artifacts/store

## ADDED Requirements

### Requirement: The store remembers when each artifact was last opened
The store SHALL keep, per artifact, when it was last opened in the artifact panel, in one file of the store written like the rest of it (sealed in a sealed store), holding only ids and times. Deleting an artifact SHALL remove its entry. A file that cannot be read SHALL read as no times, not stop the gallery.

#### Scenario: Opening is recorded and sealed
- **WHEN** the user opens a document of the app's store in the panel
- **THEN** the store gives that time for the document, and the file holding it is sealed and names no title

#### Scenario: Deleting forgets it
- **WHEN** that document is then deleted
- **THEN** the store no longer has a time for its id
