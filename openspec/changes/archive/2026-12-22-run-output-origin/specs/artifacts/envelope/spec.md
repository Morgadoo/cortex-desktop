# Spec Delta

## ADDED Requirements

### Requirement: Run references preserve the version they produced
The v1 envelope SHALL allow an optional append-only list of run references under provenance. Each entry SHALL identify an existing version of this artifact, the invocation and its starting details. The artifact's original origin and previously saved versions SHALL remain unchanged. The schema and Rust reader SHALL agree on the shape and reject unknown fields.

#### Scenario: An unchanged file is produced again
- **WHEN** another invocation saves the same content as the head
- **THEN** both invocation references point to that same version and neither a version nor a blob is added
- **AND** an ordinary save of identical content creates no reference

#### Scenario: Two changed results share an artifact
- **WHEN** a second invocation saves different content
- **THEN** each reference identifies the version produced by its own invocation and the birth origin still names the first invocation

#### Scenario: A reference is invalid
- **WHEN** a reference names a nonexistent version or an invocation has conflicting bindings in the same artifact
- **THEN** semantic validation rejects the manifest instead of selecting the newest version

#### Scenario: An older manifest has no references
- **WHEN** an otherwise valid v1 envelope omits the list
- **THEN** both readers accept it and a round trip invents no run references
