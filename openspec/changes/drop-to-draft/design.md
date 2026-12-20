## Context

HomeView names the agent, but the shared composer uses the same home slot for all new chats. File processing may invoke transcription or import.

## Goals / Non-Goals

Keep file choices reversible and specific to a recipient. Leave scheduling, access grants and storage formats alone.

## Decisions

On Linux, macOS and Windows the webview uses DOM file drops and native keyboard controls. Stage browser File handles or project library/document IDs in memory. Use the same agent ID for navigation and draft ownership, independent of display names. Reuse removable chips. Resolve files only on explicit Send through existing attachment readers and document IPC; never import into a project or grant a folder. Keep existing model and sandbox approvals.

The Rust turn engine expands project document references through the library classification gate on each request. The stored chat contains the reference only. Missing documents follow the existing unavailable-reference behavior.

## Risks / Trade-offs

Local files can disappear or the view can change during preparation. Abort the send on local read failure or a changed destination. Session-only handles do not survive restart.
