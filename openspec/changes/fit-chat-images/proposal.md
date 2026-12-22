# Proposal

## Why

R2, follow-up to R2.24 (report 03 §3.2, owner test on 21 December): a large pasted screenshot can fail the entire turn after Send, while the picker and drop handler reject the same file immediately. People should not need an image editor to ask about a screenshot or photo.

## What Changes

- Prepare a smaller copy locally and automatically for large still images, whether pasted, dropped or selected. Keep small images intact and never edit the source.
- Preserve readable text, aspect ratio, orientation and transparency. Show the prepared attachment before sending and indicate when it changed.
- Keep the draft editable and explain unprocessable inputs before any request. Never silently omit a failed attachment or substitute one frame of an animation.

## Capabilities

### New Capabilities

- `chat/image-attachments`: local preparation, size limits and draft safety for Chat image inputs.

### Modified Capabilities

None.

## Impact

The webview composer, the existing Rust image size guard and their tests, translations and private Linux journeys. No new service, dependency, file permission or migration. Out of scope: raising the six-image or 8 MiB limits, changing provider limits, image generation, resizing originals, video extraction and animation transcoding.
