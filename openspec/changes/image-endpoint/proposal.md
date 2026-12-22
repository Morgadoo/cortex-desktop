# Proposal

## Why

R2.24b (report 04 §§1.3–1.5, 21 December test): a working chat connection was treated as proof that a custom server could generate images with OpenAI's default model. Three attempts returned “File Not Found”, even though the user had supplied a description, not a file.

## What Changes

- Reserve provider defaults and automatic image model substitutions for the provider's own endpoint. Keep explicit compatible image models and local image servers.
- Check the existing media settings locally before sending an explicit image request. Keep the draft and link to the image setting if a choice is needed.
- Describe a missing route or model without displaying server responses or repeating unsupported calls during the turn.
- Out of scope: new providers, automatic service probes, changing speech or video, uploading attachments, migrations and guessing an image model from its name.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `models/media-defaults`: distinguish the address from the provider slot when resolving image defaults, preserve compatible aliases and handle unsupported generation in Chat.

## Impact

Rust media resolution, provider settings, the turn's image tool, Chat composer, image cards and advanced model settings on Linux, macOS and Windows. No additional network dependency or credentials.
