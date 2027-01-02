# Design

## Context

The provider defaults can select a service implicitly. Wake detection and manual dictation both call `chat_transcribe`. Voice conversations call the same playback code as Read aloud.

## Goals / Non-Goals

Support explicit dictation, approved attachments and manual playback on Linux, macOS and Windows. Keep automation, wake settings and provider onboarding outside this change.

## Decisions

- Settings layer: add independent Mistral choices to the existing Voice fields. Preserve previous model selections. Use the discovery agent's Rust inventory for eligible IDs and preferred models per role, scoped to the enabled provider snapshot. Prefer Voxtral Mini 3.1 when eligible. Keep unavailable choices visible for correction.
- Commands layer: distinguish manual requests from unmarked and automatic calls. Keep existing confidential text, speech place, attachment destination and Private checks. Local wake recognition receives no permission to send.
- Multimedia layer: implement a Mistral adapter using the existing origin-bound chat key, egress checks before credentials, a validated API base and no redirects. Reject overrides and missing credentials. No additional key, shell commands, filesystem tools or model actions.
- Request only preset metadata on demand. Follow opaque page tokens with cycle and size limits. Use slug or ID and show languages. Send recordings directly as multipart and request MP3 with `voice_id`. Bound both wire and decoded audio and validate MP3 before playback.

## Risks / Trade-offs

Stale inventory or a missing voice requires reselection. Fail closed without retrying another provider. Avoid logging request content and provider error bodies. A `pt` tag makes no regional accent guarantee.
