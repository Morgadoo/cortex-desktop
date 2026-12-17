# agents/machine-take-control Specification

## Purpose

Lets the person take control of an agent's machine, hand it back or pause the agent, with a review pause before irreversible actions and the agent's clicks marked.

## Requirements

### Requirement: One holder of the agent's machine at a time
Each agent's machine SHALL be held by the agent, by the person, or by nobody (paused), as a state kept in the backend. The person SHALL be able to take the machine ("Take control"), give it back ("Give back"), pause the agent without taking the machine ("Pause") and let it continue ("Resume"). Stopping or destroying the machine SHALL give it back to the agent.

#### Scenario: Taking and giving back
- **WHEN** the person takes control and later gives it back
- **THEN** the state is the person's in between and the agent's afterwards

#### Scenario: Pausing does not give input
- **WHEN** the person pauses the agent
- **THEN** the agent does not act and the person's input still does not reach the machine

#### Scenario: The panel closes while the person holds the machine
- **WHEN** the stream ends while the person holds the machine
- **THEN** the agent is paused, not given the machine

### Requirement: The person's input reaches the machine only while they hold it
The bridge SHALL forward the person's key and pointer messages to the machine only while the backend state says the person holds the machine, read for each message; a flag from the window SHALL NOT decide it. Clipboard, power and screen-size messages SHALL stay dropped in every state. When the person's hold ends, the bridge SHALL release any key or button it forwarded and that is still held.

#### Scenario: Input while the agent holds the machine
- **WHEN** the person clicks or types on the screen while the agent holds the machine
- **THEN** nothing of it reaches the machine

#### Scenario: Input while the person holds the machine
- **WHEN** the person holds the machine and clicks or types on the screen
- **THEN** the clicks and keys reach the machine

#### Scenario: Giving back releases held keys
- **WHEN** the person gives the machine back while a key or button is down
- **THEN** the machine receives its release and no further input

### Requirement: The agent waits while it does not hold the machine
An agent's computer action on its machine SHALL wait while the person holds the machine or the agent is paused, for at most ten minutes. When the person held the machine meanwhile, the action SHALL NOT run and the model SHALL be told in one sentence that the person took over and that it should look again. After a pause without the person's hands, the action SHALL run.

#### Scenario: The person takes over
- **WHEN** the agent's action waits while the person holds the machine, and the person gives it back
- **THEN** the action is not run and the model is told the person took over

#### Scenario: Paused and resumed
- **WHEN** the agent's action waits while paused, and the person resumes
- **THEN** the action runs

### Requirement: The person has priority and can stop the agent at once
A click, scroll or key on the live screen while the agent acts SHALL pause it. Pressing Esc twice in quick succession anywhere in the app SHALL pause every agent that is acting, and say how many were paused. Neither SHALL change an agent that is not acting.

#### Scenario: A click while the agent acts
- **WHEN** the person clicks on the screen while the agent acts
- **THEN** the agent is paused and the click does not reach the machine

#### Scenario: Esc twice
- **WHEN** the person presses Esc twice within a short time while an agent acts
- **THEN** that agent is paused

#### Scenario: Esc twice with no agent acting
- **WHEN** no agent is acting
- **THEN** Esc twice pauses nothing

### Requirement: A review pause precedes irreversible actions
Before an action on the agent's machine that is marked irreversible runs, the app SHALL show a countdown with "Cancel", of 4 seconds by default and 3 to 5 seconds by an advanced setting, and SHALL mark the action's target point on the live screen. Cancelling, pausing or taking the machine during the countdown SHALL keep the action from running, and the model SHALL be told. When the agent's screen is not shown, the countdown SHALL appear elsewhere in the window.

#### Scenario: Cancelled
- **WHEN** the person presses "Cancel" during the countdown
- **THEN** the action does not run and the model is told the person cancelled it

#### Scenario: Not cancelled
- **WHEN** the countdown ends with nobody stepping in
- **THEN** the action runs

### Requirement: The agent's clicks are marked
Before the agent clicks or moves the pointer on its machine, the live screen SHALL briefly mark the point.

#### Scenario: A click is marked
- **WHEN** the agent clicks at a point while its screen is shown
- **THEN** a mark appears at that point just before the click
