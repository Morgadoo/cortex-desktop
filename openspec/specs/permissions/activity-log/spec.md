# permissions/activity-log Specification

## Purpose

Keeps an encrypted, tamper-evident log of every AI action, cloud send, approval and agent run, without secrets or confidential content, that the person can view and export.

## Requirements

### Requirement: One activity log records every AI action
The app SHALL keep one activity log on this computer, and SHALL record in it: every tool call a turn, a worker, a written tool, a mini app or an interface makes; every approval decision; the route and model of every turn; every request to a model that is not on this computer; every "Always allow" grant and revocation; agent runs and machine actions (see below); and every tool call an external (ACP) agent reports. There SHALL be no second log for these events.

#### Scenario: A chat with a tool call and an approval
- **WHEN** in Ask mode a turn calls a tool that needs approval, the person approves it, and the tool runs
- **THEN** the log holds the turn's route, an approval entry and a tool entry for that chat, in that order

#### Scenario: An external agent's tool call
- **WHEN** an ACP agent reports a tool call while answering in a chat
- **THEN** the log holds an `external_tool` entry with the agent's name and the call's title

### Requirement: Agent runs and machine actions are recorded
The log SHALL record the start and end of every agent run, however it was started, the end naming the run its report carries, and every action inside an agent's own machine, its start included, without any screenshot.

#### Scenario: A scheduled agent run
- **WHEN** a scheduled task runs under an agent
- **THEN** the log holds an `agent_run` entry when it starts and one when it ends, with the task, the agent, the chat and how it was started, and the end entry names the run its report carries

#### Scenario: An action inside an agent's machine
- **WHEN** an agent starts its machine and clicks on its screen
- **THEN** the log holds a `machine` entry for each, with the action, the agent and how it ended, and no screenshot

### Requirement: What left for the cloud is recorded without content
Before each request to a model that is not on this computer, the app SHALL record the provider, the model, the chat, the number of messages, the size in bytes, a hash of the request and the ids of the artifacts whose content it carries. It SHALL NOT record the content of any message or artifact.

#### Scenario: Cloud egress names the provider and the ids
- **WHEN** a turn on a cloud model is sent with an internal artifact mentioned in the message
- **THEN** an `egress` entry names that provider and model, the artifact's id, a byte count above zero, and holds none of the artifact's text

#### Scenario: A local model sends nothing out
- **WHEN** a turn runs on a model on this computer
- **THEN** the log holds its route entry, marked local, and no `egress` entry

### Requirement: Approvals say who decided, when and how
Each approval entry SHALL record when it was decided, the chat, the agent when the chat runs as one, the tool, the arguments (masked), and who decided: the person (`approved`, `approved_always`, `denied`) or the timeout (`timed_out`). A card that waited until its time ran out SHALL be recorded as `timed_out`, never as `denied`.

#### Scenario: A card times out
- **WHEN** an approval card gets no answer before its wait ends
- **THEN** the call does not run, and the entry's outcome is `timed_out` with the timeout as the decider

#### Scenario: An agent's approval names the agent
- **WHEN** a chat that runs as agent "Researcher" asks to approve a call and the person approves
- **THEN** the approval entry's agent is "Researcher"

### Requirement: No secret and no confidential content in the log
Every text the log stores SHALL first pass the vault mask and the secret-shape mask. After a turn has let confidential or restricted content through to a model on this computer, its tool entries SHALL keep only the id fields of the arguments and a hash and length of the arguments and of the result.

#### Scenario: A known secret through a real turn
- **WHEN** a turn's tool call carries an API key in its arguments and gets it back in its result
- **THEN** no file under the log's folder, opened or as stored, contains the key

#### Scenario: A confidential artifact read by a local model
- **WHEN** a local model searches a project whose notebook is confidential and the result quotes it
- **THEN** no file under the log's folder contains the quoted text, and the tool entry holds a `sha256:` hash

### Requirement: The log is tamper-evident
Each entry SHALL carry its sequence number, the hash of the entry before it and its own hash. The app SHALL verify the chain on request and SHALL report the first edited entry, a deleted or reordered entry, a missing file of entries, or entries missing at the end, with how many entries verified.

#### Scenario: An edited entry
- **WHEN** one stored entry's text is changed
- **THEN** verification fails at that entry as edited

#### Scenario: A deleted entry
- **WHEN** one stored entry is removed
- **THEN** verification fails at the entry after it as a broken link

#### Scenario: The newest entry removed
- **WHEN** the last stored entry is removed
- **THEN** verification reports entries missing at the end

#### Scenario: The head removed with the newest entries
- **WHEN** the newest entries and the chain's head are removed and a new entry is written
- **THEN** the log holds an entry saying the head was rebuilt, so the gap is not hidden

### Requirement: The log rotates, is kept for a chosen time and never stops in silence
The log SHALL be written in numbered files of a fixed number of entries, starting a new file when one is full, and SHALL never stop recording because it is full. Entries older than the retention SHALL be removed a whole file at a time, the removal SHALL be recorded, and the remaining entries SHALL still verify. The retention SHALL default to 90 days, with 30 days, a year and forever as advanced options.

#### Scenario: Rotation stays verifiable
- **WHEN** more entries than one file holds are recorded, and the oldest file passes the retention
- **THEN** recording goes on in the next file, the oldest file is removed with a `retention` entry, and verification succeeds

### Requirement: Clearing the log leaves a record
Clearing the log SHALL remove its entries and SHALL write a `cleared` entry that continues the chain, saying how many entries were removed.

#### Scenario: Clearing
- **WHEN** the person clears the log
- **THEN** the log holds one `cleared` entry, and verification succeeds

### Requirement: The log is always encrypted at rest
The log's files SHALL be sealed with the at-rest key whatever the general encryption setting says. Without the key, nothing SHALL be written to the log in the clear.

#### Scenario: Encryption off
- **WHEN** the general encryption switch is off and an entry is recorded
- **THEN** the log's files on disk are sealed

### Requirement: "Always allow" grants are kept, listed and revocable
"Always allow" on an approval card SHALL create a grant for that tool in that chat that holds across restarts until revoked. Settings → Privacy SHALL list every grant with its chat and tool, and SHALL revoke each one on request. Granting and revoking SHALL be recorded. A grant SHALL NOT silence a card for a call the app asks about in every mode (destructive calls, the app's own data, sending and paying).

#### Scenario: Revoking a grant
- **WHEN** the person chose "Always allow" for a tool in a chat, then revokes it in Settings
- **THEN** the grant is no longer listed, the next call of that tool in that chat asks again, and the log holds a `grant` and a `revoke` entry

### Requirement: The log is visible and exportable
Settings → Privacy SHALL show the log's entries, newest first, with filters for a chat or agent, a tool, cloud requests only and approvals only, and SHALL say whether the chain verifies. The log SHALL export as JSON Lines, each stored line as written, preceded by the chain's head.

#### Scenario: Viewing and exporting
- **WHEN** the person opens the activity log, filters to cloud requests and exports
- **THEN** the view lists only `egress` entries, says that the chain verifies, and the exported file's first line holds the head and the rest verify against it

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
