## Why

A review of the app on 2026-12-30 found five places where what the person approved, or what Cortex saved, was not held to closely enough: the permission of an app, the approval of a written tool, the folder a library mirrors, the copies that sync brings, and the files of an encrypted profile. Roadmap phase: R8 (robustness), maintenance of R5.10, R6.10, R8.3 and of encryption at rest; report 09 §11.2.

## What Changes

- A permission is given to the version of an app that is running, and holds for the later versions that still ask for the same thing. An app that changed asks again only for what is new in what it asks for.
- A written tool that Cortex cannot vouch for is kept, listed as waiting for approval, and says what to do. It is not offered to the assistant until then.
- A link inside a mirrored folder that leads outside of it is not followed. The same holds for the folders that sync reads and writes.
- Sync knows which copy came after which. An older copy changes nothing; when neither came after the other, both are kept and the person is told.
- In an encrypted profile a file that is not encrypted is refused until the person decides, and an encryption that did not finish is said in the window. Turning encryption on still works over plain files, and is finished at the next start after an interruption.

## Capabilities

### New Capabilities
- `permissions/written-tools`: when a tool written in Cortex counts as approved.
- `grounding/mirrored-folders`: what a mirrored folder covers.
- `settings/device-sync`: which copy sync keeps.
- `settings/data-encryption`: what an encrypted profile accepts, and how turning encryption on finishes.

### Modified Capabilities
- `artifacts/app-sandbox`: which version of an app a permission is for.

## Impact

`cortex-store`, `chat/toolkit/canvas`, `chat/toolkit/script_tools`, `chat/grounding/libraries`, `chat/storage/sync`, the bridge of apps, three cards in Settings and five translations. No new network call. The same on Linux, macOS and Windows, with the limits that the design names; only Linux was tried.

## Out of scope

The navigation of app frames on macOS, files with a second name (hard links), and the folder that Podman tasks share.
