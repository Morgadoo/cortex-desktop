# performance/measurement Specification

## Purpose

Defines how Cortex measures the cost of preparing a turn and of drawing a streaming answer, how anyone reproduces those numbers, and the written budget that changes are checked against.

## Requirements

### Requirement: Turn preparation is timed and its file reads counted
The app SHALL measure, for every turn, the wall-clock time from choosing the turn's tools to having the fitted system prompt, and the number of files read from disk in that span, and SHALL write both to the app's log at debug level.

#### Scenario: A turn logs its preparation
- **WHEN** a turn runs with debug logging on
- **THEN** the log has one line for that turn giving the preparation time in milliseconds and the number of files read

#### Scenario: Reads on other threads are not counted
- **WHEN** another thread reads files while a turn is being prepared
- **THEN** the turn's read count includes only the reads made by the preparation itself

### Requirement: A reproducible turn baseline
The repository SHALL contain a test, excluded from the default test run, that prepares a fixed number of turns over a fixed seeded profile with a scripted model and prints preparation time percentiles, reads in the first turn and reads in later turns, without network access.

#### Scenario: Running the baseline command
- **WHEN** a contributor runs the documented turn baseline command
- **THEN** it prints one machine-readable line with the preparation time p50, p95 and maximum, the first turn's reads and the later turns' median reads

#### Scenario: The baseline is excluded from the normal test run
- **WHEN** the workspace tests run as in CONTRIBUTING.md
- **THEN** the baseline test does not run

### Requirement: Streaming render measurement in the app
The interface SHALL offer a measurement mode, off unless a local flag is set on that computer, that streams a deterministic synthetic answer of a given length through the same event handling a real answer uses and reports per-frame render time and the number of sidebar and main view renders.

#### Scenario: Measuring a 20,000-character answer
- **WHEN** the flag is set and the replay runs with 20,000 characters
- **THEN** it reports the number of frames, frame time p50, p95 and maximum, the frame time p95 of the first and last quarter, the sidebar render count and the main view render count

#### Scenario: Off by default
- **WHEN** the flag is not set
- **THEN** no measurement code runs and no measurement function is reachable from the page

#### Scenario: No model, backend turn or network
- **WHEN** the replay runs
- **THEN** no model is called, no conversation is written to disk and no network request is made

### Requirement: Numbers and budget are written in the repository
The repository SHALL keep `docs/performance.md` with the commands that reproduce each measure, a table of recorded baseline runs naming date, commit, operating system, processor and build, and the performance budget for each measure.

#### Scenario: A baseline run is recorded
- **WHEN** the baseline is measured
- **THEN** `docs/performance.md` gains a row with the numbers and the machine and commit they came from

#### Scenario: The budget is stated
- **WHEN** a contributor opens `docs/performance.md`
- **THEN** it states the limit for reads in an unchanged turn, turn preparation time, frame time while streaming 20,000 characters, and sidebar renders while streaming

### Requirement: Reproducible large-profile measurements
The audit SHALL document fixture sizes, timing boundaries, build mode and reproduction steps for large-profile measurements. It SHALL use disposable synthetic data and record only aggregate timings, counts and sizes.

#### Scenario: Measure vault indexing
- **WHEN** a contributor runs the documented 5,000-note benchmark
- **THEN** it reports initial indexing separately from reconciliation after changing one note and verifies the change

#### Scenario: Interpret speedups
- **WHEN** a result is marked as a fivefold improvement on a user-visible path
- **THEN** paired runs on equivalent inputs demonstrate that ratio for the complete named operation
