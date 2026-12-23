## Context

Two things can happen to a message written during a turn. Enter gives it to the engine (`chat_steer`), which adds it to the conversation before the next model call. Alt+Enter puts it in the window's queue (`chat/queue.ts`, saved in local storage), which sends one message as each turn ends. Code tasks and the review comments use the same queue. Only the first kind was lost: the engine and the page kept it in memory.

## Decisions

**One place for what waits.** The queue's saved record also holds the guidance on its way, with the moment it was sent. The live reply draws its notes from it. Nothing new is stored elsewhere, and the queue's existing controls serve both kinds.

**The page lets go only when the conversation is saved.** The engine saves the conversation with the guidance before it emits `steered`. When the turn ends, the engine drops what it did not take, so a later turn cannot send it a second time; the window has it.

**Trouble pauses the queue.** The queue already had a paused state, saved and visible. A failure, a stop, a limit or an unknown outcome now sets it. The alternative, sending again after the next good turn, would send words written for a task that never finished.

**A window that opens does not know what was delivered.** It compares what it kept with the saved turns, by text and time, and only once no turn runs in that chat. What it cannot match waits for the person: a possible repeat they can see is better than a loss.

**How a turn ended is one field.** `unanswered` is set to "closed" when a turn starts, and replaced when the turn stops or fails. It counts only while the chat still has the same number of messages, so an answer or an edit ends it without a clean-up. Chats from before this change have no field and keep the old sentence.

**Typed text is saved on a short timer.** Drafts were saved only when the box moved to another chat. The timer starts at the first change and is not put off by more typing, so at most half a second is at risk. Each new-chat box, a project's or an agent's too, counts as temporary while the next chat is.

**A temporary chat's own file is unchanged.** Once sent, its conversation is still a file in the profile until the next start, when it is removed, because a running turn needs it. This change is about the text the window keeps.

## Risks

Two windows can show the same chat. Each saves only the chats it changed. If both send the same queued message, the engine accepts one turn and the other message returns to the queue.

The stored reason is the text the card already showed, kept in the same file as the chat.
