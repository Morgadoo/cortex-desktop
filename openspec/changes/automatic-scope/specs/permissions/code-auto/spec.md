## MODIFIED Requirements

### Requirement: Interactive Code Auto uses the approved folder
Automatic SHALL run routine local work without cards where it is isolated, and ask for explicit risky effects. Before a command that runs on this computer without isolation it SHALL ask, in every chat, unless the person allowed such commands for the chat, or nothing here isolates commands and it only reads in its folder. It MAY consult the local Decisor, which can only add a card. Advanced settings SHALL offer asking more often, and never asking where nothing isolates an approved folder.

#### Scenario: Local development
- **WHEN** a Code task edits files, runs tests and commits on its branch in its isolation
- **THEN** no approval card interrupts it

#### Scenario: No isolation here
- **WHEN** nothing on this computer can isolate commands and the model runs the tests of a Code folder in Automatic
- **THEN** a card says that the command runs on the person's computer, and allowing it lets the chat go on without asking again

#### Scenario: A chat without a Code folder
- **WHEN** an ordinary chat in Automatic runs a Shell command that changes something
- **THEN** a card says that the command runs on the person's computer

#### Scenario: Crossing a boundary
- **WHEN** a Code chat pushes, reads credentials or writes outside its folder and application scratch space
- **THEN** it asks even after a grant

#### Scenario: Silent assessment
- **WHEN** the Decisor assesses an ambiguous command that may run and does not raise it
- **THEN** the timeline shows the decision and reason without an approval card

#### Scenario: No answer from the Decisor
- **WHEN** the Decisor does not answer about an ambiguous command
- **THEN** the command runs only if it is isolated or the chat may work without isolation
