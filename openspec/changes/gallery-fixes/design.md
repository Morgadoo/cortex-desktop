## Context

Agent tags bypass the project ownership checks. Code drafts can reach the ordinary send path.

## Goals / Non-Goals

Use the same controls on Linux, macOS and Windows. Keep existing storage and permissions.

## Decisions

Share project assignment in the pages layer and use project agent IDs throughout. Gate Code sends before draft consumption. Use existing webview formatting, translation and clipboard helpers. No new command execution, file access or model permissions.

## Risks / Trade-offs

An agent save and an ownership move can fail independently. Report errors and retain authoritative ownership. Historical replies may lack price data.
