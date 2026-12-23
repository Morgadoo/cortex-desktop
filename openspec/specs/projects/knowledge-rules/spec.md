# projects/knowledge-rules Specification

## Purpose

Let people share project terminology with agents and check typed notes and code against local rules.

## Requirements

### Requirement: Project vocabulary
Project turns SHALL include relevant terms, synonyms and definitions from the approved project's `Glossário.md` within existing context and privacy limits.

#### Scenario: Match a synonym
- **WHEN** a turn mentions a synonym of one entry
- **THEN** the matching entry appears once and unrelated entries stay out

#### Scenario: Detached folder
- **WHEN** a project loses its attachment
- **THEN** subsequent turns receive no terms from that folder and its files remain unchanged

### Requirement: Typed notes and links
The vault SHALL index note types, properties and named wikilink relations and reflect additions, edits and removals on refresh.

#### Scenario: Target removed
- **WHEN** a linked note disappears
- **THEN** the relation remains unresolved and no longer supplies the previous target type

### Requirement: Deterministic checks
The Rules command and the project-only `rules_check` tool SHALL report the same ordered findings with relative subject path, rule path and explanation for each failed check in `Regras/`. Each rule SHALL have a sentence and a machine-readable front matter block.

#### Scenario: Invalid properties
- **WHEN** a required property is empty and another has a disallowed value
- **THEN** both violations appear separately

#### Scenario: Cardinality and target type
- **WHEN** two links exceed an exact or maximum count of one and one points to the wrong type
- **THEN** the checker reports the count and the incompatible target

#### Scenario: Code conventions
- **WHEN** a linked, approved repository contains a non-Rust file under a Rust-only prefix and a forbidden dependency in its manifest
- **THEN** both paths appear with their respective rule and reason

#### Scenario: Incomplete check
- **WHEN** a rule is malformed or a required scope is unavailable
- **THEN** the report identifies the problem and cannot be mistaken for a clean check

### Requirement: Explicit conversion
Each active decision SHALL offer one action to create a rule or vision note while preserving the original decision and its history.

#### Scenario: Review before saving
- **WHEN** the person chooses a rule
- **THEN** the decision text is offered for review and no note is written until the person confirms a valid rule

#### Scenario: Vision note
- **WHEN** the person confirms a vision note
- **THEN** the project receives a new Markdown note without overwriting existing files or activating a rule
