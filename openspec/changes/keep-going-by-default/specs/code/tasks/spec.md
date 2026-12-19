## ADDED Requirements

### Requirement: Interactive limits warn by default
Interactive tasks and chats SHALL default to Warn when no policy is stored. Advanced settings SHALL offer Stop. New task defaults SHALL be 200 steps, USD 2 and no timer. Warn SHALL record translated notices at multiples of active thresholds and continue until the lower of five step intervals and 1000 steps, where the normal limit stop applies.

#### Scenario: Spending continues
- **WHEN** a task crosses USD 2 and USD 4 on successive calls
- **THEN** each crossing records the spend and how to cancel, and the task can finish normally

#### Scenario: Step ceiling
- **WHEN** a task configured for 300 steps keeps calling tools
- **THEN** it warns at 300, 600 and 900 and stops at 1000

#### Scenario: Continue after changing limits
- **WHEN** the person opens Change limits from a turn stop and disables a threshold
- **THEN** Continue SHALL use the current settings, with zero disabling each threshold and the 1000-step safety ceiling still in force

### Requirement: Hard limits remain binding
Stop, scheduled and unattended turns SHALL keep the existing stops. Monthly and shared budgets SHALL remain hard even in Warn. Only real limit stops SHALL trigger the existing quiet state.

#### Scenario: Shared money is gone
- **WHEN** delegated workers exhaust the parent's remaining money
- **THEN** no further paid call starts in the batch or parent

### Requirement: Repeated calls are visible
The guard SHALL warn the person and nudge the model on the fifth consecutive identical tool call regardless of result, retaining the existing identical failure stop.

#### Scenario: Successful loop
- **WHEN** the same read succeeds five times in a row
- **THEN** the fifth result includes a note to change course and the conversation records a warning
