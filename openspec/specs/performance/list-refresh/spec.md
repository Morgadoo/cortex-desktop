# performance/list-refresh Specification

## Purpose

Keep Activity and Projects responsive during live updates without disrupting interaction.

## Requirements

### Requirement: Incremental list refresh
Activity and Projects SHALL retain unchanged row nodes, update changed content and actions, and preserve focus on surviving controls while following the current model order.

#### Scenario: An activity changes groups
- **WHEN** a running item finishes
- **THEN** it appears once in its destination group, counts and empty states reflect the move, and unrelated rows keep their nodes and working controls

#### Scenario: A project moves
- **WHEN** a project receives new activity during a filtered or sorted view
- **THEN** the visible order and counts reflect the update and remaining unchanged projects keep their buttons and keyboard behavior

#### Scenario: Time advances
- **WHEN** a refresh changes a relative time label
- **THEN** the label updates and rows with unchanged display and actions retain their nodes
