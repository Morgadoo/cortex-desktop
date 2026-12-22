## ADDED Requirements

### Requirement: Media and vector decisions identify only the intended destination and policy outcome
When the encrypted log is available, each remote voice, image, video or vector operation reaching a policy decision SHALL produce exactly one decision entry in the shared activity chain. It SHALL identify the operation, destination host and decision with a fixed reason, excluding credentials, URL paths, queries, fragments, filenames, transcripts, payloads and provider responses. Permission SHALL NOT imply successful delivery.

#### Scenario: Window and CLI share a chain
- **WHEN** a window allows remote speech and the CLI subsequently allows an image request in the same profile
- **THEN** the two decisions appear once each in order and the chain verifies

#### Scenario: Private blocks remote video
- **WHEN** Private prevents a remote video operation
- **THEN** the log identifies the host and refusal reason without the video name and the destination receives no request

#### Scenario: Vector transfer already has a receipt
- **WHEN** a vector store transfer passes its policy check
- **THEN** its existing transfer counts and the destination decision appear in one entry without passages or vectors

### Requirement: Required receipts precede remote dispatch
The window and CLI SHALL block a remote media or vector operation requiring a receipt when the encrypted entry cannot be saved, report audit unavailability and never fall back to plaintext. A policy refusal SHALL remain effective even when recording fails.

#### Scenario: Missing key in either client
- **WHEN** either client attempts an otherwise permitted receipt-required operation without the at-rest key
- **THEN** the client reports unavailability, the destination receives zero requests and no cleartext receipt is written

#### Scenario: Local processing remains available
- **WHEN** a local operation needs no remote receipt and the key is unavailable
- **THEN** the receipt check does not block it or report a remote transfer

### Requirement: Receipt persistence survives concurrent writers and a failed commit
The window and CLI SHALL serialize writes across processes. An interrupted append SHALL prevent dispatch and SHALL NOT allow the next append to reuse a persisted sequence number. Losing access to the profile key SHALL prevent sealed reads and writes until recovery, without replacing an existing key.

#### Scenario: Another writer resumes after the segment was saved
- **WHEN** a process persists an entry but cannot commit the new head and another writer retries
- **THEN** the second writer recovers the matching head before appending, and verification finds both entries once in sequence

#### Scenario: Lost key becomes available again
- **WHEN** a keychain failure is followed by a successful read of the original key
- **THEN** the existing chain remains readable, and the next required receipt extends it without a plaintext fallback

#### Scenario: An incomplete restore mixes keys
- **WHEN** the candidate key opens one stored file or live-run line but not another in the same profile
- **THEN** opening or converting the profile fails before any file or mode marker is replaced, and writes remain blocked until the profile can be verified
