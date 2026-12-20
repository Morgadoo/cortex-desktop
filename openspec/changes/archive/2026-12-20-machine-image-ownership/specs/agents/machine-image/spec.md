## ADDED Requirements

### Requirement: Machine image cleanup respects installation ownership
The app SHALL label each new machine image with a stable hash derived from the installation's data directory, without exposing the path in the label. Only after a successful build SHALL it attempt to remove other tags in `localhost/cortex-desktop` with the same installation label. It SHALL never force removal.

#### Scenario: Several installations share Podman
- **WHEN** a build succeeds and the repository contains the current tag, an older tag from this installation, one from another installation and one without a label
- **THEN** the app requests removal only of the older tag from this installation

#### Scenario: A stopped machine needs the image
- **WHEN** Podman refuses to remove an owned image used by a stopped machine
- **THEN** the image stays and the new build remains ready
