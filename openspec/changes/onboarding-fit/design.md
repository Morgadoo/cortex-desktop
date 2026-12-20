## Context

The catalogue pins files by hash. Each download has one precision. Device detection and provider settings already exist on Linux, macOS and Windows.

## Goals / Non-Goals

Rank real downloads offline. Do not fetch variants or change the profile router.

## Decisions

Use a pure Rust module in the chat models layer. Estimate decode from bandwidth or backend constants and active parameters, but reserve memory for all weights. Keep the theoretical precision ceiling separate from the pinned file verdict. Reuse existing hardware detection and explicit download actions; no new commands, file access or model permissions.

The webview settings layer reuses saved service metadata and the existing Private action. Display service names and payload categories only. Welcome shares the catalogue download controls.

## Risks / Trade-offs

Memory changes and speed depends on drivers. Mark speeds as estimates and avoid claiming fit without memory data.
