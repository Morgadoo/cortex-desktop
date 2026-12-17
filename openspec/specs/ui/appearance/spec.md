# ui/appearance Specification

## Purpose

What the app draws for emoji, the voice orb and the page background: system emoji and CSS only, with no WebGL and no downloaded art, so the window looks the same on every machine and fetches nothing.

## Requirements

### Requirement: Emoji are the system's

The app SHALL draw emoji with the system's emoji font. It SHALL NOT download emoji art or offer an emoji style setting.

#### Scenario: An emoji in a message

- **WHEN** a message contains 🎉
- **THEN** it is drawn as text by the system font, and no network request is made for it

#### Scenario: No emoji setting

- **WHEN** the user searches settings for "emoji"
- **THEN** no emoji style setting is found

### Requirement: The voice orb is drawn with CSS

A voice conversation SHALL show its orb with CSS in the accent colour, reacting to the voice level and showing when it is paused. It SHALL NOT use WebGL or offer an orb colour setting.

#### Scenario: Talking

- **WHEN** a voice conversation is listening
- **THEN** the orb pulses with the input level, in the accent colour

### Requirement: Backdrops are CSS or the user's picture

The page backdrop SHALL be none, one of the CSS backdrops or the user's picture. A stored backdrop that no longer exists SHALL fall back to none.

#### Scenario: A former WebGL backdrop

- **WHEN** the stored backdrop is `nebula`
- **THEN** the app shows no backdrop and the picker marks "None"
