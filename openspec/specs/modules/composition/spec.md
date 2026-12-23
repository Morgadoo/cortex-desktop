# modules/composition Specification

## Purpose

Define the proposed local contract for reusing a module across projects while isolating permissions and preserving existing formats.

## Requirements

### Requirement: Read existing modules without activating them
The catalogue SHALL derive a descriptor from existing skills and agents without modifying their files, running code, contacting services or granting permissions. It SHALL preserve native classification and provenance and reject incompatible manifests for composition alone.

#### Scenario: An older skill has no sidecar or artifact
- **WHEN** the catalogue inspects the skill
- **THEN** its origin remains unknown, its classification remains internal and the original skill remains usable under its existing checks

#### Scenario: Unknown manifest schema
- **WHEN** a provider declares an unsupported schema
- **THEN** composition reports incompatibility and leaves its native reader unchanged

### Requirement: Bind a compatible provider explicitly
The host SHALL resolve typed requirements locally, pin provider identity, version and digest per project and reject missing, ambiguous or cyclic dependencies before activation.

#### Scenario: Two matching providers
- **WHEN** two installed modules match an unbound requirement
- **THEN** the host requests a choice and runs neither

### Requirement: Preserve the strictest applicable policy
The host SHALL scope approval to project, content and allowed operations, enforce caller and provider restrictions on each call, validate inputs and applicable project rules before effects, and check outputs before delivery. A grant SHALL NOT bypass existing approval, sandbox, classification or egress gates.

#### Scenario: Reuse or changed content
- **WHEN** an approved module is selected in another project or its content changes under the same version
- **THEN** the previous grant cannot authorize the call

#### Scenario: Forbidden transition
- **WHEN** a required project rule rejects a proposed change
- **THEN** the host reports the rule identifier and performs no write

### Requirement: Observe without granting control
The host SHALL associate projected turn, trace and board events with a trusted source and run, restrict delivery to authorized subscriptions and exclude message bodies and secrets from shared metadata.

#### Scenario: A status event is replayed
- **WHEN** the board receives the same source and event identifier twice
- **THEN** the second delivery causes no second transition or tool invocation
