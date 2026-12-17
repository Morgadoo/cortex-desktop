## ADDED Requirements

### Requirement: Mini apps may ask Rápido for text through the host bridge
A mini app that declares the `model` capability SHALL be able to ask for text by sending a JSON-RPC `sampling/createMessage` message to its host page with `postMessage`; the host SHALL answer only messages from a frame it made for that app, SHALL answer with the Rápido profile only, without tools and without a backup model, and SHALL refuse an app that did not declare `model`. The iframe's `sandbox` attribute and the app's content security policy SHALL stay as they are.

#### Scenario: Undeclared
- **WHEN** an app without the `model` capability sends `sampling/createMessage`
- **THEN** it gets an error and the person is not asked

#### Scenario: Rápido only
- **WHEN** an approved app asks for text
- **THEN** the request goes to the model of the Rápido profile, whatever model the chat uses

#### Scenario: The sandbox is unchanged
- **WHEN** an app with the `model` capability runs
- **THEN** its frame has the same `sandbox` attribute and the same `connect-src 'none'` policy as any app

### Requirement: The person approves the model capability once per version
The first time an app version asks for text, the app SHALL ask the person to allow it; no request SHALL be made before the person allows it, the grant SHALL be recorded for that version only, and a new version SHALL ask again.

#### Scenario: Denied without approval
- **WHEN** an app that declares `model` asks for text and the person has not allowed it
- **THEN** no model is called until the person allows it, and refusing returns an error to the app

#### Scenario: A new version
- **WHEN** an allowed app is changed into a new version and asks for text
- **THEN** the person is asked again

### Requirement: The app's classification applies to its model calls
An app's model calls SHALL follow its own classification: a confidential or restricted app SHALL be answered only by a model on this computer, or get an error when there is none. An app that also asks for a Ligação SHALL be refused the model until advanced mode allows both together.

#### Scenario: A confidential app
- **WHEN** a confidential app asks for text and Rápido is a cloud model
- **THEN** a model on this computer answers, or the app gets an error and nothing leaves the computer

#### Scenario: Model and a Ligação
- **WHEN** an app declares both `model` and a `connection:` capability
- **THEN** its model calls are refused with a message that this needs advanced mode
