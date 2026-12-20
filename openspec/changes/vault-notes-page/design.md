## Context

The vault crate already indexes paths and guards byte patches. The webview uses UTF-16 offsets.

## Goals / Non-Goals

Share Markdown safely on Linux, Windows and macOS. Exclude plugins and model access.

## Decisions

The chat command layer retains the native picker grant and watcher in session state. The vault crate checks relative paths including attachment reads. Library pages use generated IPC types and CodeMirror decorations over source. Keep original line endings for byte offsets. Only render local embeds as text or raster images.

## Risks / Trade-offs

Watcher events can race saves. Compare revisions and always let the vault verify the expected hash. Restrict embed expansion to one level to avoid cycles.
