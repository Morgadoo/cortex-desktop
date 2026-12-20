## Context

Laya uses a dedicated processor sidecar. The default reader shares the chat server.

## Goals / Non-Goals

Support explicit selection on Linux, macOS and Windows without changing defaults or adding model permissions.

## Decisions

Use the existing models layer, pinned catalogue download and loopback System One reader. Confirm the download in the advanced card and display progress. Only the managed runtime reads the verified GGUF; the model answers choice questions and cannot run commands. Keep selection per computer.

## Risks / Trade-offs

The extra server costs memory. Match its model ID before use and let the local chat reader answer during startup or after a failed Flash request.
