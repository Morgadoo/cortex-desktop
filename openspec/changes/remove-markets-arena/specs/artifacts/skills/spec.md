## ADDED Requirements

### Requirement: Skills come from the user's files or one link

Competências SHALL let the user write a skill, import a `SKILL.md` file and import one skill from a link the user types. It SHALL NOT offer to browse skill catalogues, to publish skills as a catalogue, or to import Claude plugins or plugin marketplaces.

#### Scenario: The add menu

- **WHEN** the user opens Competências' add menu
- **THEN** it offers a new skill, a `SKILL.md` file and a link, and no catalogue or Claude plugin item

#### Scenario: A SKILL.md still imports

- **WHEN** the user imports a `SKILL.md` file
- **THEN** the skill is added and recorded as a skill artifact with its origin
