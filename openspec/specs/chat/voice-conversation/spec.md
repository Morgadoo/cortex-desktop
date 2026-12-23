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

### Requirement: Local voice timing
The app SHALL measure available stages from actual hands-free events and keep only bounded numeric durations in memory without audio, text, identifiers, network or telemetry.

#### Scenario: An answer plays
- **WHEN** speech ends, the pause is confirmed, transcription finishes and the reply streams and plays
- **THEN** the app measures confirmation, transcription, first text, synthesis to playback and speech end to first playback, including tool activity when observed

#### Scenario: Incomplete data
- **WHEN** an endpoint is absent or reversed
- **THEN** the affected interval contributes no sample

#### Scenario: Interrupted reply
- **WHEN** a reply is interrupted or cancelled
- **THEN** its timings and late callbacks do not contribute samples

### Requirement: Advanced voice diagnostics
The app SHALL show per-stage counts, p50 and p95 in milliseconds behind a collapsed advanced control.

#### Scenario: Reset
- **WHEN** the user resets measurements
- **THEN** all counts become zero, percentiles are unavailable and earlier turns cannot restore samples
