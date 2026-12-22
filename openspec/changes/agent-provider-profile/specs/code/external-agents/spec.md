## ADDED Requirements

### Requirement: External agent environment isolation
Cortex SHALL clear inherited variables on every CLI and ACP spawn, restore only necessary OS settings and never forward arbitrary application, provider or task variables. This SHALL apply to retries, authentication and any discovery subprocess.

#### Scenario: An agent uses its own login
- **WHEN** an unassigned agent starts or retries with unrelated credentials and task variables in the parent
- **THEN** the agent can locate the user's normal home and receives none of those credentials or task variables

#### Scenario: The person moved an agent's folder
- **WHEN** `CLAUDE_CONFIG_DIR` or `CODEX_HOME` holds an absolute path
- **THEN** an agent on its own sign-in receives it, and an agent with a provider grant does not

### Requirement: A missing sign-in is explained
When an agent without a provider grant reports, in a form Cortex knows, that nobody is signed in or that the sign-in expired, the turn SHALL fail with one sentence that names the agent and says to sign in to it and send the message again. Cortex SHALL NOT show the agent's own output, and SHALL keep the stored session.

#### Scenario: Not signed in
- **WHEN** Claude Code, Codex, Gemini CLI or an ACP agent stops because nobody is signed in
- **THEN** the chat names that agent and says to sign in to it and send the message again

#### Scenario: An unknown failure
- **WHEN** the agent fails in any other way, or its provider key was refused
- **THEN** the chat does not tell the person to sign in

### Requirement: Per-agent provider consent
Advanced SHALL allow the user to grant one compatible provider to a known agent and revoke it for future launches. Cortex SHALL obtain a saved key only through the local secrets store, or supply only the running loopback chat endpoint and its temporary authentication for supported local use. Cortex SHALL keep credentials out of stored settings, process arguments, logs, errors and UI.

#### Scenario: A grant does not transfer
- **WHEN** a program has a grant and an ACP adapter with the same short ID runs
- **THEN** the adapter gets no grant from the program

#### Scenario: The person reads who gets access
- **WHEN** the rows or the consent dialog show an agent
- **THEN** they use the name the app gives it, and tell a program from its ACP adapter in words when both are listed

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

### Requirement: Other failures never resend the chat
When the agent turns a resumed session down for a reason other than a missing session or sign-in and before answering, Cortex SHALL NOT send the chat again on its own. The turn SHALL fail with a hint to send the message again, and the stored session SHALL be dropped. A lost connection that the agent retries SHALL NOT end the turn.

#### Scenario: Another failure while resuming
- **WHEN** the agent refuses the stored session for another reason
- **THEN** the turn fails without sending the chat's history, and the user's next message starts a new session with the summary

#### Scenario: Codex reconnects
- **WHEN** Codex reports a lost connection and then answers
- **THEN** the answer is kept and the turn ends normally

## MODIFIED Requirements

### Requirement: A session that cannot be resumed starts fresh with a summary
When the agent cannot resume sessions, or answers that the stored session no longer exists, the turn SHALL start a new session whose prompt is a summary of the chat (its transcript, then the new message), SHALL say so in the chat, and SHALL store the new session's id in place of the old one.

#### Scenario: The agent cannot load sessions
- **WHEN** a task's ACP agent does not declare `loadSession` and the user sends a second message
- **THEN** the chat says the agent could not resume its earlier session and started a new one with a summary, and the new session's prompt holds the earlier messages and the new one

#### Scenario: Loading fails
- **WHEN** an ACP agent answers `session/load` with "not found", or Claude Code or Codex reports that the stored session does not exist
- **THEN** the turn goes on in a new session with the summary, says so, and the next turn resumes the new session
