# plan-guard Specification

## Purpose

Detect repeated package identities and detached rows in the implementation plan.

## Requirements

### Requirement: Check detail identities and attachment
The standalone checker SHALL return a nonzero status for duplicate detail IDs, duplicate package slugs or detached detail rows and identify the affected lines. It SHALL ignore summary and history tables.

#### Scenario: Independent collisions
- **WHEN** two packages share an ID and a third reuses one slug under another ID
- **THEN** both conflicts identify their first and repeated lines

#### Scenario: Interrupted table
- **WHEN** a blank line separates two repeated rows from a detail table
- **THEN** both rows are flagged as detached and still participate in duplicate detection

#### Scenario: Letter suffixes
- **WHEN** a clean plan distinguishes base IDs from lowercase and uppercase suffix variants and repeats references in the log
- **THEN** the checker succeeds
