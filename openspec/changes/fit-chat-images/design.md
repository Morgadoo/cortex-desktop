# Design

## Context

See proposal.md. The composer uses FileReader directly for paste but checks file size first in `addFiles`. The Rust turn layer currently estimates decoded bytes without accounting for base64 padding. The webview policy allows data images but not blob image URLs.

## Goals / Non-Goals

Prepare one bounded, reusable image for both the chip and the request, in simple and advanced modes. No image editor, extra model call, animation conversion or increase to request limits.

## Decisions

1. A shared webview Chat composer helper prepares only the File objects explicitly given through paste, drop or the picker. Use native browser bitmap decoding and canvas encoding on Linux, macOS and Windows instead of sending the oversized original through IPC or adding codecs. No network, external command, path access, permission, CSP change or model action. Preserve pasted images' exclusion from recent files.
2. Bound source bytes (64 MiB), pixel count (48 megapixels) and dimensions before decode, serialize preparation, and clean up bitmap/canvas resources. Recognize PNG, JPEG, WebP and GIF, including animation markers. Pass through small inputs and in-budget animations. Reject over-limit animations rather than silently sending a single frame. For large stills (over 4 MiB or 2560 pixels on the long edge), try a proportional copy up to 2560 pixels, prefer PNG for screenshots and transparency, use high-quality JPEG for photos, then shrink progressively if needed. Keep the smaller valid representation when resizing would inflate a compact input. Check actual encoded MIME and bytes, not a quality estimate.
3. Keep removable pending or failed chips in the originating attachment list rather than silently dropping a file. Block submission until resolved; recheck attachment identity after awaits and before sending. Use the same prepared bytes for preview and the request. Keep the existing backend guard independent of UI preparation, counting base64 padding correctly.

## Risks / Trade-offs

- Dense text or alpha loss → retain full frame, avoid needless re-encoding, use lossless transparent output and inspect a real WebKit preview.
- Resource exhaustion or decoder differences → bounded input and retries, local failure with a translated recovery action and no attempted send. Test WebKitGTK directly; distinguish CI compile coverage from native checks on macOS and Windows.
- Concurrent R2.24 attachment receipts → check both branches together before merging. Do not change media consent or recipient selection.
