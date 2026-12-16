# Spec Delta: shell/navigation

## MODIFIED Requirements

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
