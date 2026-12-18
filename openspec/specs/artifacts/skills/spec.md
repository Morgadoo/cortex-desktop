# artifacts/skills Specification

## Purpose

How a skill is stored as an artifact with a manifest that records where it came from, and how its classification limits which models may read it.

## Requirements

### Requirement: A skill is a skill artifact with its origin

Every save of a skill SHALL record it in the artifact store as an artifact of type `skill`, with the skill's `SKILL.md`, unchanged, as its source and the envelope as its manifest. The first save SHALL set the provenance: who made it, the chat it was made in when the assistant made it, and the outside source when it was imported. Later saves SHALL add versions; deleting the skill SHALL delete its artifact.

#### Scenario: The assistant saves a skill in a chat

- **WHEN** the assistant saves the skill `weekly-report` in the chat "Friday"
- **THEN** the store holds a `skill` artifact titled `weekly-report` whose provenance names the assistant as its maker and "Friday" as its chat

#### Scenario: A skill imported from a link

- **WHEN** the user imports a skill from `https://example.com/skills/report/SKILL.md`
- **THEN** its artifact's provenance lists that URL as a web source

#### Scenario: Deleting a skill

- **WHEN** the user deletes a skill in Competências
- **THEN** its artifact is no longer in the store

### Requirement: Skills have a classification that the gate applies

A new skill artifact SHALL take the user's default classification for new artifacts. A skill whose classification the turn's model may not read SHALL NOT be loaded by `use_skill`, and SHALL NOT be listed to that model. A skill with no artifact SHALL count as `internal`.

#### Scenario: A confidential skill and a cloud model

- **WHEN** the skill `salaries` is classified confidential and a chat on a cloud model calls `use_skill` with `salaries`
- **THEN** the skill is not loaded, the model is told why, and `salaries` is not in the skills its prompt lists

#### Scenario: A model on this computer

- **WHEN** the same chat runs on a model on this computer
- **THEN** `use_skill` loads `salaries`

### Requirement: Competências shows where a skill came from

The skill editor SHALL show a skill's origin: written by the user, saved by the assistant (with its chat), or imported (with the file name or URL).

#### Scenario: An imported skill

- **WHEN** the user opens a skill imported from a link
- **THEN** the editor reads "Imported from" followed by the link

### Requirement: Skills come from the user's files or one link

Competências SHALL let the user write a skill, import a `SKILL.md` file and import one skill from a link the user types. It SHALL NOT offer to browse skill catalogues, to publish skills as a catalogue, or to import Claude plugins or plugin marketplaces.

#### Scenario: The add menu

- **WHEN** the user opens Competências' add menu
- **THEN** it offers a new skill, a `SKILL.md` file and a link, and no catalogue or Claude plugin item

#### Scenario: A SKILL.md still imports

- **WHEN** the user imports a `SKILL.md` file
- **THEN** the skill is added and recorded as a skill artifact with its origin
