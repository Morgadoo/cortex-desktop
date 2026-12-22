# Design

## Context

Step two filters the list to checkable cloud services. Its existing check reads the saved address, not an address typed in the wizard. Settings already has model discovery, and the model layer has a direct, no-redirect client for listing models. The OpenAI slot can have a previously configured address even when disabled.

## Goals / Non-Goals

Let someone set up a keyed compatible server and use a selected model in their first chat. Do not silently replace an existing destination, change the normal provider flow, add a fifth step or assume every compatible server accepts every OpenAI model ID.

## Decisions

- In the webview's welcome page, add a distinct option immediately after OpenAI, not another vendor. Only that choice exposes a labelled base URL, a masked key and model selection. Show the receiving host, not an OpenAI link. With a saved override, name the actual destination even for the retained provider choice.
- Keep validation, selection and cancellation rules in the webview core layer. Disable repeat submissions and invalidate a pending check on Back, Escape, Skip, input or service changes. Clear the secret when the destination changes. Capture the canonical destination and key for a single check; do not save a result for a different visit or configuration.
- Use a token-free model listing in the Rust model layer through a thin command adapter. Require an explicit nonempty URL and fresh key for this path. Validate before network access: HTTPS, or HTTP only on loopback; reject embedded credentials, query, fragment and malformed addresses. Preserve path prefixes and normalize the API version consistently for listing and Chat. Use the existing egress gate, timeout and direct no-redirect client. Do not consult stored/environment keys or fall back to OpenAI.
- Use the checked list to choose a model, keeping a single clear primary action at each stage. Never choose a different vendor's default for the first message. Keep existing custom models for an unchanged destination. Before changing an existing configuration, explain that the OpenAI slot is shared and require explicit replacement. Save through the existing provider/keychain boundary only after a successful check and confirmation. Keep credential errors distinct from connection errors; never include the key or raw server response in diagnostics.
- Same UI and command contract on Linux, macOS and Windows. No shell, file access or agent action. The explicit check authorizes only the described request. Test the real Linux webview with loopback fixtures, leaving other OS keychain and layout checks to native verification.

## Risks / Trade-offs

- A server without a model-list endpoint cannot be verified this way → explain how to use manual Settings rather than issue a paid completion or save an unchecked key.
- Gateway keys and official keys share a settings slot → show the actual recipient and invalidate stale results rather than copying keys between services.
- Long forms can hide navigation → keep the existing scrollable body and fixed actions; verify narrow screens, keyboard and RTL.
