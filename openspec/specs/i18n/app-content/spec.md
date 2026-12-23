# i18n/app-content Specification

## Purpose

Defines which content the interface translates: text the app ships (built-in workflows) is translated whole, text the user wrote never is, and a sentence is never glued to a date or a count.

## Requirements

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

### Requirement: Counts are plural pairs
Interface text with a count SHALL be a plural pair translated with every plural form the language needs (Arabic: zero, one, two, few, many, other). A label and a count SHALL NOT be glued into one translated phrase.

#### Scenario: One tool
- **WHEN** a Ligação has one tool and the interface is in Portuguese
- **THEN** it reads "1 ferramenta"

#### Scenario: Ligações tabs
- **WHEN** the person has four apps
- **THEN** the tab shows the name and the count apart, not "O teu 4"

### Requirement: Dates are written as the language writes them
A calendar date shown to the person SHALL be written with `Intl.DateTimeFormat` in the interface language, never as ISO. The built-in models' notes SHALL be in the string catalog.

#### Scenario: A date in Portuguese
- **WHEN** a once-only task runs on 2026-12-18
- **THEN** its schedule shows 18/12/2026, not 2026-12-18

### Requirement: Messages take their own direction
Message paragraphs and the person's own messages SHALL take their direction from their own text (`dir="auto"`).

#### Scenario: Portuguese in the Arabic interface
- **WHEN** a reply in Portuguese is shown with the interface in Arabic
- **THEN** its paragraphs are left to right and end with their full stop on the right

### Requirement: Localised worker rows
The interface SHALL translate worker status, tool activity and step labels in all supported languages.

#### Scenario: Portuguese delegation
- **WHEN** a worker starts in pt-PT
- **THEN** the row shows the Portuguese starting label and preserves any tool arguments

### Requirement: Preserve generated content
Translation SHALL preserve plan, message, tool and artifact text and explicitly name notifications in the sound setting.

#### Scenario: Portuguese plan
- **WHEN** a generated item ends in files
- **THEN** files stays in English

### Requirement: Plain language for task actions

The interface SHALL describe separate task folders and project access limits in everyday language in English and all five translations. European Portuguese SHALL address the user as tu.

#### Scenario: Choosing where to work

- **WHEN** a person chooses a separate folder in Code
- **THEN** the option describes the folder and its own branch without requiring knowledge of worktrees

#### Scenario: Project limits cannot be applied

- **WHEN** a project request cannot be restricted to the project
- **THEN** the message explains the access limit without requiring knowledge of runners
