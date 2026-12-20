## ADDED Requirements

### Requirement: The main window identifies the running build
The native main window title SHALL show `Cortex v<version>` including any prerelease suffix. About Cortex SHALL show the same string as small, muted, selectable text.

#### Scenario: Release or unavailable Git
- **WHEN** a release tag is built or Git metadata cannot be read
- **THEN** the title and About show only the product and version

#### Scenario: Development checkout
- **WHEN** a non-release build has Git metadata
- **THEN** both labels append ` · dev <short HEAD>` and a trailing `*` only for local changes
