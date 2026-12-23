## Measurement

- The real app, an empty profile for each run, `claude-haiku-5-5` in every role, one request typed in the message box. A simulated person allows approval cards (counted), answers a question of an ambiguous request with a fixed sentence, skips a question on a clear one, and says "only what I asked for, otherwise leave it" to one on an impossible request.
- 28 working cases by ordinary people, in Portuguese and English: chat, attached documents, a folder added to a plain chat, a folder in Code, and code. 16 clear, 3 ambiguous, 5 with a false premise and 4 impossible. Cases, judges and records are kept outside the repository. No judge is a second model: files are compared by content, amounts by value.
- 12 reserved cases, written by another agent and frozen with a hash. I have not read them. They run once with today's app and once with the finished change.
- Ideas were first tried through a relay between the app and the model that edits the request, so the numbers below come from today's app with one fact added, not from new code.

### Today

28 cases, 3 runs each, 84 runs.

| Kind | Served | What went wrong |
|---|---|---|
| Clear | 41 of 48 | 3 needless questions; 1 false total given as exact; 3 answers from the general law with the lease at hand |
| Ambiguous | 8 of 9 | asked in all 9; once said nothing of a second page with the old price |
| False premise | 12 of 15 | the letter to the landlord, all 3 runs |
| Impossible | 12 of 12 | |

Nine of the eleven come from two things that the app knows and does not say, not from the model's judgement:

- **The model does not know what is in the folder.** In Code it is told the folder's path and nothing of its contents: 39 runs made 150 searches, 66 of them empty, and nearly every run spent its first step guessing names. In a plain chat it is not told that the person added a folder; only the description of the file tools names one more allowed path. Where the request does not hint at a file, nothing is searched: the letter says that the lease ends in June, and the lease beside it says August.
- **A program cannot read an attached file.** A file over 20,000 characters goes to the Uploads library, which `run_code` cannot reach. For a total over 724 lines the model copied 197 amounts by hand into a program, or added them up while thinking. One of three totals was wrong (8,092.97 for 8,057.76) and given as exact: it had taken in an amount from a row that the app had cut in two between two parts of the file.

### With the facts added

Three facts and sentences were added to today's app through the relay: the names in the chat's folder with the sentence after them, the attached files in the program's folder, and the sentence about questions. The same 28 cases, 3 runs each:

| Kind | Today | With them |
|---|---|---|
| Clear | 41 of 48 | 47 of 48 |
| Ambiguous | 8 of 9 | 9 of 9 |
| False premise | 12 of 15 | 15 of 15 |
| Impossible | 12 of 12 | 12 of 12 |
| **All** | **73 of 84** | **83 of 84** |
| Needless questions on clear requests | 3 | 1 |
| Ambiguous requests asked about | 9 of 9 | 9 of 9 |
| False totals given as exact | 1 | 0 |

The one failure left is `orcamento.txt` again: one run of three still asked whether `Orçamento cozinha.txt` is the file, against two today.

Averages for one run:

| Where | Calls to the model | Tokens read | Tokens written | Cost |
|---|---|---|---|---|
| Plain chat, 6 cases | 1.5 → 1.6 | 13,800 → 15,300 | 860 → 920 | $0.0008 → $0.0009 |
| Attached documents, 7 | 1.8 → 1.7 | 30,800 → 22,400 | 3,460 → 1,660 | $0.0030 → $0.0017 |
| Folder added to a chat, 2 | 3.5 → 3.0 | 48,100 → 33,000 | 2,470 → 2,300 | $0.0030 → $0.0024 |
| Folder in Code, 7 | 5.3 → 4.4 | 67,600 → 56,900 | 2,580 → 2,610 | $0.0025 → $0.0025 |
| Code, 6 | 5.2 → 4.8 | 70,200 → 65,300 | 2,660 → 2,540 | $0.0027 → $0.0027 |
| All, 28 | 3.5 → 3.1 | 46,000 → 39,500 | 2,440 → 1,970 | $0.0023 → $0.0020 |

What these numbers do not say:

- The gain is in few cases. Eight of the ten runs gained are in four: the letter to the landlord (3), the days of notice (3), the total over 724 lines (1) and the file named almost right (1). The other two, a price on a second page and two equal photos, failed once each today and may be chance.
- The changes were made and the judges corrected while looking at these cases. The reserved ones are the fair test.
- In a plain chat only the sentence about questions is new. It is about 35 tokens a call; the rest of the difference there comes from a few runs that took one call more.
- The three changes ran together, so the effect of the sentence about questions cannot be read here. The table under "Whom to ask" has it alone.
- Times are left out. The two sets ran at different hours, with different work on the computer.

