# Proposal: approvals-cover-what-runs

## Why

An approval is worth what it covers. The one decision (`automatic-scope`) is right only while the
facts it reads are: what a command sends, where a path leads, who acts, who wrote what the chat has
read, and which server answers. Roadmap phase R13 (reliability), from the review before the first
version; it corrects facts of R13.8a and R13.8a2 and adds no new approval mode.

## What Changes

- `curl` that uploads or posts counts as sending however its options are written.
- A command that only reads runs without a card on this computer only when every file it names is
  really inside the chat's folder, with links followed.
- Saving memories, knowledge pages and an agent's notebook, and generating media, is refused in Plan
  and needs "Allow changes", or a yes, in a run nobody watches.
- Setting another agent to work with `message_agent` asks, once per agent and chat. Every card names
  the agent that acts.
- The files that start a routine, and what it reads in the folder it watches, count as content from
  outside.
- An approval of an MCP tool, for a chat or a mini app too, is for that server at that address and
  for the tool as it was. A call that may have arrived is not sent again by itself.
- A catalogue server is trusted by its address only over HTTPS.
- Text that a chat took from outside keeps its mark in the project's cards and notebook and in what
  other chats read of it. Feed titles leave the tool's description.
- The name and text of an attached file cannot end its block.
- The messenger says why a card asks, what the chat had read and what else a yes covers, and has
  buttons only where it shows what the yes lets happen. Anything else is answered in the app.

## Out of scope

- What the person attaches still does not count as content from outside (`automatic-scope`, D4a).
- Saved facts and an agent's own notebook are not marked when they reach a prompt: see the design.
- What a program does by itself once it was allowed to run.
