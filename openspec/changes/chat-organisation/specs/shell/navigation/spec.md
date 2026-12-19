# Spec Delta

## MODIFIED Requirements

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
