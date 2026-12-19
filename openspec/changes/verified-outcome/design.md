## Context

The engine sees tool results before truncation. The board counts changes since the task base, which can include earlier turns. Routine reports already use the saved run problem.

## Goals / Non-Goals

Use the same decision on Linux, macOS and Windows. Preserve limits, cancellations, tool failures and older records. Do not execute model text.

## Decisions

Collect the last recognised test exit from actual shell results; a run with no exit code (timed out, refused) clears an earlier pass. Compare the task worktree at the turn boundaries and name the changed paths. Only source files need a test: documents, settings, data and images do not. Pass the reason to the existing task and routine recording paths. Keep the cumulative diff for review.

An empty answer, an announcement, a tool call written as text and failing tests use Needs you. Code edits with no recognised test run stay To review with the note "No test was run.": a repository may have no tests, and tests run by an agent program, a worker or a background command leave no exit the app can read, so a missing run is not treated as a failure. A limit stop or the stuck guard ends the turn as stopped, so the limit's own state wins. A cancel is not a failure.

A tool call written as text is the model's call markup, or JSON or `name(args)` that names a tool offered in this turn. JSON naming no offered tool is an ordinary answer. An announcement is a single short sentence that starts with a first-person intent ("Let me", "I'll", "Vou", "Je vais"…) followed by an action verb, or that ends with a colon or an ellipsis; "Let me know…" is not one. Agent programs (Claude Code, Codex, ACP) run their own tools, so only their answer is checked.

Live runs keep an optional reason; blocking reasons end them stopped, a missing test run ends them done. Headless reports end `unverified` with exit code 4 for blocking reasons, and `untested` with exit code 0 for a missing test run. The benchmark kit records the exit code in its log and reads `ending` from the report, so neither breaks its measurements. Routine history keeps its unsuccessful status with a structured problem; a missing test run is noted in the report but the run counts as finished. Older records omit the reason.

## Risks / Trade-offs

Announcement and test command recognition are heuristic. Prefer a narrow match: a false Needs you on finished work costs more than a missed announcement. Piped test commands (`cargo test | tail`) report the last program's exit and are not counted. A simultaneous edit in the same worktree may also count.
