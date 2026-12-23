## MODIFIED Requirements

### Requirement: Interactive Code Auto uses the approved folder
Automatic SHALL run routine local work without cards where the work is isolated, ask for explicit risky effects and consult the local Decisor silently for ambiguous actions. Before a command that runs on this computer without isolation, Automatic SHALL ask, in every chat, unless the person allowed such commands for the chat, or nothing here isolates commands and it only reads in its folder. Advanced settings SHALL offer to ask more often.

#### Scenario: Local development
- **WHEN** a Code task edits files, runs tests and commits on its branch in its isolation
- **THEN** no approval card interrupts it

#### Scenario: No isolation here
- **WHEN** nothing on this computer can isolate commands and the model runs the tests of a Code folder in Automatic
- **THEN** a card says that the command runs on the person's computer, and "Always allow" lets the chat go on without asking again

#### Scenario: A chat without a Code folder
- **WHEN** an ordinary chat in Automatic runs a Shell command that changes something
- **THEN** a card says that the command runs on the person's computer

#### Scenario: Crossing a boundary
- **WHEN** a Code chat pushes, reads credentials or writes outside its folder and application scratch space
- **THEN** it asks even after a grant

#### Scenario: Silent assessment
- **WHEN** the Decisor assesses an ambiguous command
- **THEN** the timeline shows the decision and reason without an approval card

## ADDED Requirements

### Requirement: Git on this computer asks
`git` SHALL count as a command that only reads in the isolation and nowhere else.

#### Scenario: Git without isolation
- **WHEN** the model runs `git status` on this computer in Automatic
- **THEN** a card asks first

### Requirement: The card says that a command runs on this computer
A card for a command that is not isolated SHALL say that it runs on the person's computer, also when it asks for another reason.

#### Scenario: Two reasons
- **WHEN** the model runs `sudo` on this computer
- **THEN** the card says that it runs as administrator and that it runs on the person's computer

#### Scenario: An agent that asks first
- **WHEN** an agent that asks before `terminal_start` starts a command on this computer
- **THEN** its first card says that it runs on the person's computer
