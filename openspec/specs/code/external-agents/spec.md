# code/external-agents Specification

## Purpose

How a code task can be run by an external coding agent (ACP or an agent CLI) in its own worktree: choosing the agent, resuming its session after a restart, recording only the costs it reports, and keeping the task's secrets away from it.

## Requirements

### Requirement: A task can be run by an external agent
A code task SHALL be run by Cortex's engine or by an external agent (an ACP agent or an agent program such as Claude Code), chosen in New task or later from the task's chat, and kept with the task. Its turns SHALL use that agent whatever model the composer has. New task SHALL offer the choice, Cortex first, only when an external agent is available; an unavailable agent SHALL be refused.

#### Scenario: Choosing an agent at creation
- **WHEN** Claude Code is installed and the user creates a task choosing it in "Run by"
- **THEN** the task records Claude Code, its chat says the task is run by Claude Code, and its first message is answered by Claude Code even though the composer shows another model

#### Scenario: Changing it later
- **WHEN** the user presses Change in a task chat run by Codex and picks Cortex
- **THEN** the next message of the task is answered by the composer's model

#### Scenario: No external agent
- **WHEN** no ACP agent is added or found and no agent program is installed
- **THEN** New task asks only for the title

#### Scenario: An agent that is gone
- **WHEN** the page asks to create a task, or to set a task's agent, with an agent that is not available
- **THEN** nothing is created or changed and the user sees an error

### Requirement: An external agent works in the task's worktree
A turn of an external agent in a task's chat SHALL run the agent with the task's worktree as its working folder (the ACP session's `cwd` and the program's current folder). When the worktree is missing, the turn SHALL fail with a message and SHALL NOT start the agent elsewhere.

#### Scenario: The working folder
- **WHEN** a task run by an ACP agent receives a message
- **THEN** the agent's process starts in the task's worktree and its session is opened with that folder as `cwd`

### Requirement: The agent's session is kept with the task and resumed
The backend SHALL store the session id an external agent gives, with the task, for each of its chats and agents. The next turn of that chat with that agent, also after the app restarts, SHALL resume that session (ACP `session/load` when the agent declares it can load sessions; Claude Code's `--resume`; Codex's `exec resume`) and send only the new message. The history the agent replays while loading SHALL NOT be shown again.

#### Scenario: Resume after a restart
- **WHEN** a task's ACP agent answered a message in session `s1`, the app restarts, and the user sends another message
- **THEN** the agent is asked to load session `s1` in the task's worktree and is sent only the new message

#### Scenario: A program's session
- **WHEN** Claude Code answered a task's first message with session `abc` and the user sends a second
- **THEN** Claude Code runs with `--resume abc` and the new message

### Requirement: A session that cannot be resumed starts fresh with a summary
When the agent cannot resume sessions, or answers that the stored session no longer exists, the turn SHALL start a new session whose prompt is a summary of the chat (its transcript, then the new message), SHALL say so in the chat, and SHALL store the new session's id in place of the old one.

#### Scenario: The agent cannot load sessions
- **WHEN** a task's ACP agent does not declare `loadSession` and the user sends a second message
- **THEN** the chat says the agent could not resume its earlier session and started a new one with a summary, and the new session's prompt holds the earlier messages and the new one

#### Scenario: Loading fails
- **WHEN** an ACP agent answers `session/load` with "not found", or Claude Code or Codex reports that the stored session does not exist
- **THEN** the turn goes on in a new session with the summary, says so, and the next turn resumes the new session

### Requirement: Reported costs are recorded per task, never invented
The backend SHALL add to the task the tokens and money an external agent reports for each run (per currency), and SHALL count the runs that report neither. The task SHALL show the agent, the reported cost and tokens, how many runs were not measured, and "cost unknown" when nothing was reported. It SHALL NOT estimate a figure the agent did not report.

#### Scenario: An agent that reports
- **WHEN** a task's agent reports 1 200 tokens and 0.03 USD for one run and 800 tokens and 0.02 USD for the next
- **THEN** the task shows 2 000 tokens and US$0.05

