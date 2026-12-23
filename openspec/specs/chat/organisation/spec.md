# chat/organisation Specification

## Purpose

Help people retrieve a conversation after assigning a project or changing a personal group.

## Requirements

### Requirement: Project assignment preserves a route through Chat
The full Chats page SHALL show the project name on assigned rows and cards and intersect project (All by default, one project, or No project), group, search and status filters. Assignment SHALL change the existing conversation's project, explain the destination's sharing policy before confirmation and preserve group, tags, pin and unread state. Clearing the project SHALL keep the conversation.

#### Scenario: An unread chat moves
- **WHEN** a pinned unread chat moves from no project to Garden
- **THEN** it appears once under All and under Garden with its badge, remains findable under Pinned and Unread and opens the same history from Garden

#### Scenario: Outside the current filter
- **WHEN** the person moves the last match out of Garden while filtering by Garden
- **THEN** feedback names the destination and offers to show the moved chat and undo the assignment

### Requirement: A personal group is independent of knowledge
People SHALL be able to create, rename, recolour and remove named groups, assign at most one per chat by dragging a row or card or using its keyboard menu, and return a chat to Ungrouped. Membership SHALL persist locally without changing project context, sharing or tags. Colour SHALL always accompany a text label.

#### Scenario: Equivalent moves
- **WHEN** the person drags a card from Reading to Later, restarts and chooses Ungrouped by keyboard in list view
- **THEN** the chat first belongs only to Later and then to neither group, in the same project

#### Scenario: Removing a group
- **WHEN** the person confirms removal of a populated group
- **THEN** its chats become ungrouped and retain their history

#### Scenario: Failed save
- **WHEN** saving a drop fails
- **THEN** the original membership remains visible and the error is announced

### Requirement: Visible reply information
Chat SHALL show recorded cost and model, a price explanation accessible without hover, localised percentages and a single next task.

#### Scenario: Recover a limited turn
- **WHEN** a resumable turn reaches its limit
- **THEN** the user sees one clear action to continue it
