## Decisions

**One page, not a banner.** With encryption on, nothing can be read or saved while the key is missing. Every control of the interface would fail or show an empty list, so none is shown. The page is drawn before anything else and nothing else starts.

**"Try again" starts Cortex again.** The search index, the trusted tools of the assistant and the migrations are read only at start. Unlocking in place would leave what was read as empty in memory, where a later save could write it over the real data. The key is only checked against the files; the new process uses it. With encryption off nothing but artifacts was locked, chats may be running, and the retry in place that already existed is kept.

**Four causes.** `LockReason` gains the key that is not there and the key that does not open the data. Some password managers answer "nothing found" while they are locked, so the first thing asked for a missing key is to open them.

**No way to give the data up.** The page does not offer to start with an empty Cortex: that belongs to "erase everything", which is a proposal of its own.

**Asking alone.** The page does not ask the keychain by itself: each question can open the system's password dialog over what the person is doing.