#### Scenario: An agent that reports nothing
- **WHEN** a task's agent runs twice without reporting tokens or cost
- **THEN** the task shows "cost unknown" and no figure

### Requirement: An external agent's approval marks the task as needing the user
When an external agent asks permission for an action in a task's chat, the request SHALL be drawn in that chat (naming its conversation) and the task's status SHALL be "needs you" until the user answers, as for the engine's approvals.

#### Scenario: The agent asks
- **WHEN** a task's ACP agent asks permission to write a file
- **THEN** the task's badge reads "Precisa de ti" until the user answers, then working again

### Requirement: The agent never gets the task's secrets
An external agent's process SHALL NOT receive the task's env-file variables, its ports, `CORTEX_ENV_DIR` or any other `CORTEX_` variable, and its arguments SHALL NOT name the folder of the task's copied files.

#### Scenario: A task with a .env
- **WHEN** a task whose repository copies a `.env` with `API_KEY` for its processes is run by an external agent
- **THEN** the agent's environment has no `API_KEY`, `PORT`, `CORTEX_PORT` or `CORTEX_ENV_DIR`, and neither its environment nor its arguments contain the copies' folder or the key's value

### Requirement: Discover installed ACP agents
Cortex SHALL recognise Claude Agent, Gemini CLI, Codex, goose, OpenCode, Qwen Code and Mistral Vibe on PATH and preserve custom overrides.

#### Scenario: OpenCode is installed
- **WHEN** a task selects OpenCode (ACP)
- **THEN** the client launches `opencode acp` in the task folder

### Requirement: Sign in on demand
When authentication is required the client SHALL offer advertised methods, authenticate with the selected ID and retry the interrupted request once.

#### Scenario: Sign in during resume
- **WHEN** session load requires authentication and the user selects a method
- **THEN** authentication succeeds before the same session is loaded again

### Requirement: Show agent progress
The task SHALL display plan entries with status and file diffs from tool calls and updates.

#### Scenario: The agent edits a file
- **WHEN** a plan and a diff arrive before the answer
- **THEN** the task shows the steps, path, removals and additions alongside the answer

### Requirement: Respect ACP permission scope
The client SHALL remember Always for the same action, agent and conversation until revoked and SHALL leave Once and Deny transient.

#### Scenario: A new process repeats a request
- **WHEN** the person previously chose Always and a later turn requests the same action
- **THEN** Cortex selects the offered allow option without another card

### Requirement: Browse ACP agents on demand
Cortex SHALL contact the official ACP registry only when the user opens the catalogue and SHALL respect private mode.

#### Scenario: Visit Code home
- **WHEN** the user views local agents without opening the catalogue
- **THEN** no registry request or installation occurs

### Requirement: Confirm an external agent
Cortex SHALL require explicit consent for the selected distribution, construct structured npx or uvx arguments or verify a matching binary against SHA-256, and never run registry shell strings.

#### Scenario: Add an agent
- **WHEN** the user confirms a supported distribution and setup succeeds
- **THEN** the existing task model list includes the new ACP agent and preserves manual entries

#### Scenario: Reject a corrupted download
- **WHEN** a binary fails integrity verification
- **THEN** no executable or agent is installed

### Requirement: New task respects the repository's default runner
The Code interface SHALL call the native runner Cortex and let users save a default per repository on this device. New task SHALL preselect that runner only when available. The submitted choice SHALL take precedence without changing the default or other tasks.

#### Scenario: Reload and override
- **WHEN** a user saves an available agent for one repository, reloads and opens New task there
- **THEN** Run by shows that agent and choosing Cortex creates a native task while retaining the default only in that repository

#### Scenario: Agent unavailable
- **WHEN** the saved agent is absent from the current list
- **THEN** New task defaults to Cortex even if a different external agent is available

#### Scenario: Reset
- **WHEN** the user saves Cortex as the repository default
- **THEN** subsequent new tasks start with Cortex and existing tasks keep their runners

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
