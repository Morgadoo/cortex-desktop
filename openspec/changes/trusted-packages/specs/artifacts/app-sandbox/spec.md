## ADDED Requirements

### Requirement: Three.js is built in for apps
An app made in a chat SHALL be able to use Three.js with no network, from the copy built into Cortex. An address of the same version on a known CDN SHALL lead to that copy, and one of another version SHALL be left as it is.

#### Scenario: A game without internet
- **WHEN** a person without internet opens an app that loads Three.js from the built-in address
- **THEN** its 3D scene is drawn and no request leaves this computer

#### Scenario: Another version
- **WHEN** an app names a different version of Three.js on a CDN
- **THEN** the address is not replaced by the built-in copy
