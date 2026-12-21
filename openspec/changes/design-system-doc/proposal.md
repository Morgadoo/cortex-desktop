# Proposal

## Why

R8.29, report 04 §2 and L5: Cortex has a shared component library and token checks, but agents have no single guide for choosing controls or checking interaction parity. A token pass cannot prove that a label names its input or that tab navigation works.

## What Changes

Link a reusable design guide and a rendered specimen of existing components from the agent entry point. Align field and tab behavior, and use one reviewed terminology source for the guide and translation prompts. Preserve the current look. A new theme, framework, production gallery, wholesale layout rewrite and settings migrations are out of scope.

## Capabilities

### New Capabilities

### Modified Capabilities

- `ui/accessibility`: Associate shared field labels and hints with controls and make shared tabs keyboard operable.

## Impact

Shared webview helpers and consumers on Linux, macOS and Windows, agent documentation, offline UI tests, the translation script and local glossary. No new dependencies, remote requests, credentials or user settings.
