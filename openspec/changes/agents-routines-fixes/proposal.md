## Why

R3.33, 20 December playtest #1, #2, #7 and #8. The wizard can save the request to create an agent as its recurring task. People also need to see what will run and how to unblock it.

## What Changes

Separate the work from the creation request, check required connections before execution, summarize approvals, simplify provider setup and lead the agent page with purpose and readiness.

## Capabilities

### Modified Capabilities

- `agents/schedule-runs`: execution and missing connections.
- `permissions/approval-risk`: readable details.
- `connections/email-setup`: simple provider form.
- `agents/create-wizard`: task text and agent overview.

## Impact

Shared Rust runner and TypeScript interface on Linux, macOS and Windows. No new services. OAuth and undocumented item #19 are out of scope until requirements are available.
