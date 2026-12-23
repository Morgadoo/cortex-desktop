## Why

R8.49. When the key of the encrypted data is missing, Cortex looks like a new installation: "No chats yet", and Settings opens to ask for an AI service. A person then believes that their chats are gone and starts over, or deletes the folder. The data is all there. On Linux the most common cause mends itself: the keychain is still locked just after the computer starts.

## What Changes

- While everything saved is locked, one page takes the place of the interface. It says that nothing was deleted, why the data does not open and what to do, with "Try again". There is no sidebar, new chat or welcome.
- The causes are told apart: the keychain does not answer or is locked, there is no default keychain, the key is not in the keychain, or the key does not open the data.
- With "Encrypt data on this computer" off, chats work and only artifacts are locked: their page says so in place of "No artifacts yet".
- No other key is made while a backup in the data folder, or a folder set aside before v1, needs the missing one.
- While the key is missing, old records of live runs are not deleted, and a data migration waits.
- The dialog of a reset that could not finish is in the interface's language.

## Capabilities

### New Capabilities
- `settings/data-lock`: what Cortex says and refuses while its encrypted data has no key.

### Modified Capabilities
- None.

## Impact

`cortex-store` (`at_rest`, `data_folder`), `chat/storage/at_rest.rs`, two commands, the start of the interface, the artifacts page and five translations. No stored format changes. The same on Linux, macOS and Windows; only Linux was tried.
