# Spec Delta: i18n/app-content

## Purpose

Defines which content the interface translates: text the app ships (built-in workflows) is translated whole, text the user wrote never is, and a sentence is never glued to a date or a count.

## ADDED Requirements

### Requirement: Built-in content is translated whole
The name, description and steps of each built-in workflow SHALL be in the interface's string catalog and shown in the interface language as whole sentences; no part of one SHALL be matched by a shorter template.

#### Scenario: Workflows in Portuguese
- **WHEN** the interface is in Portuguese and the user opens the Library's Workflows tab
- **THEN** the built-in "Meeting notes to actions" workflow shows its Portuguese name, description and steps, and no step mixes English and Portuguese

#### Scenario: The built-in list changes
- **WHEN** a built-in workflow's text changes in the backend and not in the interface's list
- **THEN** `npm test` fails

### Requirement: Content the user wrote is not translated
The name, description and steps of a workflow the user made or customized SHALL be shown exactly as written, in any interface language.

#### Scenario: A user's workflow
- **WHEN** the user's workflow has the step "Read the report"
- **THEN** it is shown as "Read the report" in every interface language

### Requirement: A sentence is not glued to a date
A sentence followed by a date or count SHALL be shown as two sentences, each translated whole.

#### Scenario: Learning after a review
- **WHEN** a weekly knowledge review has run and the interface is in Portuguese
- **THEN** the "Review my knowledge weekly" row shows its description and "Last review: {date}." both in Portuguese

### Requirement: Actions show only when they apply
The Memories tab SHALL NOT offer "Delete all" while there are no memories.

#### Scenario: No memories
- **WHEN** the user has no memories and opens the Library's Memories tab
- **THEN** no "Delete all" button is shown; once a memory exists, it is
