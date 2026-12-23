# agents/progressive-benchmark Specification

## Purpose

Give developers a reproducible offline measure of answer correctness across progressively harder synthetic tasks.

## Requirements

### Requirement: Fixed progressive suite
The harness SHALL export 18 fixed JSON tasks with one case per domain and level.

#### Scenario: Export the suite twice
- **WHEN** a developer exports the same suite version twice
- **THEN** both exports contain identical IDs, visible inputs, instructions, answer schemas and constraints for levels 1 through 3 in pixel patterns, voxel shapes, robot navigation, animation samples, aggregation and archived fictional source selection
- **AND** neither export includes reference answers, controls or verifier logic

### Requirement: Independent offline grading
The Python standard library harness SHALL grade JSON data independently of the solver on Linux. macOS and Windows are deferred while Linux is the only target platform.

#### Scenario: Grade in a fresh process
- **WHEN** a developer supplies answers separately from export
- **THEN** the grader uses bundled inputs and trusted verifiers without the app, network, telemetry, credentials or model calls

#### Scenario: Submit executable content
- **WHEN** an answer supplies a command or file reference in place of required data
- **THEN** the case fails without executing code or following the reference

### Requirement: Spatial accuracy
Pixel and voxel cases SHALL require at least 90% intersection over union for every required mask and all mandatory constraints.

#### Scenario: Meet the inclusive threshold
- **WHEN** every required mask scores exactly 90% and all constraints hold
- **THEN** the case passes

#### Scenario: Fail one condition
- **WHEN** any mask is absent or below 90%, or a mandatory constraint fails
- **THEN** the case fails regardless of other mask scores

### Requirement: Exact structured results
The verifier SHALL require exact typed outputs for navigation, animation, aggregation and source selection.

#### Scenario: Compare a complete result
- **WHEN** all required fields, types, values and ordered elements match the independent reference with no extras
- **THEN** the case passes

#### Scenario: Change one value
- **WHEN** a route step, sampled coordinate, aggregate or selected source ID differs
- **THEN** the affected case fails

### Requirement: Complete deterministic reports
The grader SHALL report one boolean per expected ID and totals over all 18 cases in stable order.

#### Scenario: Partial submission
- **WHEN** 15 answers pass, one is missing, one is incomplete and one is malformed
- **THEN** the report shows 15 of 18 passed and false for each of the three failures

#### Scenario: Unreadable submission
- **WHEN** the entire answer document is invalid JSON
- **THEN** all 18 cases appear as false with zero passes

#### Scenario: Repeat a run
- **WHEN** identical answers are graded twice against the same suite version
- **THEN** the reports are byte-identical and omit raw answers and machine details

### Requirement: Per-case controls
Each case SHALL have a known passing answer and a known failing answer.

#### Scenario: Verify the controls
- **WHEN** both control sets run through the normal grader
- **THEN** all 18 positive answers pass and all 18 negative answers fail
