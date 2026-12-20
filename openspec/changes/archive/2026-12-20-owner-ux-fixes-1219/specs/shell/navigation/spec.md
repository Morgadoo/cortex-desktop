## ADDED Requirements

### Requirement: Sidebar moves
The sidebar SHALL remember drag order within chats, pinned items and projects, and accept chats dropped onto projects.

#### Scenario: Move a chat across pillars
- **WHEN** a chat is dragged onto a project
- **THEN** it belongs to that project after refresh

### Requirement: Navigation button order
The sidebar SHALL allow dragging and Alt+Up/Down within the pillars and within the footer, in expanded and collapsed layouts. It SHALL keep New Chat fixed and remember both orders on this device.

#### Scenario: Drag a pillar
- **WHEN** Projetos is dropped above Chat
- **THEN** Projetos precedes Chat immediately and after restart, without changing the footer

#### Scenario: Move a focused button
- **WHEN** the person presses Alt+Up on Definições
- **THEN** it moves up one place within the footer and retains focus, stopping at the group boundary

#### Scenario: Restore defaults
- **WHEN** the person chooses Repor ordem from either navigation context menu
- **THEN** both groups return to their default order without changing chat or project order
