# Spec Delta: shell/navigation

## MODIFIED Requirements

### Requirement: Each pillar shows its own list
Choosing a pillar SHALL open its page and show its list under the navigation: Chat opens a new chat and lists the chats outside projects, agents and Code; Projects opens the list of projects and lists the projects with their chats; Code opens a new Code session and lists the code tasks grouped by repository, then the Code sessions that belong to no task (capability `code/tasks`); Agents opens the agents page and lists the agents with their latest runs and Scheduled.

#### Scenario: Projects
- **WHEN** the user chooses Projects
- **THEN** a page lists the projects with a "New project" action, and the sidebar lists the projects with their chats

#### Scenario: Agents
- **WHEN** the user chooses Agents
- **THEN** the agents page opens, and the sidebar lists the agents with their latest runs and an entry to Scheduled

#### Scenario: Code
- **WHEN** the user chooses Code with one repository holding two tasks, and one Code session with no task
- **THEN** the Code home opens, and the sidebar lists the repository with its two tasks and their badges, and the session under "No repository"
