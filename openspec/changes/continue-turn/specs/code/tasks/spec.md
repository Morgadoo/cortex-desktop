## ADDED Requirements

### Requirement: One continuation per limit stop
Continue SHALL show the effective renewed limits, disable immediately with progress and resume the same work at most once per stop.

#### Scenario: Two windows or repeated activation
- **WHEN** two requests target one saved stop, including during startup
- **THEN** only one attempt may start, retaining the worktree, edits and context without replaying prior sends

#### Scenario: A late retry after a second stop
- **WHEN** an earlier request arrives after the resumed work stops again
- **THEN** it cannot consume the new stop or trigger a charge

#### Scenario: No monthly balance
- **WHEN** the monthly allowance is exhausted before continuation
- **THEN** no paid call starts
