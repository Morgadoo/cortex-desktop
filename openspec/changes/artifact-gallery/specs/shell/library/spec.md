# Spec Delta: shell/library

## MODIFIED Requirements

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

## REMOVED Requirements

### Requirement: Simple mode shows the essentials
**Reason**: Artifacts replaces Resources and Apps and is shown in simple mode always, so the scenario "A new user" (whose tabs left both out) no longer holds.
**Migration**: Replaced by "Simple mode shows the essentials and Artifacts" below, which keeps the scenario "Asking for skills in simple mode".

### Requirement: The Artefactos slot holds Resources and Apps
**Reason**: The Artefactos gallery (R2.12) now fills the slot: Resources and Apps are no longer tabs, so the scenario "Reaching Apps" no longer holds.
**Migration**: Replaced by "Artifacts is one tab of the Library" below; apps are listed in the gallery with the type App.

## ADDED Requirements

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
