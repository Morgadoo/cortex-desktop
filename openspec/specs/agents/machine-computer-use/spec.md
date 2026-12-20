# agents/machine-computer-use Specification

## Purpose

Lets an agent that has its own machine use the computer tool only inside that machine, with fewer approvals there and its screen treated as untrusted content.

## Requirements

### Requirement: An agent with a machine uses computer only inside it
When an agent has a machine, the app SHALL offer it the `computer` tool aimed at that machine, SHALL run its screenshots and actions inside the machine's container, and SHALL NOT capture or act on the person's own screen for that agent's calls, whether or not computer use on the person's screen is on. Chats and agents without a machine SHALL keep using the person's screen under the existing setting.

#### Scenario: Actions go to the machine
- **WHEN** an agent with a running machine takes a screenshot and clicks
- **THEN** both run as `podman exec` on that machine's container and nothing is captured from or sent to the person's screen

#### Scenario: An agent whose tool list predates its machine
- **WHEN** an agent with a machine has a tool list that does not name `computer`
- **THEN** it is still offered `computer` aimed at its machine

#### Scenario: The machine is not running
- **WHEN** an agent with a stopped machine calls `computer`
- **THEN** nothing runs, the result says in one sentence that the machine is not running and tells the model to offer to start it, and the person's screen is not used

#### Scenario: Starting on request
- **WHEN** the model calls `computer` with `start_machine` for an agent whose machine is stopped
- **THEN** the machine starts under the limit of two running machines

#### Scenario: No machine
- **WHEN** a chat without an agent, or an agent without a machine, calls `computer` with computer use on
- **THEN** it acts on the person's screen as before

### Requirement: Actions inside the agent's machine need fewer approvals
An action inside the agent's own machine SHALL run without an approval card in every approval mode except Plan, unless its stated intent sends, submits, posts or pays, it matches a risky pattern, or it states no intent; those SHALL ask in every mode and SHALL be refused in scheduled runs. The Decisor and the agent's "ask first" list SHALL still be able to add a card.

#### Scenario: A click in Ask mode
- **WHEN** an agent clicks a text field inside its machine in Ask mode with intent "click the name field"
- **THEN** the click runs without a card

#### Scenario: Submitting a form
- **WHEN** the action's intent is "submit the form" or "buy the ticket", or the action is marked irreversible whatever the language of its intent
- **THEN** it asks in every mode, and a scheduled run refuses it

#### Scenario: Plan mode
- **WHEN** the turn is in Plan mode
- **THEN** any action other than a screenshot is refused, as on the host

### Requirement: The machine's screen is untrusted content
What the agent sees on its machine's screen SHALL count as untrusted web content for the untrusted-content gate: after it, host tools that change files or send data SHALL follow that gate, as after reading a web page.

#### Scenario: Writing a file after seeing the machine
- **WHEN** a conversation took a screenshot of the agent's machine and then writes a file on the host
- **THEN** the gate asks before the write

### Requirement: The machine stops cleanly
Stopping a machine SHALL end its container with exit code 0.

#### Scenario: Stop
- **WHEN** `podman stop` stops a running machine
- **THEN** the container exits with code 0

### Requirement: An agent with a machine writes in the interface language
The prompt of an agent with a machine SHALL name the interface language (the one the message was sent from, else the one the window was last shown in) and ask that everything the person reads, the short notes between actions included, be written in it unless the person writes in another language.

#### Scenario: Portuguese interface
- **WHEN** the interface is in Portuguese and the agent narrates between screen actions
- **THEN** its prompt asks for European Portuguese for those notes
