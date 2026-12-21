## ADDED Requirements

### Requirement: External agent environment isolation
Cortex SHALL clear inherited variables on every CLI and ACP spawn, restore only necessary OS settings and never forward arbitrary application, provider or task variables. This SHALL apply to retries, authentication and any discovery subprocess.

#### Scenario: An agent uses its own login
- **WHEN** an unassigned agent starts or retries with unrelated credentials and task variables in the parent
- **THEN** the agent can locate the user's normal home and receives none of those credentials or task variables

### Requirement: Per-agent provider consent
Advanced SHALL allow the user to grant one compatible provider to a known agent and revoke it for future launches. Cortex SHALL obtain a saved key only through the local secrets store, or supply only the running loopback chat endpoint and its temporary authentication for supported local use. Cortex SHALL keep credentials out of stored settings, process arguments, logs, errors and UI.

#### Scenario: A grant does not transfer
- **WHEN** a program has a grant and an ACP adapter with the same short ID runs
- **THEN** the adapter gets no grant from the program

#### Scenario: Revoke or restart
- **WHEN** the person revokes the grant or restarts Cortex
- **THEN** future launches use the agent's own login without a Cortex key

#### Scenario: Replace a saved key
- **WHEN** the person changes a provider's saved key in Cortex
- **THEN** the former grants for that provider cannot release the replacement key without fresh consent

#### Scenario: An unattended turn shares the desktop state
- **WHEN** a routine requests an agent with an interactive grant
- **THEN** Cortex refuses the launch before reading any credential

#### Scenario: A grant cannot be fulfilled
- **WHEN** the executable changed, a custom command overrides it, the saved key is unavailable or the selected server stopped
- **THEN** the launch fails without exposing a credential, starting a server, downloading a model or choosing another provider

#### Scenario: The child echoes a credential
- **WHEN** a credential appears in child output or diagnostics
- **THEN** Cortex does not forward the credential to the conversation, activity log, UI or error message
