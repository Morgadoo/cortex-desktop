## ADDED Requirements

### Requirement: The monthly stop preserves the turn's allowance
The saved monthly stop SHALL state the amount available to the turn when it started and the amount spent by that turn, marking estimates as such. It SHALL distinguish that allowance from the full monthly budget. Reopening the conversation SHALL preserve this explanation, link to the agent budget and offer no Continue action for the exhausted allowance.

#### Scenario: An estimated call crosses the remaining allowance
- **WHEN** a turn starts with USD 1.00 left of a USD 10.00 monthly budget and spends an estimated USD 1.50
- **THEN** the notice identifies the monthly stop, USD 1.00 available at the start and USD 1.50 spent as an estimate, with no further paid call

#### Scenario: A later change does not rewrite the past
- **WHEN** the person raises the monthly budget or a new month starts and the conversation is reopened
- **THEN** the saved explanation still shows the original amounts, and a new message is checked against the current allowance
