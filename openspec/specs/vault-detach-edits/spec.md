# vault-detach-edits Specification

## Purpose

Keep external edits to published project notebook pages available after detaching a local vault.

## Requirements

### Requirement: Preserve notebook edits on detach
Detach SHALL retain vault files and earlier notebook versions and import only changed managed content as a person-authored version.

#### Scenario: External edits
- **WHEN** a person detaches after editing several managed pages
- **THEN** the notebook contains the edits in one new version and excludes unrelated notes and history files

#### Scenario: Unchanged or repeated detach
- **WHEN** publication only converted links or the edits are already saved
- **THEN** detach adds no duplicate version

#### Scenario: Conflict or failure
- **WHEN** a published page cannot be read, the two sides diverge or persistence fails
- **THEN** detach returns an error and retains access and originals for recovery
