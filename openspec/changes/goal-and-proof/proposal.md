## Why

R13.19a (phase R13, review of 19 December §5, item 25). The owner's words: the harness should ask more of the model, so that the same model and the same sentence give a better result, and it should not lose a person's time with needless questions.

28 requests by ordinary people were measured in today's app with a small cloud model, three runs each. The model already asks before it acts on an ambiguous request (9 of 9) and says openly when something is not there (12 of 12). It served 73 of 84 runs. Most of the rest is not a lack of care: **the app keeps back something it knows.**

- **It does not say that the person added a folder to the chat, nor what is in a folder.** With the lease in the chat's folder, "until when must I tell the landlord?" was answered from the general law in three of three runs, with the wrong date. Asked for a letter "at the end of June, when the lease ends", the model wrote it in three of three runs without opening the lease beside it, which ends in August. Asked for `orcamento.txt` in a folder with `Orçamento cozinha.txt`, it asked the person in two of three.
- **It does not give a program the file that the person attached.** For a total over 724 lines the model copied 197 amounts by hand, or added them up while thinking. One of three totals was wrong by 35.21 and given as exact.
- **It cuts a long result in the middle of a line.** That is where the wrong amount came from.
- **It answers two programs of one step with the output of the second,** when they start together. A test on today's code shows it.

With those facts added to the same app, and nothing else changed but one sentence about questions, 83 of 84 runs were served. Needless questions fell from 3 to 1, all 9 ambiguous requests were still asked about, and no total was false. A run read 14% fewer tokens and cost 14% less on average. The ideas were shaped on these same 28 cases, so 12 others, which the author has not read, decide at the end. `design.md` has the tables and their limits.

## What Changes

- A turn in a chat with a folder of its own says so and begins with the names of what is in it: at most 60, never a hidden one or one that the chat may not read. It also says that a name is not the content.
- A program that the model runs finds the files attached in that chat in `attachments/`, only while it runs. Two programs at once no longer share a file.
- A long result is cut between lines.
- A missing file is answered with "there is no such file" and the names close to it, not with "access denied". A search by name also ignores accents.
- The question tool says that how to build something is the model's to choose and to state in one line. This sentence comes from `one-prompt-loop-check`, with its measurement, and leaves that package.

Chats without a folder read one sentence more, the one about questions. No second model is asked.

## Capabilities

### New Capabilities
- `chat/work-facts`: what the app tells the model about the chat's folders and attachments before and while it works, and what it may ask the person.

### Modified Capabilities
- `chat/long-tool-results`: where a long result is cut.

## Impact

`chat/toolkit/sandbox`, `chat/turn/engine/{folder_names,attached,prompt,runner,tool_output}`, `chat/turn/tools.rs`, `chat/storage/uploads.rs`, `cortex-kernel/src/context.rs`, `tools/connectors/filesystem`, and the note about a large attachment in the message box, `chat/storage/audit` and `settings/activity-lines.ts`, `cortex-kernel/src/privacy.rs`. No new dependency, service, network address, permission, or setting. One new stored folder, `chat/sandbox-runs/`, with a small record for as long as a program runs. Two new texts for people, in five translations: a sentence in the activity log, that the names of the files in the chat's folder were sent too, and the name of that part in the context view. The names in the folder go to the model chosen for the chat with the request, instead of after its first search. They count as a file search does for what may be sent later, go through the filter for personal details, and nothing of the attached files stays on the disk after Cortex was killed.

Linux, macOS and Windows alike. Where nothing isolates a program, the attached files are in its folder in the same way.

## Size

M, in one package. It is built on #321, which has the search that ignores case and the single answer to a question. The mend for two programs of one step is in a commit of its own and can be merged alone.

## Out of scope

- A check of the final answer against what the calls did. In 39 runs with a folder nothing would have been caught; `design.md` has the numbers.
- Whether an app made in the turn does what was asked: `one-prompt-loop-check`.
- The contract of a goal before long work (R13.19), and a shorter request for small models (R5.22).
- Files that are not text: a program gets the text that the app keeps of a PDF or a Word file. The file itself is not kept today.
- A folder that every chat may read. Its names are not listed, because it can be all of Documents.
