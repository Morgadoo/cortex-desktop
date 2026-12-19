## ADDED Requirements

### Requirement: Turn charges include cached reads and delegated work
Code turns SHALL keep the USD 2 default cap, with Continue renewing it one turn at a time. Personal and estimated prices SHALL charge cached reads at ten percent of input unless explicitly priced. Worker totals SHALL count once towards the parent budget.

#### Scenario: Worker reaches the cap
- **WHEN** a worker finishes with enough estimated spend to exhaust the parent's remaining budget
- **THEN** the parent counts its tokens and estimate and forces the next step to summarise

### Requirement: A forced final step leaves an actionable stop
The conversation SHALL explain a forced final step and the active task SHALL show Needs you even with changes. Estimated charges SHALL be identified with access to model prices.

#### Scenario: Continue after a turn limit
- **WHEN** the person chooses Continue after a cost, time or step stop
- **THEN** a fresh turn resumes the saved work and clears the stop marker

#### Scenario: Monthly budget exhausted
- **WHEN** the agent runs out of monthly funds
- **THEN** the stop links to its budget and offers no Continue action
