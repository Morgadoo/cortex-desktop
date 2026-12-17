## ADDED Requirements

### Requirement: A run's artifact says which agent made it
A card of an artifact whose origin names an agent run SHALL say "From a run of the agent {name}", with the agent's current name, or the recorded one when the agent is gone.

#### Scenario: A report's card
- **WHEN** the gallery lists the report of a run of the agent "Notícias"
- **THEN** its card says "From a run of the agent Notícias"

### Requirement: Artifacts are found by agent run
When some artifact came from an agent run, the Origin filter SHALL offer a group "Agent runs" with "All agent runs" and one choice per agent, each showing only the artifacts of those runs.

#### Scenario: Filter by agent
- **WHEN** the person picks the agent "Notícias" under Agent runs
- **THEN** only the artifacts of that agent's runs are shown
