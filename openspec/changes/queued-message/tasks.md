## 1. Engine

- [x] 1.1 Save guidance before it is announced as delivered, and drop what a turn did not take. Test both.
- [x] 1.2 Keep how a turn ended without an answer. Test a failure, a stop, a closed app, an answer, a refused send and deleted messages.

## 2. Interface

- [x] 2.1 Keep guidance with the queue, return it there when the turn ends and pause the queue after trouble. Test a failure, a stop, a limit, a restart, two windows and a temporary chat.
- [x] 2.2 Say what Enter and Alt+Enter do, and why a chat has no answer. Translate the strings into pt, es, fr, de and ar.
- [x] 2.3 Add two launches to the `draft-recovery` journey: a failed, a stopped and a temporary chat, then a restart in the middle of a reply.

- [x] 2.4 Save what is typed within half a second, keep a temporary chat's first message in memory, hide Resume while nothing runs, and show the failure of a chat opened again with the same card. Extend the unit tests and both launches of the journey.

## 3. Checks

- [x] 3.1 Run the checks listed in CONTRIBUTING.md under Before you push.
