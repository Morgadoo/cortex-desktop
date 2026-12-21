# Design

## Context

`media::image_model` uses the enabled vendor and key even when `client` sends to a different address. The same choice reaches the tool definition and Settings. A Linux loopback reproduction with a chat-only provider recorded the public default at `/v1/images/generations`; an HTTP 404 produced the same `File Not Found` card. That does not identify whether the original server lacked the route, the model or permission.

## Goals / Non-Goals

Give image mode a safe setup path without blocking ordinary chat or affecting speech, video, or image uploads. Reuse advanced Settings rather than creating another provider registry. Do not send a probe, try another account or infer capabilities from `/models`.

## Decisions

- Rust chat multimedia layer: compare the normalized configured API root with the catalog root, not a prefix, substring or the provider ID. Treat an override including a path prefix as custom. Preserve vendor priority without silently skipping a custom primary to send to another cloud. Respect a valid explicit choice or the sole configured local image server. When a chosen provider changes addresses, invalidate the old image choice. Do not convert an inferred default into an explicit choice on unrelated saves.
- In the webview Chat composer, check local `chat_media_models` before preparing files or sending an image directive. Reject stale results, preserve all chips and text, and offer `openSettings('model', 'images-and-voice')`. The existing advanced card should explain how to supply the server's actual image model. Use the same behavior on Linux, macOS and Windows.
- In the chat engine, derive a stable failure from the structured HTTP status, never from untrusted server instructions. A missing route/model disables the tool for the remaining turn, including subsequent model attempts. Handle parallel requests and batches without retrying a known failure. Allow a new user request after correction. Use safe localized cards for old and new failures; keep copying the description available. A missing input reference is a separate error.
- Existing approval, Private, egress, credential and workspace checks still apply. The model cannot select a destination or supply a replacement key. No new command execution, file access or external service. No changes to the approval sandbox.

## Risks / Trade-offs

- Servers that happened to accept a guessed default need one explicit choice → explain the field and preserve exact aliases, including retired public names.
- A server might return 404 for authorization → say the service or model is unavailable, not that it never supports images.
- Divergence with attachment and receipt work → recheck the resolved endpoint, privacy gate and draft on the combined tree. Use an isolated fake endpoint for Linux and retain native WebView checks as pending on the other platforms.
