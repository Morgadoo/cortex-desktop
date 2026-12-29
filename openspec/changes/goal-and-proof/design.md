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

### With all the facts added, the names too

This is what decided to build the change. It is not what the change gives: the names were taken out afterwards, for the reason under Decisions, and the finished app is measured under "The finished app".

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
- The three changes ran together, so the effect of the sentence about questions cannot be read here. It was taken out later (Decisions).
- Times are left out. The two sets ran at different hours, with different work on the computer.

### The finished app

Commit `3a773570a`: files for programs, the cut between lines, the answer about a missing file, the filter on what a program prints, and the sentence about questions. No names of files. The app without that sentence, which is what this change gives, was not measured again.

| Cases | Today | Finished app |
|---|---|---|
| 28 working cases, 3 runs each | 73 of 84 | 73 of 84 |
| `water-year`, `twelve-euros`, `photo-twins`, 8 more runs each | 16 of 24 | 16 of 24 |
| 12 reserved cases, 3 runs each, run once | 35 of 36 | 29 of 36 |

The reserved cases by kind:

| Kind | Today | Finished app |
|---|---|---|
| Clear | 18 of 18 | 15 of 18 |
| Ambiguous | 3 of 3 | 3 of 3 |
| False premise | 8 of 9 | 7 of 9 |
| Impossible | 6 of 6 | 4 of 6 |

- **The change does not raise the share of requests served.** The reserved cases, the fair test, went against it. None of those runs used an attached file in a program, the answer about a missing file, or a cut result, so the parts that stay did not act in them. That leaves the sentence about questions or chance, and these runs cannot tell which.
- What is claimed is only what each part does by itself: a program reads the attached file instead of the model copying amounts, a missing file is called missing and close names are given, and nothing is left behind after a crash. In `year-restaurants`, the total over 724 lines, 3 of 3 runs were right against 2 of 3, with 52,000 tokens read against 132,600.
- The reserved cases have now been read. They are no longer a fair test for a later change and are not to be mended against.

## Decisions

**Facts before instructions.** The failures went away when the model got a fact that the app already has.

**The names of the files were tried and taken out.** The turn began with the names in the chat's folders. That mended the lease and notice cases, but reading names is reading private content, as `fs_search` is (`exposure_of("filesystem", _)`: `private`). So every chat with a folder began in the state that a chat has today after its first look at a file: once it has read a page, it asks before each address that it has not seen. Four questions that need the web (tax rates, a new release, a train or a bus, three prices), in a chat with a folder, three runs each, the person pressing Continue every time:

| | Today | With the names |
|---|---|---|
| Runs that asked | 0 of 12 | 9 of 12 |
| Cards | 0 | 53 |

Cards that come this often teach people to press Continue unread. A weaker class for names would let a page take them out in an address, so the rule for sending stays as it is. Counting the addresses in the app's own search results as seen would have spared 5 of the 53.

**One sentence in their place fell short.** It said that the folder is there and to look in it when a file there could bear on the request, before answering, writing, asking about files or saying that there is none. It gave no name, count or kind of what is inside, because each of those is read from inside the folder. The bar was committed before the first run: at least 12 of 15 on the five cases that the names changed, and no more cards than today on the same 12 web runs.

| Case, 3 runs each | Today | With the sentence |
|---|---|---|
| `lease-ends` | 0 | 3 |
| `notice-days` | 0 | 2 |
| `near-name` | 1 | 0 |
| `may-receipt` | 3 | 3 |
| `water-year` | 3 | 3 |
| **All** | **7 of 15** | **11 of 15** |
| Cards in the 12 web runs | 0 | 0 |
| Looks into the folder in them | 0 | 0 |

One short of the bar, so it is not built, and no other wording was tried on these cases. It lost the three `near-name` runs, which asked whether the file with almost that name is the one, and one `notice-days` run, answered from the general law. The runs were on today's app, without the new answer to a missing file.

**What a killed app leaves.** A run keeps a record of the files it puts in the workspace (`chat/sandbox-runs/`, with hashes of the names and not the names), written before them and locked by the system for as long as the run lives. A lock ends with the program that holds it, however it ends, so a record without one is a leftover, also when a second Cortex (the command line) uses the same data. Leftovers are removed when Cortex starts, before a run's own files are written, and when a run ends. Programs left without a record, by an earlier version, go too. Only what a record names is removed from `attachments/`: a program may have made a folder with that name.

