# Design

## Context

The artifact store is always sealed. At start the app reads its key from the keychain, or makes one on a fresh profile. If that fails the store refuses to save for the rest of the process, while ordinary chats still work with the encryption switch off. The refusal reached the model as a tool error it could not fix, and the general loop guard reacts only at the sixth identical call; a new title each time makes the calls differ. The stop causes, the stop key and the "Continue" card come from `loop-guard-v2` and `turn-limit-details`; the keychain texts from the provider settings.

## Goals / Non-Goals

**Goals:** one error per cause, one way to go on, exactly one saved version after the repair, no write in the clear.

**Non-Goals:** automatic retries, a keychain setup assistant, a new error vocabulary, other tools' failures.

## Decisions

1. **The guard counts outcomes, not arguments** (`chat/turn/engine/canvas_guard.rs`, layer 2). It matches the handler's two fixed sentences on the first line of an error result. A locked store stops at once, since the model can do nothing about it. Missing content stops at the third attempt in a row, because the reply tells the model which field to use and a retry often works. The last canvas result of a batch decides, so a batch that ends in a save goes on. *Alternative:* lower the general guard's threshold; that would stop legitimate repeated reads.
2. **A `storage` stop reason beside `loop`.** Both are resumable and halt the turn, but only `storage` depends on the keychain. Calling it a loop would count it as a stuck model in the headless report and tell the overview the wrong cause. `limitText` names both, so Today, the board and Activity agree with the chat.
3. **The reason is said once.** The turn's last message has the cause and what to do. No notice is added, and the card below has only Continue: raising a turn limit fixes neither stop. The saved text stays true after a successful retry because it does not say "press Continue".
4. **The lock remembers its cause** in the state the store already keeps (`LockReason`), set by the app from the keychain's diagnostic with the classifier the provider settings use. The diagnostic itself is never shown. The Linux journey showed that with no default collection the lookup already fails, before any write, so the classifier accepts both. *Alternative:* read the keychain again when the tool runs; that can open a system dialog during an unattended run.
5. **The retry belongs to an explicit action**: a send, Continue or a provider save, before a turn is reserved. `chat_send` stays synchronous, because the page relies on the next command seeing the new turn; when storage is locked it refuses with a code, and `api.send` runs the asynchronous `chat_retry_storage` once and sends again. It takes the same profile lock as the start, reads the existing key or makes one only on a profile with nothing sealed, and finishes even if the request is cancelled. While it runs, the ordinary writes the profile already allowed stay allowed, so other chats can save. If the whole profile is locked the send is refused with the cause and the draft returns; otherwise a local chat or a provider without a key goes on without a keychain.
6. **Continue checks first.** For a `storage` stop, `validate_resume` refuses with the cause known now while the key is unavailable. No request is sent and the button works again. The card now reports a refused Continue: it relied on a message that `api.send` never showed, so every refusal was silent.
7. **The window trusts only a receipt.** A canvas card needs the saved id and version. A title with line breaks, markup or more than 240 characters is not shown.

No command runs and no new file is read. The model's rights do not change: `canvas` still saves only through the store. Content sent as a title is never executed.

## Risks / Trade-offs

- [The keychain has no key for data that needs it] → nothing is replaced; the text still says the keychain is unavailable, which is imprecise. A recovery flow for a lost key is separate work.
- [A person who dismisses the unlock dialog sees it again on the next send] → one per explicit send, none from the model.
- [The guard depends on the handler's sentences] → both are constants shared by the handler and the guard.
