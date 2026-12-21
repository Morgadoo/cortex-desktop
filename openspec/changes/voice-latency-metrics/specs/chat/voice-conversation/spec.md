## ADDED Requirements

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
