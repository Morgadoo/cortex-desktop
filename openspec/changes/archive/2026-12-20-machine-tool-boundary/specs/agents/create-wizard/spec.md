## ADDED Requirements

### Requirement: Choosing a machine withdraws desktop Web and Files grants
The wizard SHALL explain that Web and Files run on the desktop. When a machine is selected it SHALL explain why these tools are unavailable and omit them from the saved grants, including those from a draft.

#### Scenario: With a machine
- **WHEN** the person chooses a machine for an agent whose draft includes Web and Files
- **THEN** the wizard explains that the agent can use its own browser and files through its screen and grants neither desktop connection, even if machine creation fails
