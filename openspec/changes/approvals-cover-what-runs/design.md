## Decisions

- **`curl`'s options are read as `curl` reads them.** Case matters, a letter can stand in a group and a value can be glued to it. The reader keeps a list of the letters that take a value, so what follows one is not read as options. Long options count from any unambiguous beginning, and in doubt the command sends. (`cortex-kernel`, `approval/code_auto/sending.rs`)
- **The kernel asks the host where a path leads.** `reads_only_here` takes a function, as the rest of the reader does, so the kernel still does no I/O. A pattern stands for whatever is in its folder, so it reads without a card only when no link there leads out. An option that follows every link (`grep -R`, `find -L`) asks. The check is made for the decision; a program that swaps a file for a link in the moment before the command starts is not stopped by it.
- **A lasting note is an effect of its own, `Keeps`.** Plans, canvases and tasks stay `Note`: the person has them in front. What enters later prompts, or is made by a service that may be elsewhere, is refused in Plan, and in a run nobody watches it follows "Allow changes". In a chat someone watches it still shows no card: the person asked, sees the step and can undo it on its page.
- **Handing work to another agent is an effect of its own, `Handover`.** The other agent has its own tools, folders and permissions, which the first agent's chat was not given, so "Allow changes" does not cover it. "Always allow" is kept for that agent in that chat. The two agents' permissions are not intersected: the person who says yes chose that agent for what it can do.
- **A nested turn has a host of its own.** It passes everything on, but keeps the name of the agent of its own turn and gives it to each card. The card stays in the chat where the person is. A nested turn in a routine waits, refuses and reports as the routine does, and stops making changes when "Allow changes" is turned off.
- **A watched folder is a door.** This replaces answer 3 of `automatic-scope-unattended`: files that arrive in it can be downloads or attachments. Only the routine that watches the folder is affected, through sending and acting on websites, and commands on this computer. Its own file edits ask nothing new.
- **An approval is pinned to the server and the tool.** The pin adds the address (or the program with its arguments and environment) to the tool's fingerprint. A chat's grant and a mini app's grant keep a pin too. A tool that is no longer listed has no approval. Before the call is sent the tool is compared with the one that was admitted.
- **Unreachable and lost are different.** `Unreachable`: nothing was sent, so the session is rebuilt and the call made. `Lost`: it was sent and no answer came. Only a tool that says it only reads is repeated then; for any other the assistant is told that it may have taken effect.
- **The mark follows the chat.** The registry already keeps, per chat, whether it read from outside. A card, a notebook section or a transcript carries the mark of the chats it came from. Each is counted once per version, or every message in a project would ask again.
- **Saved facts are left out on purpose.** They are in every prompt, so one fact saved after a web search would stop every routine from sending. They can no longer be written unwatched without "Allow changes".
- **An attachment is escaped, not cut.** A backslash after `<` in the app's own tags, taken out again where the text is read back, so a program gets the file as it was.

## Approval and isolation

Nothing new runs and no isolation changes. New cards: a message to another agent; reading through a link that leads out; sending with the short options of `curl`; an MCP approval given before this change, once. Twenty reversible steps in a task still show none.

## Platforms

All three. Links are followed as each system does; the tests that make links run on Unix.
