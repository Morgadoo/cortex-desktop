# settings/general Specification

## Purpose

The General settings for quick ask, times and following an answer: one field instead of a switch and a field, and fixed behaviour where a switch added nothing most people need.

## Requirements

### Requirement: An empty quick ask shortcut turns quick ask off

The quick ask shortcut SHALL be one field. A shortcut in the field SHALL open quick ask from anywhere; an empty field SHALL turn quick ask off. There SHALL be no separate switch.

#### Scenario: Emptying the field turns quick ask off

- **WHEN** the user clears the "Quick ask shortcut" field
- **THEN** the setting saves without an error and the global shortcut is no longer registered

#### Scenario: A shortcut turns it back on

- **WHEN** the user types `Ctrl+Alt+Space` in the empty field
- **THEN** that shortcut opens quick ask

#### Scenario: An invalid shortcut is refused

- **WHEN** the user types a value that is not a shortcut
- **THEN** the app says the shortcut is invalid and keeps the previous one

### Requirement: Times follow the interface language

Times on messages, tasks and the calendar SHALL use the 12- or 24-hour convention of the interface language. There SHALL be no clock setting.

#### Scenario: Portuguese shows 24-hour times

- **WHEN** the interface is in Portuguese and a message was sent at 14:30
- **THEN** its time reads 14:30

### Requirement: The page follows an answer only from the bottom

While an answer streams, the page SHALL keep the newest text in view when the reader is at the bottom, and SHALL stay where the reader scrolled otherwise. There SHALL be no setting for it.

#### Scenario: Reading earlier text

- **WHEN** the reader scrolls up while an answer streams
- **THEN** the page stays where they put it

#### Scenario: At the bottom

- **WHEN** the reader is at the bottom while an answer streams
- **THEN** the newest text stays in view

### Requirement: There is no switch for the settings shortcut

The shortcut that opens settings SHALL be set only in "Keyboard shortcuts", like every other shortcut.

#### Scenario: General has no settings shortcut switch

- **WHEN** the user opens Settings → General
- **THEN** there is no "Settings shortcut" switch, and Ctrl+, still opens settings
