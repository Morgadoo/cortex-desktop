# Spec Delta

## ADDED Requirements

### Requirement: The project notebook is read once while unchanged
Preparing a turn in a project chat SHALL read the project's notebook from the artifact store only when it changed since an earlier turn in the same app session read it, and SHALL find it without reading any manifest that did not change.

#### Scenario: Two turns, no change
- **WHEN** two turns run in a chat of a project with a notebook and nothing changed between them
- **THEN** preparing the second turn reads no file of the notebook

#### Scenario: The notebook changed
- **WHEN** Cortex or the person saves the notebook between two turns
- **THEN** the second turn's prompt contains the new notebook
