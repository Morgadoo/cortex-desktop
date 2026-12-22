## Context

`cortex_store::partials` already keeps the streamed text of a running reply, sealed like the chat, and the window already shows it with a card to continue.

## Decisions

- One checkpoint per model call, in its own file: it saves when about a paragraph has arrived, and on a one-second timer while there is text not yet saved. The timer is a branch of the stream's `select`, so the stream is never waited on.
- Whether the chat is temporary is read from the saved conversation, once, at the first save. A conversation that cannot be read is treated as temporary.
- The failure record stores the model references, not names. An older record has none, and the picker then marks the chat's model.

## Risks

- Reasoning and a tool call still being written are not kept. Steps already finished are in the conversation.
