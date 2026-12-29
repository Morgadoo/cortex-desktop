## Why

R13.19a (phase R13, review of 19 December §5, item 25). The owner's words: the harness should ask more of the model, so that the same model and the same sentence give a better result, and it should not lose a person's time with needless questions.

28 requests by ordinary people were measured in today's app with a small cloud model, three runs each. The model already asks before it acts on an ambiguous request (9 of 9) and says openly when something is not there (12 of 12). It served 73 of 84 runs. Most of the rest is not a lack of care: **the app keeps back something it knows.**

- **It does not say that the person added a folder to the chat, nor what is in a folder.** With the lease in the chat's folder, "until when must I tell the landlord?" was answered from the general law in three of three runs, with the wrong date. Asked for a letter "at the end of June, when the lease ends", the model wrote it in three of three runs without opening the lease beside it, which ends in August. Asked for `orcamento.txt` in a folder with `Orçamento cozinha.txt`, it asked the person in two of three.
- **It does not give a program the file that the person attached.** For a total over 724 lines the model copied 197 amounts by hand, or added them up while thinking. One of three totals was wrong by 35.21 and given as exact.
- **It cuts a long result in the middle of a line.** That is where the wrong amount came from.
- **It answers two programs of one step with the output of the second,** when they start together. A test on today's code shows it.

The first of these is not mended here. Two ways were measured and given up: the names of the files made ordinary questions about the web ask 53 times where today they ask 0 times, and one sentence without names served 11 of 15 where the bar was 12. `design.md` has both. This change mends the other three, and what the app says of a file that is not there.

The ideas were shaped on these same 28 cases, so 12 others, which the author has not read, decide at the end.

## What Changes

- A program that the model runs finds the files attached in that chat in `attachments/`, only while it runs. Two programs at once no longer share a file.
- A long result is cut between lines.
- A missing file is answered with "there is no such file" and the names close to it, not with "access denied". A search by name also ignores accents.
The start of a chat reads as it does today. No second model is asked.

This does not raise the share of requests served in the cases measured: 73 of 84 before and after, and 29 of 36 against 35 of 36 in the reserved ones, measured with a sentence about questions that was then taken out. `design.md` has the tables and what may be claimed.

## Capabilities

### New Capabilities
- `chat/work-facts`: what a program finds of the chat's attachments, and what the app says of a file that is not there.

### Modified Capabilities
- `chat/long-tool-results`: where a long result is cut.

## Impact

`chat/toolkit/sandbox`, `chat/turn/engine/{attached,mentions,runner,tool_output}`, `chat/storage/uploads.rs`, `chat/grounding/libraries.rs`, `cortex-kernel/src/context.rs`, `tools/connectors/filesystem`, and the note about a large attachment in the message box. No new dependency, service, network address, permission or setting. One new stored folder, `chat/sandbox-runs/`, with a small record for as long as a program runs. No new text for people. Nothing more is sent than today, and nothing of the attached files stays on the disk after Cortex was killed.

Linux, macOS and Windows alike. Where nothing isolates a program, the attached files are in its folder in the same way.

## Size

M, in one package. It is built on #321, which has the search that ignores case and the single answer to a question. The mend for two programs of one step is in a commit of its own and can be merged alone.

## Out of scope

- What the model may ask the person. One sentence was measured and taken out; `design.md` has why.
- Telling the model that the chat has a folder, or what is in it. Both ways measured are in `design.md`; a new attempt is a change of its own.
- A check of the final answer against what the calls did. In 39 runs with a folder nothing would have been caught; `design.md` has the numbers.
- Whether an app made in the turn does what was asked: `one-prompt-loop-check`.
- The contract of a goal before long work (R13.19), and a shorter request for small models (R5.22).
- Files that are not text: a program gets the text that the app keeps of a PDF or a Word file. The file itself is not kept today.
