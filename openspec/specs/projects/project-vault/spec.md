# projects/project-vault Specification

## Purpose

Include attached notes in project search without copying them.

## Requirements

### Requirement: Attach a folder or subtree
Projects SHALL restrict note results to attached paths and open citations at the referenced heading or block.

#### Scenario: Detach
- **WHEN** the person removes the attachment
- **THEN** the source disappears from project search and every file remains intact
