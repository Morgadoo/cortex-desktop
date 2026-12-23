# Proposal

## Why

R13.4a (19 December review §5, item 1, F10/F11) follows up R3 Code and R6 Agents. In an isolated Linux restart, the task kept its cost stop but Activity showed both “Needs you” and “Completed” for the same work, while Today did not say which limit stopped it. A monthly stop also omits the amount available to the turn.

## What Changes

- Keep one actionable state for the stopped attempt across restarts. Explain the cause in the task lists and keep the original limit and actual or estimated spend in the conversation, distinct from the next turn's limits.
- Identify the exact attempt, not a title or a time range, so a stopped window turn cannot reappear as a successful outside run. Preserve other attempts, including real terminal activity.
- State the monthly allowance remaining at turn start, not the agent's full monthly budget. Keep the link to the agent instead of Continue for this stop.
- Check the result in two separate app processes on the same isolated profile. No changes to prices, thresholds, permissions, model selection, scheduling, or automatic sending. No migration or new setting.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `code/tasks`: distinguish a limit decision from failure and completion across the board, Today, Activity and the reopened task.
- `agents/run-budget`: preserve the amount that triggered a monthly stop in the saved notice.

## Impact

The engine, task result and window run registry, generated task types, activity row model, shared status text and five translations. Reuse the local test model. The same behavior applies to Linux, macOS and Windows; the two-process WebKitGTK test runs on Linux. No additional service, dependency or telemetry.
