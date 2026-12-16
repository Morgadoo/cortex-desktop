# Spec Delta: settings/schema

## Purpose

The settings schema now carries the basic and advanced sections, and the levels it declares are applied by the dialog.

## MODIFIED Requirements

### Requirement: The settings dialog is built from the schema
The settings dialog SHALL build its section navigation, its search index and the order of each section's cards from the schema, and SHALL draw every setting of the schema through one drawing function per setting, so that a setting without one is a type error.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings with "Show advanced options" off
- **THEN** the navigation lists Profile, Appearance, Model and Privacy & permissions, without a group heading

#### Scenario: Opening Settings with advanced options
- **WHEN** the user opens Settings with "Show advanced options" on
- **THEN** the navigation also lists Tools and access, Search and documents, Agents and automation, Connections, Shortcuts and keyboard, Updates and Developer under "Advanced"

#### Scenario: Searching for a setting
- **WHEN** the user types a word from a setting's label or keywords in the settings search
- **THEN** that setting is listed with its section, and choosing it opens that section and highlights the setting

#### Scenario: Every setting can be found
- **WHEN** the search is given any setting's label, or any one of its keywords
- **THEN** the search lists that setting

## REMOVED Requirements

### Requirement: Levels are declared for the basic and advanced split
**Reason**: The levels are now applied by the dialog, so the scenario "Declared but not applied" no longer holds.
**Migration**: Replaced by "Levels split the dialog into basic and advanced" below.

## ADDED Requirements

### Requirement: Levels split the dialog into basic and advanced
Each setting's level and section SHALL follow the classification of report 04 (§1.5 and §3.5) as applied in this change's design, the basic level SHALL hold exactly the four basic sections and fifteen settings, and the dialog SHALL show advanced settings only with "Show advanced options" on, or when the user asks for one section's advanced settings or opens one from the search.

#### Scenario: Applied by the dialog
- **WHEN** "Show advanced options" is off and the user opens a basic section that holds advanced settings
- **THEN** the section shows only its basic settings, followed by "Show advanced options for this section"

#### Scenario: A change to the split
- **WHEN** a setting's level or section changes in the schema
- **THEN** the schema's count tests fail until they are updated, so the change is deliberate
