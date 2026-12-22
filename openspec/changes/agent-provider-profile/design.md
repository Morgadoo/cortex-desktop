## Context

CLI and ACP share `agent_process::command`. Discovery inspects PATH without spawning. ACP authentication runs over the same stdio channel. The existing withheld classifier covers task names only.

## Goals / Non-Goals

Isolate inherited variables on Linux, macOS and Windows. Retain OS home, configuration, executable search and desktop sign-in essentials. Do not copy task variables or offer free-form environment editing. This is not a filesystem or network sandbox.

## Decisions

- Layer 1 `models/agent_process` replaces `command` with `RunSpec::spawn` and clears the environment at every launch, including retries. Keep the existing task classifier independent. Use absolute PATH entries to avoid searching the task folder.
- Layer 1 `models/agent_process/profile` keeps only choices and executable identities in the app's `ChatState`. Advanced on Code home calls a layer 3 command. No disk grant, headless propagation, arbitrary provider name or custom override. Bind each grant to the protocol, known agent, resolved program and executable digest. Recheck at spawn; revocation affects subsequent spawns. The user must trust that program, its dependencies and tools. Existing user logins remain available by default.
- Layer 2 `external_turn` resolves one grant before launching. Use `providers::api_key` (backed by `chat::secrets`) only for the matching enabled provider with a saved key and default endpoint. For Claude's Messages interface use only `local_models::serving()` and a chat hold, loopback origin, served model and ephemeral server token. Never call obtain, serve or connect. Decline missing or stale grants without a fallback.
- Grants apply to interactive turns only. Refuse a grant in unattended turns even when the host shares the desktop state. Preserve the existing Private gate for all external programs, including those configured to use loopback, since the agent's other connections are outside Cortex's control.
- Revoke matching cloud grants before replacing or clearing a key, disabling its provider or setting a custom endpoint. Block new cloud grants during these edits, even if a write fails.
- Keep credentials in the Rust launch path. Discard child stderr and raw failure details, guard protocol output and split text before emission or storage, and never put a credential in argv. Existing ACP approvals, cancellation and worktree rules remain in force.
- Invalidate a task's previous login session before disclosing history to a provider. Neither a provider session nor its cost baseline survives the turn, including cancellation. Retry a login only on a recognized missing-session response before any answer: ACP's -32002 "not found", Claude Code's message on stderr or as its only result event, and Codex's "no rollout found". Agents word other failures differently, so any other refusal of a resumed session drops the stored id and lets the user's next message start over; keeping it would block the chat for good.
- On Linux, run a private copy checked against the approved digest through its open descriptor, not a path that can be replaced after verification. The copy is written without a name, made read-only, then named in a folder only the user can enter, so that a program that starts itself again (Codex, for its command sandbox) finds the same copy. The folder goes when the agent ends, or at the next launch after a crash. Require executable source permissions, `/proc` and an executable temporary filesystem supporting `O_TMPFILE`. Fail closed when unavailable. Scripts that locate resources relative to their original path may not work. This does not isolate a malicious process running as the same user. Other systems recheck the selected program by path and digest but do not pin the image through launch.

## Risks / Trade-offs

An explicitly trusted agent and its subprocesses can use their environment. They can also read files available to the OS user. Revoking cannot erase a credential already received. Session scope limits exposure across restarts. Adapter compatibility and login behavior need cross-platform verification with synthetic children.
