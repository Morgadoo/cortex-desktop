# Proposal

## Why

P0, protection of the optional `media-extra` feature (R8, `feature-media-extra`, R8.8). An animation is a web page or a Python scene written by a model and drawn by a program on this computer. It is code, so it needs the protection the chat's code runs already have (R1), and its renderer is a download that belongs under the egress gate (R5).

## What Changes

- `make_animation` goes through the same gate as `run_code` in every approval mode, with the same card, review and "Always allow".
- Where bubblewrap exists, the render runs in the sandbox with no network, and sees only the animation's own folder, the renderer and the system's programs.
- HyperFrames and the browser it draws with are downloaded in a separate step, from a lock file with checksums, after the egress gate allows it. The render that follows is always offline.
- With Privado on, nothing is downloaded and nothing is rendered outside the sandbox.
- The tool tells the model that nothing loads from a web address, which fonts are built in, and where to put pictures and sounds. It also offers `webm`, which needs no H.264 encoder.
- `docs/network.md` lists the download, and `scripts/check-network.py` notices a package runner (`npx`, `uvx` and similar).

Out of scope: a new policy or setting for approvals, renderers inside the Podman workbench, a sandbox on macOS and Windows, access to the graphics card, installing ManimGX, and other programs started by a package runner (local MCP servers, coding agents from the ACP registry), which `docs/network.md` describes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `chat/media-extra`: how an animation is approved, isolated and kept off the network.

## Impact

Rust: the animation tool, the sandbox module, the turn's approval of code, and one egress purpose. Window: the approval card's question and code, one refusal sentence, with five translations. New files: the lock file of HyperFrames 0.9.66. No new dependency of the app, no new setting. A page that loaded a picture, script or font from a web address no longer gets it; the model is told so. Verified on Linux. macOS and Windows have no sandbox for this and ask every time; their check is deferred by the owner's decision of 22 December 2026 to work on Linux only for now.
