# chat/voice-conversation Specification

## Purpose

Give hands-free chat timely speech and make tool work and silent inputs visible.

## Requirements

### Requirement: Ordered voice replies
Voice SHALL speak complete sentences from its own turn in order, omit code blocks, log time to first playback locally and discard pending speech on cancellation.

#### Scenario: An answer arrives in pieces
- **WHEN** a sentence and part of another arrive before completion
- **THEN** playback can start immediately and the remaining prose plays once on completion

#### Scenario: Multiple tools
- **WHEN** a turn calls several tools
- **THEN** the overlay distinguishes acting from listening, thinking and speaking and speaks one acknowledgement for the turn

### Requirement: Listening feedback
Voice SHALL default to 700 ms of silence, respect the configured pause and check input signal on entry.

#### Scenario: Silent input
- **WHEN** no level exceeds the threshold within three seconds
- **THEN** the overlay names the input and offers a button to choose another microphone
