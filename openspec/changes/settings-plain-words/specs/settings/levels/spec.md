## REMOVED Requirements

### Requirement: The basic level shows six short sections
**Reason**: Updates joins them, because people look for the version in Settings.
**Migration**: None. "The basic level shows seven short sections" replaces this.

## ADDED Requirements

### Requirement: The basic level shows seven short sections
With "Show advanced options" off, the settings dialog SHALL list only Profile, Chat, Appearance, Model, Voice, Privacy & permissions and Updates, and SHALL show in them only the settings the schema declares basic. Chat SHALL hold the switches about chats. Voice SHALL hold dictation and reading aloud. Model SHALL show what was spent this month. Updates SHALL show the version, "Check now" and the automatic check.

#### Scenario: Which version is this
- **WHEN** the user opens Settings → Updates with the switch off
- **THEN** the version is shown with "Check now", and nothing is contacted until it is pressed

#### Scenario: A month without a known cost
- **WHEN** every chat of the month used models on this computer, or models without a known price
- **THEN** "Spent this month" says that there is no known cost, and not "$0.00"

#### Scenario: Counting the basic settings
- **WHEN** a section or a setting becomes basic or stops being basic
- **THEN** the schema's tests fail until the list in them is changed too

### Requirement: The advanced line says what is behind it
In a basic section, "Show advanced options for this section" SHALL name the settings it shows, from the schema. Permissions, including the terminal, computer use and the tools always allowed, SHALL be in Privacy & permissions.

#### Scenario: Looking for encryption
- **WHEN** the user opens Privacy & permissions with the switch off
- **THEN** the line names "Encrypt data", "Shared links", "Allowed in chats", "Terminal" and "Computer use", among others

### Requirement: Settings for specialists are folded
A setting the schema marks for specialists SHALL be drawn in a closed group, "For specialists", at the end of its section, and only where advanced settings show. The search and links SHALL open the group at the setting.

#### Scenario: Reading a section with advanced options on
- **WHEN** the user opens Model with "Show advanced options" on
- **THEN** the model for quick decisions is not in view until "For specialists" is opened

#### Scenario: Finding one by its old name
- **WHEN** the user searches Settings for "Decisor" and chooses the result
- **THEN** its section opens with the group open, at that setting

### Requirement: Setting up commands takes one switch
"Set up" on the connection Commands SHALL open a small dialog with the switch that allows them, one sentence on what it means, and the folders they run in, with "Add folder", because commands need one. It SHALL show no other setting.

#### Scenario: From Connections
- **WHEN** the user presses "Set up" on Commands, turns the switch on and shares a folder
- **THEN** closing the dialog shows Commands as ready, and no other setting was shown
