# settings/schema Specification

## Purpose

Defines the settings schema: one declaration, in Rust, of the settings dialog's sections and of every setting the settings search finds, exported to the window, from which the dialog's navigation and search index are built.

## Requirements

### Requirement: Every setting is declared once in a schema
The app SHALL declare the settings dialog's sections and its searchable settings in a single schema defined in Rust, where each setting has a unique id, a section, a level (basic or advanced), a label, a type with its default value where it has a single one, and search keywords.

#### Scenario: A setting without a level or a section
- **WHEN** a setting is added to the schema without a level, or with a section the schema does not define
- **THEN** the build or the schema's tests fail

#### Scenario: Two settings with the same id
- **WHEN** two settings in the schema share an id
- **THEN** the schema's tests fail

#### Scenario: A default that disagrees with the code
- **WHEN** the schema declares a default for a setting that differs from the value the app uses when nothing is stored
- **THEN** the schema's tests fail

### Requirement: The window's copy of the schema is generated from Rust
The window SHALL read the schema only from a TypeScript copy generated from the Rust declaration, and the repository's type check SHALL fail when that copy differs from the Rust declaration.

#### Scenario: The Rust schema changes
- **WHEN** a setting is added or changed in Rust and the TypeScript copy is not regenerated
- **THEN** `scripts/generate-types.sh --check` fails

### Requirement: The settings dialog is built from the schema
The settings dialog SHALL build its section navigation, its search index and the order of each section's cards from the schema, and SHALL draw every setting of the schema through one drawing function per setting, so that a setting without one is a type error. No section or setting of the schema SHALL configure a connection; those live in Ligações.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings with "Show advanced options" off
- **THEN** the navigation lists Profile, Appearance, Model and Privacy & permissions, without a group heading

#### Scenario: Opening Settings with advanced options
- **WHEN** the user opens Settings with "Show advanced options" on
- **THEN** the navigation also lists Tools and access, Search and documents, Agents and automation, Shortcuts and keyboard, Updates and Developer under "Advanced", and no Connections section

#### Scenario: Searching for a setting
- **WHEN** the user types a word from a setting's label or keywords in the settings search
- **THEN** that setting is listed with its section, and choosing it opens that section and highlights the setting

#### Scenario: Every setting can be found
- **WHEN** the search is given any setting's label, or any one of its keywords
- **THEN** the search lists that setting

### Requirement: Levels split the dialog into basic and advanced
Each setting's level and section SHALL follow the classification of report 04 (§1.5 and §3.5) as applied in this change's design, the basic level SHALL hold exactly the four basic sections and fifteen settings, and the dialog SHALL show advanced settings only with "Show advanced options" on, or when the user asks for one section's advanced settings or opens one from the search.

#### Scenario: Applied by the dialog
- **WHEN** "Show advanced options" is off and the user opens a basic section that holds advanced settings
- **THEN** the section shows only its basic settings, followed by "Show advanced options for this section"

#### Scenario: A change to the split
- **WHEN** a setting's level or section changes in the schema
- **THEN** the schema's count tests fail until they are updated, so the change is deliberate

### Requirement: Deleted chats are recoverable in simple mode
"Recently deleted" SHALL be a basic setting in Privacy and permissions, where the delete dialog sends people. Emptying it SHALL ask first. Deleting a chat or a project SHALL show a toast with "Undo" for about 8 seconds: a chat is restored from the bin; a project, which has no bin, SHALL only be deleted when the toast ends.

#### Scenario: Undo a deleted chat
- **WHEN** the person deletes a chat and presses "Anular" within 8 seconds
- **THEN** the chat is back in the sidebar

#### Scenario: Undo a deleted project
- **WHEN** the person deletes a project and presses "Anular"
- **THEN** the project is back and nothing of it was removed

#### Scenario: Recently deleted in simple mode
- **WHEN** advanced options are off and the person opens Privacy and permissions
- **THEN** "Recently deleted" is there
