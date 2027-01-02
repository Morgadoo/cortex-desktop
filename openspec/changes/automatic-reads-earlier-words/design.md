## Context

The reviewer only adds cards. The fixed rules decide first, and nothing it says removes a card of theirs. So earlier words can only add a question, or keep the reviewer from adding one.

## Decisions

**8,000 characters.** The rule of the first round took the smallest size that passed, which was 2,000. 8,000 was chosen after seeing its results, because nearly all that 2,000 and 4,000 missed were conditions that no longer fitted. A second round with its own rule confirmed it on new cases, ten of them at drawn distances: 2,000 missed 13 of 28 with each model, and 8,000 none. One message takes at most a quarter; of a longer one the beginning and the end stay. The size is one constant, and stored examples keep the text as it was measured.

**Who wrote a message is said by the window.** Saved chats did not tell a routine, a messenger, another agent and the person apart. `own_words` holds the place of each message that the person wrote in the app, and whether it was for a model on this computer. No request that is read can set it: only the window's commands `chat_send` and `chat_steer` do, and not for what a project hands to an agent. A message without the mark is left out, so those from before this change are too. An edited message is what it was before. A text changed by a hook does not count.

**A text put in the box by the app or by a link never counts,** however the person changes it, until the box was empty. Comparing the two texts would leave a stranger's sentence standing between the person's words. The mark is kept with the draft, without its text. Words of the app around a message, files, references and quotes are taken out.

**What others wrote in between.** The reviewer does not see a message that nobody vouches for, which may take back an earlier permission. When there is one after the first of the person's words, a step that passes with the earlier words is checked again without them, and both have to pass. Conditions still count. This costs a second check in such chats.

**Where they may go.** They pass the doors of the latest message: a reviewer elsewhere is not used with Private on or after the chat read something confidential. The filter goes over each message before it is cut, so that a cut does not uncover half of an address, and then over the whole. Words for a model on this computer are for a reviewer here only.

**Layers.** The text is in `cortex-kernel`, the marks in `cortex-store`, and `turn/engine/earlier.rs` joins them. Approval and the sandbox do not change.

## Risks / Trade-offs

- What does not fit, or is no longer in the chat, is unknown to the reviewer, which then decides as before.
- A text that the person pastes counts as theirs for the app. The reviewer is told that pasted or quoted text gives no permission.
- A message that waited in the queue while Cortex closed is not marked.
- A check reads more: in long chats 2,689 tokens on average with one model (421 before) and 1,927 with the other (194 before).
