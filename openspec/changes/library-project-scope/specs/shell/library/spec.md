# Spec Delta: shell/library

## ADDED Requirements

### Requirement: The Library can show one project's knowledge
The Library SHALL offer a scope control, "Everything" or one project picked from the user's projects, drawn when the user has at least one project. With a project picked, Memories, File libraries, Instructions and Artifacts SHALL show only that project's items, and the counts and the search SHALL count and find only those. "Everything" SHALL show what the Library shows with no scope.

#### Scenario: Memories of one project
- **WHEN** the user has a fact scoped to the project "Lisbon trip" and a fact that applies everywhere, picks "Lisbon trip" and opens Memories
- **THEN** only the fact of "Lisbon trip" is listed, and a fact added there applies only in that project

#### Scenario: The project's files and instructions
- **WHEN** the scope is "Lisbon trip" and the user opens File libraries, then Instructions
- **THEN** File libraries shows only the project's library (or says the project has no files yet and offers to add them on the project page), and Instructions shows the project's instructions with a way to edit them on the project page

#### Scenario: Everything
- **WHEN** the user chooses "Everything"
- **THEN** every fact, page, library, skill, workflow and artifact is shown again, with the counts of everything

#### Scenario: Making an artifact in a project scope
- **WHEN** the scope is "Lisbon trip" and the user makes an artifact from the Artifacts tab's Create row (a new chat, a template or an imported file)
- **THEN** the chat starts in "Lisbon trip", or the artifact belongs to "Lisbon trip", and it is listed in that scope

### Requirement: A kind with no project scope says so
In a project scope, each kind that cannot belong to a project (Pages, Skills, Workflows) SHALL say so in a sentence on its tab and on its card in All, with a way to show everything, rather than be hidden.

#### Scenario: A kind with no project scope
- **WHEN** the scope is a project and the user opens Pages
- **THEN** the tab says pages are not kept per project and offers "Show everything"

### Requirement: The Library remembers its scope
The Library SHALL remember the last scope the user chose on this device and open at it, from any way in; a remembered project that no longer exists SHALL read as "Everything". Back and Forward SHALL walk scope changes as they walk tabs.

#### Scenario: Reopening the Library
- **WHEN** the user picks "Lisbon trip", goes to a chat, and opens the Library from the sidebar
- **THEN** the Library opens scoped to "Lisbon trip"

#### Scenario: The project is deleted
- **WHEN** the remembered project is deleted and the user opens the Library
- **THEN** the Library opens at "Everything"

### Requirement: A project page opens the Library in its scope
The project page SHALL offer "View in Library", which opens the Library scoped to that project and makes it the remembered scope.

#### Scenario: From the project page
- **WHEN** the user is on the page of "Lisbon trip" and chooses "View in Library"
- **THEN** the Library opens at All, scoped to "Lisbon trip", with the project's counts
