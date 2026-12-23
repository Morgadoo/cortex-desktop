# plan-accounting Specification

## Purpose

Keep the roadmap and progress tracker consistent when parallel work reuses package numbers.

## Requirements

### Requirement: Count distinct work
The plan SHALL give each package a unique ID and name, preserve its prerequisites and evidence, and derive both summaries and the prose count from the detail tables.

#### Scenario: Colliding identifiers
- **WHEN** video and the module proposal both claim R8.40
- **THEN** video retains R8.40 and the protocol, manifest, bindings, read, events, rules and recipe occupy R8.41 through R8.47 in order

### Requirement: Separate progress milestones
The tracker SHALL distinguish merged work, verification and archival at a stated revision.

#### Scenario: Missing interaction evidence
- **WHEN** a merged history window has timing results alone
- **THEN** the plan keeps it in progress and the tracker lists selection and return to the reading position as open checks
