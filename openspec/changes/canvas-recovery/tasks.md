# Tasks

## 1. Unlock again on an explicit action

- [x] 1.1 Keep the cause of the lock in `cortex-store` and try the keychain again before a send or a provider save. Test a missing default collection, two requests at once, a missing key, a wrong key and other profiles.
- [x] 1.2 Keep ordinary writes during a retry, and let local chats and providers without a key work with no keychain.

## 2. Stop once and resume once

- [x] 2.1 Stop at the first locked save and the third call without content, with the `storage` and `loop` reasons. Test the model requests, the saved cause, a corrected call and a batch that ends in a save.
- [x] 2.2 Refuse Continue with the current cause while the store is locked; test that one Continue after the repair saves one version.
- [x] 2.3 Show one card per failed artifact, only confirmed saves as created, and the same reason in the task lists. Translate the new strings into the five languages.

## 3. Verify

- [x] 3.1 Add the `canvas-recovery` Linux journey with a private bus and keyring: no default collection, no service, repair, Continue, restart, and three empty attempts. Save before and after images. The macOS and Windows checks are deferred by the owner's decision of 22 December 2026.
- [x] 3.2 Run the checks listed in CONTRIBUTING.md under "Before you push" and record the results in `track.md`.
