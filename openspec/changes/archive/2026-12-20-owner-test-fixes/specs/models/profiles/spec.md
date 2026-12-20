## ADDED Requirements

### Requirement: Quiet optional startup failures
Startup SHALL avoid raw provider error toasts for optional requests.

#### Scenario: Missing endpoint
- **WHEN** a background provider refresh receives 404
- **THEN** the app remains usable without a technical toast
