# notes/vault-assistant Specification

## Purpose

Allow scoped note retrieval and reversible assistant edits.

## Requirements

### Requirement: Respect grants and privacy
Assistant search, read, backlinks, create, patch and property tools SHALL follow folder grants, approval and Privado rules, with local undo for writes and confirmation for rename and delete.

#### Scenario: Undo an approved patch
- **WHEN** the person undoes a model edit with no intervening changes
- **THEN** restore the exact previous bytes
