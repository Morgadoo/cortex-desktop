# Spec Delta: settings/schema

## Purpose

The settings schema no longer has a Connections section: connections are set up in Ligações.

## MODIFIED Requirements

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