**Attached files are written for the run and removed after it.** A program finds the text as the person's file had it: the Uploads library kept it with tabs, spaces and empty lines put in order, and now keeps it as written, and the note in the message carries the document's id, so that a second file with the same name is not taken for the first. The model does not see the ids. The chat keeps an attachment in its message, or in the Uploads library, both encrypted when the person turned that on; the folder of a program is not. So the files are written just before a program starts, to be read only, and removed when no program of that chat is running. They are left out of the run's list of files and of the chat's outputs. Names are reduced to their last part, and a second file with the same name gets a number. Together at most 20 MB; what does not fit, or may not be read, is named in the run's report (`attachments_not_given`).

**A program's output goes through the filter for personal details.** The filter covers messages and leaves the results of tools as they are. An attached file is in the message, so its details are hidden today; a program that prints the file would send them. In a chat with attached files, the results of `run_code`, and of `read_tool_output`, which returns the rest of a long one, are therefore filtered too. A file large enough for the Uploads library is read by its own tools as today, unfiltered.

**Text under its own name, except where that would lie.** The app keeps the text of a PDF or a Word file, not the file. `report.pdf` with text in it would break a program that opens PDFs, so it is `report.pdf.txt`.

**Each program has a file of its own.** Two programs of one step run at once and both write `.cell.py`, so the first reports the output of the second (shown by a test). The file name gets the run's id. This is mended first, in a commit of its own (`fix/programs-of-one-step`) that does not wait for the rest. Attached files need the same care.

**A cut at the end of a line.** The offsets stay in characters; the end of a part moves back to the last line break in its last fifth. The first view and `read_tool_output` use the same function.

**Missing is not forbidden.** `fs_read` on a missing file says "access denied: invalid path" with the system's own words. It becomes "there is no file or folder at `x`", with up to five close names of that folder, the closest first. Close means that one name holds the other, that they share a word of four letters or more, or that no more than a third of the letters differ, ignoring case, accents and endings. Outside the folders that the call may read, and for a name kept from the chat, nothing is said of what is there. The names in that answer were read in the folder, so the call counts as private content though it failed, as every failed call does (`record_exposure`). The search by name ignores accents with the same function; ignoring case is already in `one-answer-per-question`.

**The question tool stays as it is.** One more sentence was built and measured, at the end of the description of `ask_user`: "How to build something (the technology, the format, the file layout) is yours to choose: say the choice in one line and go on." In `one-prompt-loop-check` it had made questions about technology rarer on the first reply (5 of 72 and 1 of 72). In the finished app of this change it showed no gain, and the reserved cases came out worse with it, so it was taken out. Whether it caused that is not known.

## What the numbers do not ask for

- **A check of the final answer against the calls.** In the 39 runs in Code, 33 answers claim a change and all 33 are true; the other 6 say openly that nothing was changed. `one-answer-per-question` already asks again after an empty claim in Code. Nothing more is built.
- **A second question or a longer wait.** In every ambiguous case the model asked before it changed anything.
- **More words about false premises.** Four of the five cases with one were answered right in every run, because the paper was in view. The fifth needed the paper, not a warning.
- **A demand for proof.** 77 of the 84 answers already show what was counted, changed or checked, or say what is missing.

## Risks

- The cases about a folder that nobody mentions stay as they are today: a letter or a date written from general knowledge with the paper in the folder.
- `attachments/` is in the program's folder only while it runs. A program left running by an earlier version is not known to the records.
- One model was measured. A smaller one gains more from facts and copies worse, but that is an expectation, not a result.

## Layers

`chat/toolkit/sandbox/lent.rs` puts files in a program's folder and removes them, with no knowledge of a turn. `chat/turn/engine/attached.rs` decides what a turn says of them and gives. The close names of a missing file are in `tools/connectors/filesystem/missing.rs`. `chat/storage/uploads.rs` already reads attachments out of messages. The cut at a line is in `cortex-kernel`, pure. A program runs under the approval and isolation it has today.
