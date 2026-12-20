## Context

The Changes panel switches between working files, commits and restore points. The selected diff alone cannot establish that the worktree is clean.

## Goals / Non-Goals

Keep the existing panel, comments, forge approvals and row layout on Linux, macOS and Windows.

## Decisions

Read working state independently of the visible diff. The webview drafts a title locally and uses existing comment and explicit save actions. The toolkit checks the worktree again before either integration path. Keep Git identity scoped to the process and preserve sandbox and staging restrictions. No new service or model call.

## Risks / Trade-offs

External edits can invalidate a review. On failure, offer a fresh review without replaying a merge. Require explicit push for new local commits on a hosted task.
