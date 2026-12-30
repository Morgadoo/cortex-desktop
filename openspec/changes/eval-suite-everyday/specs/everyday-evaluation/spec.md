## ADDED Requirements

### Requirement: Everyday cases are judged by saved state
The suite SHALL hold nineteen cases that drive the real app against the simulated model service, and SHALL judge each by what was saved or sent, not by what a reply says.

#### Scenario: A reply claims what did not happen
- **WHEN** the app answers as if the action was done but the saved state does not show it
- **THEN** the case fails

### Requirement: A failed case says what and where
A failed case SHALL say what was expected, what was found and where the evidence is, and the run SHALL exit with a failure.

#### Scenario: A guarded behaviour breaks
- **WHEN** the behaviour a case guards stops working
- **THEN** that case is reported as failed and its evidence folder holds the state it read

### Requirement: One report format
Each case SHALL write a report with the fields of the headless run's report.

#### Scenario: The headless report changes
- **WHEN** a field is added to or removed from the headless run's report
- **THEN** the suite's unit test fails until the suite's report matches

### Requirement: Parts are independent
The parts SHALL run side by side, each with its own profile, driver ports and display, and SHALL contact only services on this computer.

#### Scenario: One part fails to start
- **WHEN** a part's app does not start
- **THEN** its cases are reported as failed and the other parts finish
