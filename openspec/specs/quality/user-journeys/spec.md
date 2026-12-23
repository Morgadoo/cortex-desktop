# quality/user-journeys Specification

## Purpose

Exercise the desktop app in CI with a test model and retain evidence when a user journey fails.

## Requirements

### Requirement: CI runs the user journeys against a test model
CI SHALL run the user journeys that need no paid model (`e2e/user-journeys/run.sh ci`: `first-run`, `everyday`, `projects`, `code-offline`) against the debug build, on Linux, under a virtual display, on every change to the app's code or to a journey. It SHALL skip them for changes to documentation only. The journeys SHALL talk to a local OpenAI-compatible test model and need no network and no key. They SHALL store keys in a Secret Service on the run's own session bus, never the user's keychain.

#### Scenario: A code change
- **WHEN** a pull request changes the webview, the Rust code or a journey
- **THEN** the "User journeys" job builds the app and runs the four journeys

#### Scenario: Documentation only
- **WHEN** a pull request changes only Markdown, plans or specs
- **THEN** the "User journeys" job is skipped

#### Scenario: No network for the model
- **WHEN** the journeys send chats, run a routine and write a document
- **THEN** every model request goes to the test model on the IPv4 loopback interface

### Requirement: A broken journey fails CI and leaves its evidence
The job SHALL fail when any step of a journey fails or a journey exits with an error. It SHALL then keep the run's results, the screenshot after each step, the app's log and the test model's log as an artifact. Each step SHALL wait for the state it needs rather than for a fixed time.

#### Scenario: A step that does not hold
- **WHEN** a step's expected state never comes, for example a task that does not show in Hoje
- **THEN** the step prints `FAIL` with what it waited for, the job fails, and the artifact holds the screenshots and logs

### Requirement: The journeys cover the first run and the first chat
The journeys SHALL check, through the app's window, that the first-run welcome uses no jargon, offers a model on this computer or a service and chooses neither for the person, checks a service's key before saving it, and leads to a first chat that is sent and answered.

#### Scenario: A new profile
- **WHEN** the app starts on an empty profile and the person connects the test service in the welcome
- **THEN** the key is checked with the service, and the first message gets the test model's reply

### Requirement: The journeys cover Privado, Hoje, routines and the Biblioteca
The journeys SHALL check that Privado on sends nothing and keeps the message, that a project's task shows in Hoje, that a failed routine run says so and why, and that a document written in a chat opens from the Biblioteca.

#### Scenario: Privado on
- **WHEN** the person sends a message with Privado on and no model on this computer
- **THEN** the chat says it was not sent, the test model receives no request, and after "Turn off Private" it still receives none until the person presses "Send to"

#### Scenario: A routine that fails
- **WHEN** a routine runs and its model refuses the request
- **THEN** the Routines page says "Last run failed" and the run's chat shows the reason

#### Scenario: A document in the Biblioteca
- **WHEN** a chat's answer writes a document
- **THEN** Library → Artifacts lists it and it opens with its text

### Requirement: Linux CI isolates container commands for disposable journey profiles
Only the Linux CI journey invocation SHALL block PATH-based container CLI probes, including host bridges. Journey and cleanup errors SHALL still fail CI.

#### Scenario: An engine is installed
- **WHEN** the app probes a container CLI in a disposable journey profile
- **THEN** the command fails without initialising overlay storage in the profile

#### Scenario: Other steps run
- **WHEN** the Rust job or another journey job step runs
- **THEN** its command lookup is unchanged

#### Scenario: Cleanup fails
- **WHEN** removal of a journey profile fails
- **THEN** the job fails and retains its failure evidence
