# visual-lists Specification

## Purpose

Make daily history, projects and agent work recognisable by layout, icon and state.

## Requirements

### Requirement: Daily history
The calendar SHALL align seven local weekday headings with dates and show full-width results below them.

#### Scenario: Portuguese selection
- **WHEN** a person selects a busy day in Portuguese
- **THEN** Monday comes first and the results leave every date in its column

### Requirement: Project browsing
Projects SHALL offer remembered list and card views with recent and name ordering, descriptions, activity and counts.

#### Scenario: Large collection
- **WHEN** seven projects exist
- **THEN** search filters both views

### Requirement: Agent identity
Agents SHALL have round coloured purpose icons editable in the form.

#### Scenario: Saved choice
- **WHEN** the person chooses a glyph and colour
- **THEN** the sidebar, agent cards, activity and chat use that choice

### Requirement: Activity layouts
Activity SHALL remember list, cards or Kanban and share short labelled state icons and colours.

#### Scenario: Board
- **WHEN** Kanban is selected
- **THEN** waiting, running, scheduled, done and failed columns retain access to item actions
