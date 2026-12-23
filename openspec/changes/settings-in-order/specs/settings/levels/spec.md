## REMOVED Requirements

### Requirement: The basic level shows four sections and about fifteen settings
**Reason**: Voice had grown to almost four screens inside Model, and Chat had one switch.
**Migration**: None. Every setting stays, found by its old words; "The basic level shows six short sections" replaces this.

## ADDED Requirements

### Requirement: The basic level shows six short sections
With "Show advanced options" off, the settings dialog SHALL list only Profile, Chat, Appearance, Model, Voice and Privacy & permissions, and SHALL show in them only the settings the schema declares basic. Chat SHALL hold the switches about chats. Voice SHALL hold dictation and reading aloud, with the other voice settings and dictation in other apps as its advanced ones.

#### Scenario: Opening Settings on a new install
- **WHEN** the user opens Settings with nothing stored
- **THEN** the navigation lists the six sections, and "Show advanced options" is off at the foot of the navigation

#### Scenario: Counting the basic settings
- **WHEN** a section or a setting becomes basic or stops being basic
- **THEN** the schema's tests fail until the list in them is changed too

#### Scenario: Voice
- **WHEN** the user opens Voice with the switch off
- **THEN** dictation and reading aloud are shown, each with its own Save, and the language for dictation is chosen by name

### Requirement: Rearranging settings loses none
A setting that is moved, joined with another or renamed SHALL stay in the dialog, SHALL NOT go from basic to advanced, and SHALL be found by the name and words it had, in English and Portuguese, as well as by its new ones.

#### Scenario: Searching for the old name
- **WHEN** the user searches Settings for "Speech to text", the old name of Dictation
- **THEN** Dictation is listed, and choosing it opens Voice there

#### Scenario: A setting dropped by mistake
- **WHEN** a setting of the kept list is missing from the schema, or no longer found by one of its old words
- **THEN** the interface's tests fail

### Requirement: A link opens a setting wherever it is
A link to a setting from a notice, the welcome, the message box, the command palette or Connections SHALL open the section the setting is in, at that setting, with its section's advanced settings shown when it is advanced.

#### Scenario: Dictation without a microphone
- **WHEN** dictation hears nothing and the user chooses "Choose a microphone"
- **THEN** Settings opens in Voice, at Dictation

## MODIFIED Requirements

### Requirement: Compact local downloads
Settings → Model SHALL offer local models in one list: the models of Fast, Balanced and Smart first, then every other model, searchable, in collapsible categories that start folded. Downloads SHALL report accessible ring progress and can be cancelled. In simple mode the models for document search, reranking and the Decisor SHALL sit together in one folded category.

#### Scenario: Finding a speech model
- **WHEN** the user searches for Whisper and starts a download
- **THEN** matching models are visible and the ring reports progress without requiring motion

#### Scenario: The same model once
- **WHEN** a model is the one a profile uses
- **THEN** it is listed with that profile and not again among the others, with one size and one verdict
