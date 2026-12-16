# Spec Delta: settings/schema

## Purpose

Defines the settings schema: one declaration, in Rust, of the settings dialog's sections and of every setting the settings search finds, exported to the window, from which the dialog's navigation and search index are built.

## ADDED Requirements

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
The settings dialog SHALL build its section navigation and its search index from the schema, and SHALL show the same sections, in the same groups and order, and find the same settings in the same order as before the schema existed.

#### Scenario: Opening Settings
- **WHEN** the user opens Settings
- **THEN** the navigation lists Profile, Providers & models and Audio under "General settings", and Permissions, General and Appearance under "App settings", as before

#### Scenario: Searching for a setting
- **WHEN** the user types a word from a setting's label or keywords in the settings search
- **THEN** that setting is listed with its section, and choosing it opens that section and highlights the setting

#### Scenario: Every setting can be found
- **WHEN** the search is given any setting's label, or any one of its keywords
- **THEN** the search lists that setting

### Requirement: Levels are declared for the basic and advanced split
Each setting's level SHALL follow the classification of report 04 (§1.5 and §3.5), so that the basic level holds about fifteen settings, and declaring the levels SHALL NOT change what the dialog shows.

#### Scenario: Declared but not applied
- **WHEN** "Mostrar opções avançadas" is off and the user opens a section that holds advanced settings
- **THEN** the section shows the same cards as before the schema existed