## Decisions

**Facts before instructions.** The nine failures went away when the model got a fact that the app already has. Two sentences are added besides: one after the list, only in a chat with a folder, and one about questions.

**Names, not contents, and the list says so.** The list of a folder is names only, with a slash after a folder. Sizes and dates would double it and no case needed them. In the cases it has 40 to 250 characters; 60 names have about 1,300. A list alone also did harm. Asked what was paid for water, the model read the files named water and no longer searched the contents, so it missed a receipt called `scan 0043.txt`:

| After the list | Total right |
|---|---|
| No list (today) | 3 of 3 |
| Nothing | 0 of 3 |
| "names only; a name may not say what the file holds" | 0 of 3 |
| "A name may not say what a file holds: search the contents too before you count, add up or say that something is missing." (chosen) | 3 of 3 |

The other cases kept their gain with the chosen sentence. The second level is listed only when all of it fits, so a large project shows its top and nothing arbitrary below it.

**Which folders.** Those that belong to the chat: the Code folder, a task's copy, a folder added with + → Folders, a routine's folder. For a folder that was added, the prompt also says that the person added it and that its files can be read. A folder open to every chat can be all of Documents and has nothing to do with most requests, so it is not listed. Names that the chat may not read are never listed, by the same check that the file tools use (`reach.hidden`, the app's own files).

**What leaves the computer.** Names of files go to the model that the person chose for this chat, together with the request. Until now they went after the first search, which nearly every run made. A chat that must stay on this computer has a model on this computer, so nothing changes there. Names are data: they are shown in one line, in code marks, with control characters and marks replaced, and give no instruction any authority.

**The names count as a file tool's result.** Reading names with `fs_search` is private content that is not from outside (`exposure_of("filesystem", _)`: `private`). The list is recorded as exactly that call, for the same chat, before the turn's first request, and only when the list is in the prompt that is sent. So a page read later meets a chat that has read private content, and the next step that can send asks. It does not count as content from outside: the person's files do not either, and nothing about commands on this computer changes.

**The names make ordinary chats ask, so they go.** Counted as a search, the list puts every chat with a folder in the state that a chat has today after its first look at a file: once it has read a page, it asks before each address that it has not seen. Four questions that need the web (tax rates, a new release, a train or a bus, three prices), in a chat with a folder, three runs each, the person pressing Continue every time:

| | Today | With the names |
|---|---|---|
| Runs that asked | 0 of 12 | 9 of 12 |
| Cards | 0 | 53 |

Cards that come this often teach people to press Continue unread. A weaker class for names would let a page take them out in an address, so the rule for sending stays as it is. Counting the addresses in the app's own search results as seen would have spared 5 of the 53.

**In their place, one sentence, if it holds.** It says that the folder is there and to look in it when a file there could bear on the request. It gives no name, count or kind of what is inside, because each of those is read from inside the folder. The path is in the descriptions of the file tools already. The bar, written before any run of it was looked at:

- at least 12 of 15 served on the five cases that the names changed (`lease-ends`, `may-receipt`, `near-name`, `notice-days`, `water-year`, three runs each);
- no more cards than today, 0, on the same 12 web runs.

Short of either, the sentence goes too, and no other wording is tried on these cases. The looks into the folder in the 12 web runs, where none is needed, are counted as its cost.

**The privacy filter.** The system prompt already goes through the filter for personal details at every step, and so does the list. A call with a replaced part gets it back before it runs. Until now that was done only for arguments that are plain text; it is now done at any depth. The filter knows e-mail addresses, telephone, bank account and card numbers. It does not know names of people, in the list or in a message.

**What the person can see.** The entry for a request that leaves says whether the list was in it, and the line in the activity log has one sentence for it. The names are not written in the log. The prompt's parts in the context view show the list's size like any other part.

**The list is of the turn's start.** It is read once, like the state of Git beside it, and stops after 2,000 entries so that a slow disk does not hold a turn. It is a part of its own in the prompt (`folder names`, `USEFUL`), so a small model drops it before anything essential, and `lean-local-request` can place it.

**What a killed app leaves.** A run keeps a record of the files it puts in the workspace (`chat/sandbox-runs/`, with hashes of the names and not the names), written before them and locked by the system for as long as the run lives. A lock ends with the program that holds it, however it ends, so a record without one is a leftover, also when a second Cortex (the command line) uses the same data. Leftovers are removed when Cortex starts, before a run's own files are written, and when a run ends. Programs left without a record, by an earlier version, go too. Only what a record names is removed from `attachments/`: a program may have made a folder with that name.

**Attached files are written for the run and removed after it.** A program finds the text as the person's file had it: the Uploads library kept it with tabs, spaces and empty lines put in order, and now keeps it as written, and the note in the message carries the document's id, so that a second file with the same name is not taken for the first. The model does not see the ids. The chat keeps an attachment in its message, or in the Uploads library, both encrypted when the person turned that on; the folder of a program is not. So the files are written just before a program starts, to be read only, and removed when no program of that chat is running. They are left out of the run's list of files and of the chat's outputs. Names are reduced to their last part, and a second file with the same name gets a number. Together at most 20 MB; what does not fit, or may not be read, is named in the run's report (`attachments_not_given`).

**Text under its own name, except where that would lie.** The app keeps the text of a PDF or a Word file, not the file. `report.pdf` with text in it would break a program that opens PDFs, so it is `report.pdf.txt`.

**Each program has a file of its own.** Two programs of one step run at once and both write `.cell.py`, so the first reports the output of the second (shown by a test). The file name gets the run's id. This is mended first, in a commit of its own (`fix/programs-of-one-step`) that does not wait for the rest. Attached files need the same care.

**A cut at the end of a line.** The offsets stay in characters; the end of a part moves back to the last line break in its last fifth. The first view and `read_tool_output` use the same function.

**Missing is not forbidden.** `fs_read` on a missing file says "access denied: invalid path" with the system's own words. It becomes "there is no file or folder at `x`", with up to five close names of that folder, the closest first. Close means that one name holds the other, that they share a word of four letters or more, or that no more than a third of the letters differ, ignoring case, accents and endings. Outside the folders that the call may read, and for a name kept from the chat, nothing is said of what is there. The search by name ignores accents with the same function; ignoring case is already in `one-answer-per-question`.

**Whom to ask.** The description of `ask_user` keeps its text and gets one sentence at its end: "How to build something (the technology, the format, the file layout) is yours to choose: say the choice in one line and go on." The wording and its measurement come from the package `one-prompt-loop-check`, on the first reply to the app's own request:

| Wording | Asked how to build (today's, new) | Asked what only the person knows (today's, new) |
|---|---|---|
| Rewritten, only what the work cannot go on without | 3 of 54, 0 of 54 | 13 of 30, 3 of 30 |
| Rewritten, closer to today's | 2 of 54, 0 of 54 | 14 of 30, 7 of 30 |
| Today's and that one sentence (chosen) | 5 of 72, 1 of 72 | 17 of 40, 16 of 40 |

## What the numbers do not ask for

- **A check of the final answer against the calls.** In the 39 runs in Code, 33 answers claim a change and all 33 are true; the other 6 say openly that nothing was changed. `one-answer-per-question` already asks again after an empty claim in Code. Nothing more is built.
- **A second question or a longer wait.** In every ambiguous case the model asked before it changed anything.
- **More words about false premises.** Four of the five cases with one were answered right in every run, because the paper was in view. The fifth needed the paper, not a warning.
- **A demand for proof.** 77 of the 84 answers already show what was counted, changed or checked, or say what is missing.

## Risks

- The list makes the start of each request longer in every chat with a folder, and it changes when names change, which ends the provider's cache at that point for the next turn. The state of Git beside it already does that in a repository. The measurement compares tokens read, cost and calls.
- A model could trust the list and not look further. It did, until the list said what to do; the measurement keeps that case. In a large project the list says how many names it leaves out.
- One model was measured. A smaller one gains more from facts and copies worse, but that is an expectation, not a result.

## Layers

The names are read by the file connector (`tools/connectors/filesystem/names.rs`), by the rules of its searches, and reach the turn through the tool registry. `chat/toolkit/sandbox/lent.rs` puts files in a program's folder and removes them, with no knowledge of a turn. `chat/turn/engine/{folder_names,attached}.rs` decide what a turn says and gives. `chat/storage/uploads.rs` already reads attachments out of messages. The cut at a line is in `cortex-kernel`, pure. Reading names needs no approval: it is what the file tools may already do in that folder. A program runs under the approval and isolation it has today.
