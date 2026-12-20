# agents/run-outputs-bar Specification

## Purpose

Let people see how an agent run started and open everything it produced from its row.

## Requirements

### Requirement: Historical run details
The app SHALL record the starting model, effort and execution place for a new agent chat and display only recorded details on its run bar.

#### Scenario: Settings change after a run
- **WHEN** an agent's settings change or a later reply uses a different model
- **THEN** the row retains the starting details

#### Scenario: An older chat lacks a snapshot
- **WHEN** the person views or continues that chat
- **THEN** the bar omits unrecorded details even if current settings are available

### Requirement: Inline run results
The row SHALL show up to four outputs initially, report first, and allow keyboard and pointer access to the rest in place.

#### Scenario: Two runs of the same agent
- **WHEN** a person activates the more button on a row with five outputs
- **THEN** the fifth output becomes available in that row without showing another run's results or leaving the page
- **AND** opening it displays it beside the original chat
