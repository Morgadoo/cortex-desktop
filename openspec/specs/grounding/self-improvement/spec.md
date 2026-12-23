# grounding/self-improvement Specification

## Purpose

Keep autonomous improvement out of the default desktop build.

## Requirements

### Requirement: Autonomous improvement requires an opt-in build

The desktop app SHALL exclude autonomous improvement unless built with `self-improvement` and SHALL show learning switches only when that feature is compiled.

#### Scenario: An existing profile opens in a default build

- **GIVEN** all learning switches were previously enabled
- **WHEN** an agent finishes work and scheduled maintenance runs
- **THEN** no reflection, weekly review, nightly evaluation or automatic pruning runs
- **AND** the app neither offers `propose_change` nor displays the learning switches
- **AND** manual evaluation cases and artifact controls remain available

#### Scenario: The build includes autonomous improvement

- **WHEN** the app is built with `self-improvement`
- **THEN** the knowledge page offers the learning switches and automatic jobs respect their settings
- **AND** eligible chats offer proposals subject to the existing review and approval rules

#### Scenario: Settings stay open during scheduled work

- **GIVEN** a review or evaluation ran after the knowledge page opened
- **WHEN** the user changes a learning switch
- **THEN** the scheduler's latest review and evaluation timestamps are preserved
