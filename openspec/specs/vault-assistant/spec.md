# vault-assistant Specification

## Purpose

Make selected Markdown notes searchable and editable from chat with reversible writes.

## Requirements

### Requirement: Retrieve locally
Chat SHALL search granted notes by BM25 with available local embeddings, read notes and cite matching locations. Privado SHALL keep data on this device.

#### Scenario: Recall
- **WHEN** a person asks what they wrote about a topic
- **THEN** a matching result supplies a citation that opens the corresponding heading or block

### Requirement: Reversible edits
Create, append and patch SHALL follow normal approval policy, reject stale revisions and offer undo.

#### Scenario: Undo
- **WHEN** the person undoes an unchanged model edit
- **THEN** the exact previous bytes or previous absence are restored
