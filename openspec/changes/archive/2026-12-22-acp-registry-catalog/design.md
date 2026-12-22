## Context

The Code home ACP card already manages custom launchers, which the model layer resolves for tasks.

## Goals / Non-Goals

Keep discovery local. Do not bundle software or change the task runner.

## Decisions

The models layer validates the official feed behind the egress gate. IPC accepts a selection from the last catalogue, never an arbitrary download URL. Use fixed package runners and restricted arguments on Linux, macOS and Windows. Verify the host binary download before publishing only the selected executable in private app storage. Reuse the ACP store and reload models.

## Risks / Trade-offs

External agents run outside the sandbox. Show the source and risk before confirmation. Package runners fetch on use and enforce their own integrity checks. Reject unsupported distributions. A digest from the registry cannot protect against compromise of the registry itself.
