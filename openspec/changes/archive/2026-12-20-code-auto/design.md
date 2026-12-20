## Approval paths before the change

- The runner honors explicit agent ask-first policies and dedicated review/access cards. Outside worktrees it can ask after a model precheck or precheck failure. Built-in change_gate allows Auto.
- Native run_code asks on missing isolation or command_risk. Worktrees convert it to bash run (quoted heredoc, argv on Windows). Heredocs fail the read-only fast path; F42 checks destructive text, with no separate heredoc deny rule.
- Connector execution combines protected data, configured outbound and machine rules, kernel risk, task automatic_asks (host commands, publication, edits without an available sandbox), then Decisor escalation. Grants and read-only recognition answer some cards. Registry policy and untrusted or hidden content are separate gates.
- Filesystem reads normally pass; edits also encounter the registry after reading output. Browser GET/navigation are reads; web writes, other connectors and machine domain requests can ask. Network settings affect task isolation. Background start has its own host/network/risk gate.

## Decisions

Share a kernel risk table between foreground and background calls. The turn layer supplies admitted roots and resolves paths including symlinks. Scope the exception to interactive Auto. Keep existing sandbox, connector access, hidden content, privacy, explicit agent policies and scheduled refusals. Use the existing local Decisor for uncertainty and show its outcome inline. Shell inspection cannot confine arbitrary scripts; keep isolation where available. Task settings store the strict override on all three platforms.
