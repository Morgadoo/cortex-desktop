# repo-graph Specification

## Purpose

Find relevant repository references locally before sending a Code task.

## Requirements

### Requirement: Scoped repository map
Code SHALL map only an approved registered checkout on request, read-only and offline, with entry, byte, result and time limits.

#### Scenario: Unsafe content
- **WHEN** a checkout contains ignored or private files, links or paths outside its root
- **THEN** the map excludes them and rejects an unknown repository

#### Scenario: Large tree
- **WHEN** a scan reaches a budget
- **THEN** it stops and indicates incomplete results

### Requirement: Explicit context
Code SHALL support local search by path, symbol and import and adding a selected reference to a task draft.

#### Scenario: Choose a match
- **WHEN** a user chooses a reference
- **THEN** the draft for that repository includes the reference without submitting it or copying source bodies
