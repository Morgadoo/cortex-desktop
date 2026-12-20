## Context

Local servers already advertise loaded models. The OpenAI provider accepts a base URL and custom IDs but requires manual entry.

## Goals / Non-Goals

Reduce initial scrolling and entry errors across all desktop platforms. Preserve schema levels, existing local discovery and manual controls. No shell, file access or agent actions are introduced.

## Decisions

Use the existing OpenAI provider for compatible gateways. A thin IPC command delegates to the Rust models layer, checks egress and requests the model list only on click. Bind saved credentials to the saved endpoint. Keep selections in the webview settings layer until Save. Use native disclosures, existing hardware recommendations and a shared progress indicator for speech and catalogue downloads.

## Risks / Trade-offs

Some servers omit the listing route; preserve manual IDs and show an inline failure. Discard stale responses after endpoint changes. Keep category state when rendering progress, support reduced motion and verify theme contrast.
