## What is recorded from now on (`chat/storage/audit`)

New optional fields, sealed with the rest of the log and never sent anywhere. An entry without
them is older, and the line says "not recorded" instead of looking complete.

- `files` and `images` on a request that leaves: the names of the attachment blocks it carries and
  how many pictures.
- `host` on a request to a compatible server, so a later change of address does not rename it.
- conversation and run on the app's own errands, and `about`, what the errand is for. A task-local
  value carries them, so the errand functions keep their signatures. It is read-only, and the
  tool call's run id moved from `script_tools` to the same place.
- one entry for each search service that is given the words, so a fallback that asked two names
  both. The call's own entry says its services were recorded; older ones read "web search".
- `temporary`: entries of a temporary chat keep ids and a hash only, like a call after a
  confidential read, and no file names. An empty file named after the chat, under the log's folder,
  marks it, so no new process-wide state is needed.

File names are those of the person's own attachment blocks, which the request carried.

## Grouping the log (`chat/storage/audit/lines.rs`, `settings/activity-lines.ts`)

A line is a turn (its `run`), a routine run (between its start and end entries), or one request
made outside a turn (speech, images, search of documents). The errands a turn causes belong to
its line. The engine returns lines as data; the window writes the sentences, so they translate.

What a line says, from the entries only:

- Who: the recorded host, else the vendor named as the privacy summary names it. An old entry for
  a vendor that now has another address says its address was not recorded.
- What: the text of the conversation with the message; file names; search words.
- When: the person's language and date format.

Where it cannot be said truthfully in one line, the line says what is not known: a tool of a
connection that sends out, a machine's network requests, old entries.

A temporary chat is "a temporary chat": no title, no file names, no search words.

Nothing is dropped: with advanced options on, every entry is listed as now, with JSON Lines and CSV.

## Routine run finished later

When a turn that resumes a conversation ends with an answer and no failed step, and that
conversation is a routine's failed or timed-out run, the run takes the finished status and keeps
the first problem in a new field. Today, Routines and Activity read the status; the run's history
reads both.

## Model lists and "Send to"

One function, the privacy summary's rule (`core/remote-services.ts`), names a provider whose
address is not its maker's by the address.

## Print

The chat already prints through `window.print()` and the system's dialog. A document prints the
same way, with a print stylesheet that shows only the document. No dependency.

## Approval and sandbox

Nothing new runs commands, reads files or lets a model act.
