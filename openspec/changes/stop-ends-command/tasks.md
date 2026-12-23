## 1. The first test

- [x] 1.1 Test that a command stopped while its sandbox is being made leaves nothing, by the time limit and by a stopped turn.

## 2. The keeper

- [x] 2.1 Add `Keeper` for a sandbox: its group, the gate, the held process, the end after a crash. Test a stop and a crash at each step between the start and the first instruction of the command.
- [x] 2.2 Add `Keeper` for a container: its companion and the order in which the container is removed.
- [x] 2.3 Let the empty `.git` of a folder go with the keeper's own watch.

## 3. Every isolated command has one

- [x] 3.1 The shell tool, in bubblewrap and in Podman.
- [x] 3.2 Background commands: Stop, a review that waits for them, and quitting.
- [x] 3.3 The last lines of a background command are there when it is shown as ended.
- [x] 3.4 `run_code`, also in the workbench, and animations.

## 4. Checks

- [x] 4.1 Stop 540 commands under load, at nine moments, and look for what is left. Measure the cost for each command.
- [x] 4.2 Look at what the person sees after Stop.
- [ ] 4.3 Run the checks in CONTRIBUTING.md under "Before you push".
