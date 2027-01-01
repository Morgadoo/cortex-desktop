## Why

An isolated command cannot change the `.git` of the folder it works in, because Git later runs what its hooks and settings name, outside the isolation. A repository deeper in that folder does not have this protection. For a folder added to a chat the app already asks before each command when another repository is inside. In a Code folder and in a code task it does not.

## What Changes

- In every folder that an isolated command can change, a command that is not known to only read asks first when another Git repository is inside. The card says why, in words the app already has.
- A yes covers that one command.
- With nobody there to answer, the command does not run.

## Capabilities

### Modified Capabilities
- `code/task-shell`: when an isolated command asks.

## Impact

`turn/tools/saved.rs` and one function in `tools/connectors/bash/place.rs`. No new text, setting or dependency.

This does not protect the repositories inside; it asks. Protecting them without a question is work for after v1.
