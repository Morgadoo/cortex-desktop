## ADDED Requirements

### Requirement: Compatible JSON edits are omitted from same-file notes
Changes SHALL omit shared JSON paths when both tasks make compatible edits to top-level object keys or distinct string catalog entries relative to a common base. It SHALL retain other shared paths and omit a task only when no shared paths remain.

#### Scenario: Independent translations and catalog entries
- **WHEN** two active tasks add different keys to one translation object and different strings to its catalog
- **THEN** neither file triggers a note

#### Scenario: Incompatible edits
- **WHEN** two tasks give a key different values or one deletes a key the other edits
- **THEN** Changes still lists that file

#### Scenario: Comparison is uncertain
- **WHEN** a shared file is unreadable, invalid JSON, an unsupported shape or a non-JSON file
- **THEN** Changes still lists it
