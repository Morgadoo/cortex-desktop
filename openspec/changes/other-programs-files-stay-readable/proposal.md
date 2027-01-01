## Why

With encryption on, each start also encrypted files that other programs keep in the data folder: the browser profiles of agents, their homes with installed packages, installed coding agents and the trace database. Those programs could not read them afterwards. A link among them also locked the whole profile. And a data folder that the app had refused, or could not prepare, was still opened with the key or used. Found in the review of 2026-12-30 (desktop 7 and 10). Roadmap phase: R8 (robustness), maintenance of V1.2.

## What Changes

- Files of other programs stay as those programs wrote them. What an earlier Cortex encrypted is opened again, a database together with its log, and never over a newer file.
- What Cortex writes itself beside them stays encrypted.
- The words given with a rating leave the plain statistics, with encryption on and when their chat is deleted.
- Settings says what is not encrypted.
- A folder that the app refuses is not opened with the key. The app does not start on an old folder that it could not set aside, nor on one that it could not mark with its version, and says what to do.

## Capabilities

### Modified Capabilities
- `settings/data-encryption`: which files stay plain.
- `settings/data-folder`: when the app does not start on a folder.

## Impact

`cortex-store` (`at_rest`, `data_folder`), `cortex-traces`, the start of the app, one text in Settings, two dialogs, five translations. `encryption.json` gains an optional field. No new network call.

## Out of scope

Encrypting browser profiles and homes of agents in another way, such as a folder that is open only while they are used.
