## ADDED Requirements

### Requirement: One attachment for project rules
The project SHALL use only its current Notes attachment for glossary entries, rule files, typed notes and decision drafts. Rules SHALL offer no separate folder grant.

#### Scenario: Attached subfolder
- **WHEN** a person attaches a subfolder in the project
- **THEN** glossary matches, Rules and `rules_check` use that scope and decision conversion writes only there

#### Scenario: Revocation
- **WHEN** the person detaches Notes
- **THEN** subsequent reads return no terms, checks and conversions fail, and existing files stay intact

#### Scenario: Other project
- **WHEN** an unattached project's agent supplies an attached project's identifier
- **THEN** no glossary or findings from the other project are returned
