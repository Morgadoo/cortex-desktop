## ADDED Requirements

### Requirement: An agent's avatar is always visible
An agent's avatar SHALL show its emoji when the system can draw it, and the first letter of the agent's name otherwise, on the same tile. A list that names agents in plain text SHALL leave out an emoji the system cannot draw. An empty box SHALL NOT be shown for an avatar.

#### Scenario: No emoji font
- **WHEN** the agent "Investigador" has the avatar 🔎 and the system has no emoji font
- **THEN** its tile in the sidebar and on its page shows "I"

#### Scenario: With an emoji font
- **WHEN** the system has an emoji font
- **THEN** the tile shows 🔎, as before
