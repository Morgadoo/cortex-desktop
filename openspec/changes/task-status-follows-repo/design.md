## Context

Startup checks ancestry and the app polls PRs it opened. Neither detects rewritten history during a session.

## Goals / Non-Goals

Reflect the default branch on Linux, macOS and Windows. Keep cleanup a separate user action.

## Decisions

- Run host Git in registered repositories from the toolkit layer on task list refresh, outside the model sandbox. Limit network reads to configured origins and forge CLIs, subject to Privado. Fetch only the default tracking ref.
- Keep the last known task tip for deleted branches. Prefer merge evidence over closure. Keep closure separate from worktree lifecycle. Default new fields for older records.
- Compare commits by ancestry, stable patch IDs and changed files. Store the task tip and time of detection, as for existing forge merges: a rewritten history need not have a single identifiable merge commit. Use the existing completed column with specific badges.

## Risks / Trade-offs

Missing history can prevent proof after deletion. An unrelated change can produce identical files. Keep the task tip for cleanup and never run cleanup during detection. The optional CLI lookup matches PR heads by commit across branch names and limits each refresh to 1,000 GitHub or 100 GitLab results. An open request takes precedence over a closed one for the same commit.
