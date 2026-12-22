## MODIFIED Requirements

### Requirement: Interactive Code Auto uses the approved folder
Auto SHALL run routine local work in the approved folder without cards when it is isolated, or when the person allowed this chat, or every approved folder, to work without isolation. It SHALL ask for explicit risky effects and MAY consult the local Decisor, which can only add a card. Advanced settings SHALL offer asking more often.

#### Scenario: Local development
- **WHEN** a Code task edits files, runs tests and commits on its branch in its sandbox
- **THEN** no approval card interrupts it

#### Scenario: Local development without isolation
- **WHEN** the same work runs where nothing can isolate it
- **THEN** one card asks for that chat, and no card repeats it

#### Scenario: Crossing a boundary
- **WHEN** a Code chat pushes, reads credentials or writes outside its folder and application scratch space
- **THEN** it asks even after a grant

#### Scenario: Silent assessment
- **WHEN** the Decisor assesses an ambiguous command that may run and does not raise it
- **THEN** the timeline shows the decision and reason without an approval card

#### Scenario: No answer from the Decisor
- **WHEN** the Decisor does not answer about an ambiguous command
- **THEN** the command runs only if it is isolated or the chat may work without isolation
