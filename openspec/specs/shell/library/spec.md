# shell/library Specification

## Purpose

Defines the Biblioteca (Library) page: the one place for knowledge outside a project. It lists every kind of knowledge with counts, searches across them, says how to add each kind, shows the essentials in simple mode and everything in advanced mode, reserves a Sources tab for the Hub and a slot for the Artefactos gallery, and is the only way into knowledge.

## Requirements

### Requirement: The Library gathers every kind of knowledge on one page
The Library SHALL be one page with an "All" tab and one tab per kind: Memories, Pages, File libraries, Instructions, Skills and Workflows, then Artifacts (the Artefactos gallery, capability `artifacts/gallery`), then Sources. Each tab SHALL show its count, and each kind's tab SHALL show that kind's items with the actions to add, edit and remove them.

#### Scenario: Opening the Library
- **WHEN** the user chooses Library in the sidebar
- **THEN** the Library page opens at All, showing one card per kind with its count

#### Scenario: Opening a kind
- **WHEN** the user chooses the Memories tab
- **THEN** the facts the assistant keeps are listed with their filters, the field to add one and the knowledge switches, inside the Library page

#### Scenario: Instructions
- **WHEN** the user chooses the Instructions tab
- **THEN** their name, tone and additional instructions are shown, with "Edit instructions" opening the instructions dialog

### Requirement: Each kind says how to add one when empty
A kind with no items SHALL show, on its card in All and on its tab, what it holds and how to add one, with a button that starts adding one where the app can (a new page, a fact, a library, instructions, a skill, a workflow); for Artifacts it SHALL say to ask for one in a chat.

#### Scenario: No knowledge pages
- **WHEN** the user has no knowledge pages and opens All
- **THEN** the Pages card says pages hold longer context and offers "New page"

### Requirement: Search finds items across kinds
The Library's search box SHALL list, from any tab, the items of every shown kind whose title or text holds every word of the query, ignoring case and accents, grouped by kind in tab order with a count per kind; choosing a result SHALL open its kind's tab. With no match it SHALL say that nothing in the Library matches.

#### Scenario: One word in several kinds
- **WHEN** the user types "porto" and has a fact "I live in Porto" and a knowledge page titled "Porto trip"
- **THEN** the results show the fact under Memories and the page under Pages

#### Scenario: No match
- **WHEN** the query matches nothing
- **THEN** the page says that nothing in the Library matches

### Requirement: Sources is reserved for the Hub
The Library SHALL reserve a Sources tab for the Hub (report 10): with advanced options on it SHALL show it last, disabled and marked "Coming soon", and it SHALL hold no items and never appear in search results.

#### Scenario: Sources in advanced mode
- **WHEN** advanced options are on and the user tries to choose Sources
- **THEN** the tab is marked "Coming soon" and nothing opens

### Requirement: Knowledge is reached only through the Library or a project
Every way into knowledge outside a project (the sidebar, the composer's + menu, a chat's knowledge pill, search results, the command palette) SHALL open the Library at the matching tab, and no other page or dialog SHALL show memories, knowledge pages, file libraries, instructions, skills or workflows outside a project.

#### Scenario: From the + menu
- **WHEN** the user chooses "Manage libraries" in the composer's + menu
- **THEN** the Library opens at the File libraries tab, with Library marked as the current place in the sidebar

#### Scenario: From the command palette
- **WHEN** the user runs "Workflows" from Ctrl+K
- **THEN** the Library opens at the Workflows tab

### Requirement: Simple mode shows the essentials and Artifacts
With advanced options off, the Library SHALL show All, Memories, Pages, File libraries, Instructions and Artifacts, and SHALL show Skills or Workflows only when the user has at least one of that kind or that tab is the one opened. With advanced options on it SHALL show every tab.

#### Scenario: A new user
- **WHEN** advanced options are off and the user has no skills or workflows
- **THEN** the tabs are All, Memories, Pages, File libraries, Instructions and Artifacts

#### Scenario: Asking for skills in simple mode
- **WHEN** advanced options are off, the user has no skills, and chooses "New skill" in the + menu
- **THEN** the Library opens at the Skills tab, which shows while it is open

### Requirement: Artifacts is one tab of the Library
The Library SHALL have one Artifacts tab, drawn after the kinds of knowledge and before Sources, holding the Artefactos gallery (capability `artifacts/gallery`), which replaces the former Resources and Apps tabs; no other page SHALL list artifacts outside a chat. It SHALL be reached through the Library's one way in: its tab, its card in All, and "Artifacts" in the command palette.

#### Scenario: Reaching apps
- **WHEN** the user has an app the assistant built and chooses the Artifacts tab
- **THEN** the app is listed in the gallery with the type App, inside the Library page

#### Scenario: From the command palette
- **WHEN** the user runs "Artifacts" from Ctrl+K
- **THEN** the Library opens at the Artifacts tab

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

### Requirement: The Library lists memories first and groups its tabs
The Library's tabs SHALL come in groups, each after a thin separator: about you (Memories, Instructions, Pages), files (File libraries), abilities (Skills, Workflows) and made in chats (Artifacts, Sources). The Memories tab SHALL list the memories before the knowledge switches.

#### Scenario: The tab order
- **WHEN** the user opens the Library with advanced options on
- **THEN** the tabs read All, Memories, Instructions, Pages | File libraries | Skills, Workflows | Artifacts, Sources

#### Scenario: Memories first
- **WHEN** the user opens the Memories tab
- **THEN** the field to add a memory and the list come before the switches
