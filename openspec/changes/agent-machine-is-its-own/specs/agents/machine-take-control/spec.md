## MODIFIED Requirements

### Requirement: One holder of the agent's machine at a time
Each agent's machine SHALL be held by the agent, by the person, or by nobody (paused), as a state kept in the backend. The person SHALL be able to take the machine ("Take control"), give it back ("Give back"), pause the agent without taking the machine ("Pause") and let it continue ("Resume"). A request to stop or destroy the machine SHALL pause it, and SHALL give it back to the agent only once it has ended.

#### Scenario: Taking and giving back
- **WHEN** the person takes control and later gives it back
- **THEN** the state is the person's in between and the agent's afterwards

#### Scenario: Pausing does not give input
- **WHEN** the person pauses the agent
- **THEN** the agent does not act and the person's input still does not reach the machine

#### Scenario: The panel closes while the person holds the machine
- **WHEN** the stream ends while the person holds the machine
- **THEN** the agent is paused, not given the machine

#### Scenario: Stopping while the agent acts
- **WHEN** the person stops the machine while the agent acts
- **THEN** the agent's next action waits, and it gets the machine back when the machine has ended
