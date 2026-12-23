## MODIFIED Requirements

### Requirement: The settings dialog is built from the schema
The settings dialog SHALL build its section navigation, its search index and the order of each section's cards from the schema, and SHALL draw every setting of the schema through one drawing function per setting, so that a setting without one is a type error. No section or setting of the schema SHALL configure a connection; those live in Ligações.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings with "Show advanced options" off
- **THEN** the navigation lists Profile, Chat, Appearance, Model, Voice and Privacy & permissions, without a group heading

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
Each setting SHALL have a level and a section. The basic level SHALL hold what most people use, a few one-sentence choices for each section, and the schema's tests SHALL name exactly those settings. The dialog SHALL show advanced settings only with "Show advanced options" on, or when the user asks for one section's advanced settings or opens one from the search.

#### Scenario: Applied by the dialog
- **WHEN** "Show advanced options" is off and the user opens a basic section that holds advanced settings
- **THEN** the section shows only its basic settings, followed by "Show advanced options for this section"

#### Scenario: A change to the split
- **WHEN** a setting's level or section changes in the schema
- **THEN** the schema's count tests fail until they are updated, so the change is deliberate
