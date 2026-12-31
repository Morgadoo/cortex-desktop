## RENAMED Requirements

- FROM: `### Requirement: The person approves the model capability once per version`
- TO: `### Requirement: A permission holds from the version it was given to`

## MODIFIED Requirements

### Requirement: A permission holds from the version it was given to
Before an app first uses the model or a Ligação, the app SHALL ask the person, and no request SHALL be made before they allow it. The permission SHALL be recorded for the version that is running. It SHALL cover that version and later ones for as long as the app asks for the same thing, and SHALL NOT cover an earlier version.

#### Scenario: Denied without approval
- **WHEN** an app that declares `model` asks for text and the person has not allowed it
- **THEN** no model is called until the person allows it, and refusing returns an error to the app

#### Scenario: A new version
- **WHEN** an allowed app is changed into a new version that still asks only for the model, and asks for text
- **THEN** the model answers and the person is not asked

#### Scenario: A new version that asks for more
- **WHEN** a new version also asks for a Ligação and calls it
- **THEN** the person is asked about that Ligação

#### Scenario: An older version
- **WHEN** the person allowed version 2 and version 1, opened from the history, asks for text
- **THEN** the person is asked

#### Scenario: A version saved during the question
- **WHEN** version 2 is saved while the question for version 1 is on screen, and the person allows it
- **THEN** the permission is recorded for version 1

### Requirement: Mini apps may use the Ligações they declared
A mini app that declares `connection:<server>` for an MCP server SHALL be able to call that server's tools with JSON-RPC `tools/call` through the host bridge. The host SHALL refuse a Ligação the app did not declare without asking, and SHALL ask the person before the first call of each Ligação by a version that no permission covers. The iframe's `sandbox` attribute and the app's content security policy SHALL stay as they are.

#### Scenario: Undeclared Ligação
- **WHEN** an app that declared `connection:news` calls a tool of `calendar`
- **THEN** it gets an error, the person is not asked and no server is called

#### Scenario: Not yet allowed
- **WHEN** an app calls a declared Ligação the person has not allowed for this version
- **THEN** no tool runs until the person allows it, and refusing returns an error to the app

#### Scenario: A new version
- **WHEN** an allowed app is changed into a new version that declares the same Ligação and calls it
- **THEN** the call goes on to the approval gate and the person is not asked again about the Ligação

#### Scenario: Live data
- **WHEN** an allowed app reads a feed through its Ligação and the feed changes
- **THEN** the app shows the new items the next time it reads, without being rebuilt
