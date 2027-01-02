## Context

The calls of a step are saved before they run, and their results after all of them have ended. Stop drops what is still running.

## Decisions

**A call's result is kept as it ends.** Each call of a step writes its result in a place of its own (`Made`). Stop drops the calls that go on and leaves those results.

**The gate says when a call begins.** `cortex_tools::progress` has one mark for each call, in a task-local value as the activity log's. It is set once, at the last gate: by the registry for a connector's tool, whose own card can come after the chat's, and by `tools::admit` for the app's own tools. Without the mark nothing was done. Work before the gate (a person's own hook, a look at a page's address) is not the call's.

**What only reads is what the app already knows to.** The engine's own list, the reader of commands, and the "read only" of a connector whose word is believed. All else counts as acting, and so does `delegate`, whose workers can act.

**After Cortex closed, nothing tells a running call from one that waited.** The sentence says that it may have done nothing, part or all.

**The missing results are added to what is sent and shown, not to the saved chat.** Times, notes, ratings and the summary count messages by their place, which a new message in the middle would move. So chats saved before are covered as well. The calls of the last message are left open while a reply is being written, here or by another program on the same profile.

**Words.** The model's sentences are in `stopped.rs`. The window knows them by their beginnings and has its own short text, which is translated. A test reads the sentences from the Rust file.

**Layers.** `stopped.rs` is in `turn`. `progress.rs` is in the `cortex-tools` crate, where the registry needs it. Approval and the sandbox do not change.

## Risks / Trade-offs

- A call that waits for a person's own `before_tool` hook at Stop is told as not started, although the hook may have done something.
- A tool whose connection was removed counts as acting.
