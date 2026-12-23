# factory-planning Specification

## Purpose

Let a reviewer trace the proposed software factory sequence to current Cortex capabilities.

## Requirements

### Requirement: Traceable scenario assessment

The assessment SHALL distinguish available, partial and missing support for each scenario step and identify the earliest testable loop.

#### Scenario: Review the proposed work

- **WHEN** a reviewer follows a step from the assessment to the plan
- **THEN** they can locate its source evidence and the existing or proposed packages that cover the gaps
- **AND** each proposed delivery has a unique ID, estimate, dependencies, verification and pending status
