# quality/v1-walkthrough Specification

## Purpose

Keep the first day of personal version 1 reproducible without a paid account.

## Requirements

### Requirement: First day in simple mode
The offline CI journeys SHALL exercise the real app with isolated profiles and test models, leaving advanced options off during the walkthrough.

#### Scenario: Choosing who answers
- **WHEN** a new user completes welcome and chats through a service, then tries Privado with and without a local model
- **THEN** the service answers only on request, a missing model leaves the message unsent and a configured local model answers privately

#### Scenario: Organising a day
- **WHEN** the person adds a project task, runs a routine that fails, requests a document and opens settings
- **THEN** Hoje shows the task, the routine explains the failure, the document opens with its contents in Biblioteca and basic settings are accessible

### Requirement: Walkthrough evidence
The release documentation SHALL distinguish observed results from manual steps and explain unfamiliar terms in European Portuguese.

#### Scenario: A difficulty is found
- **WHEN** the walkthrough reveals a confusing step or bug
- **THEN** its severity and remedy are recorded, with a regression check for each small fix and a plan entry for larger work
