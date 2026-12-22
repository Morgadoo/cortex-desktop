## 1. Engine

- [x] 1.1 Send `retrying` and `retryEnded` from the turn loop, with the reason, attempt and moment. Test a retry followed by an answer, the last failure, a switch to the backup model, Stop during the wait and an answer at once.
- [x] 1.2 Show a sub-agent's retry on its row and the chat's in the terminal. Test the row.

## 2. Interface

- [x] 2.1 Keep the retry on the live turn and show it in the existing waiting and status lines, Activity and Today. Test the count, a late window, recovery and the end of the turn. Translate the strings into pt, es, fr, de and ar.
- [x] 2.2 Add steps to the `everyday` journey with a test model that fails first, in light and dark.

## 3. Checks

- [ ] 3.1 Run the checks listed in CONTRIBUTING.md under Before you push.
