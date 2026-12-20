## ADDED Requirements

### Requirement: Verified Flash download
The catalogue SHALL pin the community Q4_K_M decision model by source, revision, size and SHA-256 and identify its Apache-2.0 licence.

#### Scenario: Confirmed download
- **WHEN** the person chooses the missing model and confirms the download
- **THEN** the existing installer reports progress and verifies the weights before installation

#### Scenario: No automatic download
- **WHEN** the app starts with Flash selected but missing
- **THEN** no download starts
