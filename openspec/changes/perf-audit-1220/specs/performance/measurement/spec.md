## ADDED Requirements

### Requirement: Reproducible large-profile measurements
The audit SHALL document fixture sizes, timing boundaries, build mode and reproduction steps for large-profile measurements. It SHALL use disposable synthetic data and record only aggregate timings, counts and sizes.

#### Scenario: Measure vault indexing
- **WHEN** a contributor runs the documented 5,000-note benchmark
- **THEN** it reports initial indexing separately from reconciliation after changing one note and verifies the change

#### Scenario: Interpret speedups
- **WHEN** a result is marked as a fivefold improvement on a user-visible path
- **THEN** paired runs on equivalent inputs demonstrate that ratio for the complete named operation
