## 1. Task commands

- [x] 1.1 Pass the parent mode and scope to workers and respect tool restrictions.
- [x] 1.2 Test offline Automatic, Ask, network, host execution and delegation. Keep the host gate on macOS, Windows and Linux without bubblewrap.

## 2. Review fixes

- [x] 2.1 Register worker background commands with the task's chat and stop them when the worker reports or is dropped. Test that a long command is listed and stopped.
- [x] 2.2 Tell a scheduled run why a network command did not start, without saying that the user declined. Test it.
- [x] 2.3 Keep a worker's grants with the task's chat. Test Plan mode and scheduled runs for workers.

## 3. Checks

- [x] 3.1 Update R3.27 and verify no translations changed.
- [x] 3.2 Validate OpenSpec and run the checks in CONTRIBUTING.md under Before you push.
