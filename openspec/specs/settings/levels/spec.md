# settings/levels Specification

## Purpose

Defines the basic and advanced levels of the settings dialog: what the basic level shows, the "Show advanced options" switch, showing one section's advanced settings, and how the search treats advanced settings.

## Requirements

### Requirement: The basic level shows four sections and about fifteen settings
With "Show advanced options" off, the settings dialog SHALL list only the sections Profile, Appearance, Model and Privacy & permissions, and SHALL show in them only the settings the schema declares basic, which together with the switch SHALL be fifteen settings. Speech to text and text to speech SHALL be basic settings of Model.

#### Scenario: Opening Settings on a new install
- **WHEN** the user opens Settings with nothing stored
- **THEN** the navigation lists Profile, Appearance, Model and Privacy & permissions, and "Show advanced options" is off at the foot of the navigation

#### Scenario: Counting the basic settings
- **WHEN** the schema's tests count the settings shown with the switch off
- **THEN** there are four sections and fifteen settings, and a change to either count fails the tests

#### Scenario: Voice in Model
- **WHEN** the user opens Model with the switch off
- **THEN** speech to text and text to speech are shown there

### Requirement: The switch shows the advanced level
The dialog SHALL have a "Show advanced options" switch at the foot of its navigation, stored as the existing local preference, off by default. With it on, the dialog SHALL list the advanced sections under their group headings and show each basic section's advanced settings after its basic ones, so that every setting in the schema is reachable from the navigation.

#### Scenario: Turning the switch on
- **WHEN** the user turns "Show advanced options" on
- **THEN** the advanced sections appear in the navigation, the open section shows its advanced settings, and the choice is kept the next time Settings opens

#### Scenario: Every setting reachable
- **WHEN** the switch is on
- **THEN** every setting in the schema belongs to a section the navigation lists and is drawn in that section

#### Scenario: Turning the switch off in an advanced section
- **WHEN** the user turns the switch off while an advanced section is open
- **THEN** Profile opens and the advanced sections leave the navigation

### Requirement: A section's advanced settings can be shown without the switch
With the switch off, a basic section that has advanced settings SHALL end with "Show advanced options for this section", which shows them for that visit without changing the switch, together with an offer to always show advanced options.

#### Scenario: Showing one section's advanced settings
- **WHEN** the switch is off and the user chooses "Show advanced options for this section" in Privacy & permissions
- **THEN** that section's advanced settings appear under an "Advanced" heading with "Always show advanced options", and the switch stays off

### Requirement: The search finds settings at every level
The settings search SHALL find advanced settings whatever the switch, SHALL match a setting's label and keywords both in English and in the interface language, SHALL mark a hit as advanced while the switch is off, and choosing an advanced hit SHALL open it with its section's advanced settings shown, without turning the switch on.

#### Scenario: Searching for an advanced setting in Basic
- **WHEN** the switch is off and the user searches for "vault"
- **THEN** Vault is listed, marked "Advanced", and choosing it opens Agents and automation at the Vault card, offering "Always show advanced options", with the switch still off

#### Scenario: Searching for the switch
- **WHEN** the user searches for "advanced"
- **THEN** "Show advanced options" is listed, and choosing it highlights the switch at the foot of the navigation

#### Scenario: Searching in the interface language
- **WHEN** the interface is in Portuguese and the user searches for "programador"
- **THEN** "Sou programador" is listed, marked "Advanced"

### Requirement: Compact settings navigation and provider setup
Settings SHALL use aligned full-width navigation rows, keep advanced controls reachable and initially show local and OpenAI-compatible options with third-party providers collapsed together.

#### Scenario: Choosing a service
- **WHEN** the user opens Model
- **THEN** Ollama, llama.cpp and OpenAI-compatible setup are visible and expanding one group reveals the other services

### Requirement: Explicit model discovery
The user SHALL be able to fetch IDs from their compatible endpoint subject to Private mode, select several IDs and save them alongside manual entries.

#### Scenario: Selecting a subset
- **WHEN** a user checks two of three new IDs and saves
- **THEN** only the two checked IDs are added and existing entries are retained without duplication

#### Scenario: Unavailable endpoint
- **WHEN** discovery fails
- **THEN** the form retains the user's edits and offers manual entry

### Requirement: Compact local downloads
The built-in list SHALL offer recommendations first, searchable collapsible categories and accessible ring progress for Whisper.

#### Scenario: Finding a speech model
- **WHEN** the user searches for Whisper and starts a download
- **THEN** matching models are visible and the ring reports progress without requiring motion
