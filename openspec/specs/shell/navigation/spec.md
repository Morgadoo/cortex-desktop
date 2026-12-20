# shell/navigation Specification

## Purpose

Defines the sidebar's navigation by pillars: which entries it shows and when, what each pillar shows, how the selected pillar follows what is on screen, where the former "Context" items live, and how the navigation answers the keyboard.

## Requirements

### Requirement: The sidebar shows pillars and hubs, not modes
The sidebar SHALL show a fixed navigation: New Chat, then the pillars Chat, Projects, Code and Agents in that order, and at its bottom Library, Connections and Settings. The navigation SHALL NOT change with the pillar in use, and the sidebar SHALL NOT offer Work/Code/Agents tabs, a "Context" submenu or "Apps" as a navigation entry.

#### Scenario: Fresh install
- **WHEN** a new profile opens the app with advanced options off, "I'm a programmer" off and no Code session
- **THEN** the sidebar shows New Chat, Chat, Projects and Agents, and at its bottom Library, Connections and Settings, and no Code entry

#### Scenario: Switching pillars keeps the navigation
- **WHEN** the user goes from Chat to Agents
- **THEN** the same navigation entries stay in place and only the list under them changes

### Requirement: The Code entry shows under one condition
The sidebar SHALL show the Code entry in exactly the three ways of the canonical vision: advanced options are on, or "I'm a programmer" is on (set in the welcome or in Settings → Profile), or a repository has been opened, meaning at least one Code session (a chat with a working folder, archived or not) exists. It SHALL also show while Code is the pillar in use. The Code pillar SHALL work whether or not its entry is shown.

#### Scenario: Advanced options on
- **WHEN** the user turns on "Show advanced options"
- **THEN** the Code entry appears between Projects and Agents

#### Scenario: A programmer
- **WHEN** the user turned on "I'm a programmer" in the welcome
- **THEN** the Code entry is shown

#### Scenario: A Code session exists
- **WHEN** a chat with a working folder exists, with advanced options and "I'm a programmer" off
- **THEN** the Code entry is shown

#### Scenario: Reaching Code with its entry hidden
- **WHEN** the entry is hidden and the user presses the Code shortcut
- **THEN** the Code home opens and the Code entry shows, selected, while it is in use

#### Scenario: A programmer from Settings
- **WHEN** the user, with advanced options off and no Code session, turns on "I'm a programmer" in Settings → Profile
- **THEN** the Code entry appears at once, and turning the switch off again hides it

#### Scenario: Only archived Code sessions
- **WHEN** every Code session is archived, with advanced options and "I'm a programmer" off
- **THEN** the Code entry is still shown

#### Scenario: None of the three
- **WHEN** advanced options and "I'm a programmer" are off, no Code session exists and another pillar is in use
- **THEN** the Code entry is not shown

### Requirement: Each pillar shows its own list
Each pillar SHALL open its page and sidebar list. Chat opens a new chat and lists unarchived chats outside agents and Code with project badges and a filter for All (default), one project or No project. Projects opens the project list and shows projects with their chats. Code opens a new Code session and lists tasks by repository then sessions without tasks (`code/tasks`). Agents opens the agents page and lists agents with latest runs and Scheduled.

#### Scenario: Chat
- **WHEN** a person chooses Chat after assigning an ordinary chat to Garden
- **THEN** the chat remains listed with Garden next to its title and filtering by No project excludes it even if pinned

#### Scenario: Projects
- **WHEN** the user chooses Projects
- **THEN** a page lists the projects with a "New project" action, and the sidebar lists the projects with their chats

#### Scenario: Agents
- **WHEN** the user chooses Agents
- **THEN** the agents page opens, and the sidebar lists the agents with their latest runs and an entry to Scheduled

#### Scenario: Code
- **WHEN** the user chooses Code with one repository holding two tasks, and one Code session with no task
- **THEN** the Code home opens, and the sidebar lists the repository with its two tasks and their badges, and the session under "No repository"

### Requirement: The pillar follows what is on screen
Opening a chat, a new chat, an agent or a page that belongs to a pillar SHALL select that pillar: a chat with a working folder belongs to Code, an agent's chat to Agents, a project's chat to Projects, any other chat to Chat. Pages outside the pillars (Library's pages, Connections) SHALL keep the pillar and list the user came from.

#### Scenario: Opening a Code chat from search
- **WHEN** the user is in Chat and opens a Code session from Ctrl+K
- **THEN** the sidebar selects Code and lists the Code sessions

#### Scenario: Opening Connections
- **WHEN** the user is in Projects and opens Connections
- **THEN** the sidebar keeps listing the projects and marks Connections as the current place

### Requirement: The navigation works from the keyboard
↑ and ↓ SHALL move the focus between the navigation's entries (Home and End to the first and last), the entry of the current place SHALL be marked as current for assistive technology, and Ctrl+Shift+1 to 4 (Cmd on macOS, rebindable) SHALL open Chat, Projects, Code and Agents. The command palette (Ctrl+K) SHALL offer as actions exactly the pillars the sidebar shows, and a switch for advanced options.

#### Scenario: Arrow keys
- **WHEN** the focus is on Chat and the user presses ↓ twice
- **THEN** the focus is on the entry two below Chat

#### Scenario: Shortcut
- **WHEN** the user presses Ctrl+Shift+4
- **THEN** the Agents pillar opens

#### Scenario: Ctrl+K on a fresh install
- **WHEN** the Code entry is hidden and the user opens Ctrl+K
- **THEN** the actions offer Chat, Projects and Agents and no Code action

#### Scenario: Ctrl+K with Code shown
- **WHEN** the Code entry is shown and the user opens Ctrl+K
- **THEN** the actions offer Chat, Projects, Code and Agents

### Requirement: Library opens one page
The Library entry SHALL open the Library page (capability `shell/library`), and Library SHALL be marked as the current place on any of its tabs, keeping the pillar and list the user came from.

#### Scenario: Reaching Skills
- **WHEN** the user chooses Library and then the Skills tab
- **THEN** the Skills tab of the Library page opens with Library marked as the current place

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
