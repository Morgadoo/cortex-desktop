# permissions/code-auto Specification

## Purpose

Allow routine interactive Code actions in the approved folder while retaining approval for risky operations.

## Requirements

### Requirement: Interactive Code Auto uses the approved folder
Auto SHALL run routine local work without cards regardless of isolation, ask for explicit risky effects and consult the local Decisor silently for ambiguous actions. Advanced settings SHALL offer the previous behavior.

#### Scenario: Local development
- **WHEN** a Code task edits files, runs tests and commits on its branch without isolation
- **THEN** no approval card interrupts it

#### Scenario: Crossing a boundary
- **WHEN** a Code chat pushes, reads credentials or writes outside its folder and application scratch space
- **THEN** it asks even after a grant

#### Scenario: Silent assessment
- **WHEN** the Decisor assesses an ambiguous command
- **THEN** the timeline shows the decision and reason without an approval card
