# settings/provider-status Specification

## Purpose

Say about each model service only what Cortex knows, and where it knows it from.

## Requirements

### Requirement: The status comes from the last real call
Settings → Model SHALL say of a service that is set up and enabled that it is on and, from the last real call to it since Cortex started, that it gave no answer since a time, or why it refused. Before any call it SHALL say only "On". It SHALL NOT say that a service works because a key is saved.

#### Scenario: No answer
- **WHEN** the last calls to a service got no answer, the first of them at 17:13
- **THEN** its status is "On, no answer since 17:13"

#### Scenario: It answers again
- **WHEN** a later call to the service is answered
- **THEN** its status no longer mentions the failure

### Requirement: Nothing is asked in the background
Opening Settings SHALL NOT call the service. A Test button next to the status SHALL make one call when pressed, and the status SHALL then say how it ended.

#### Scenario: Opening Settings
- **WHEN** the person opens Settings → Model
- **THEN** no request reaches the service

#### Scenario: Testing
- **WHEN** the person presses Test and the service answers
- **THEN** the status is "On" with the time of that answer
