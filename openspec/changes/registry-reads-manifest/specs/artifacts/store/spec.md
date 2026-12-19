## ADDED Requirements

### Requirement: Registry versions come from the store
For registered script tools and skills, single and list reads SHALL report the manifest's version count, head version identifier and full head content hash. Traces SHALL keep no independent version counter or hash.

#### Scenario: Edit, promote and restore
- **WHEN** a script tool or skill is saved, edited, promoted and restored
- **THEN** each registry read agrees with the current manifest, including changes that leave the script or body unchanged

#### Scenario: Reopen and rebuild
- **WHEN** the app reopens after the derived item index is lost
- **THEN** rebuilding it preserves both artifacts' version identifiers and hashes

#### Scenario: No readable manifest
- **WHEN** a registered skill or script tool has no readable manifest
- **THEN** its measurements remain available with no version identifier or hash and a zero count
