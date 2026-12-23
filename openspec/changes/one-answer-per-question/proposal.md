## Why

R8.49, continuous improvement of the interface. Fifteen chats in Code with a small cloud model, in Portuguese, on small projects of household expenses:

- All ten plain questions got two answers. The engine asks again when a reply changed no file, and the person read both answers. Half of the second ones began with "No change needed" in English.
- One question ("Why does the test fail?") ended with the model editing the person's file, right after it had offered to do so.
- Nine of 31 file searches found nothing although the file was there: a name in other letters, or two words joined with `|`, as models write for `grep`. One answer then said that a file did not exist.

Five more places where the app says a thing twice, in its own words or in the person's:

- The check that the engine writes into a run nobody watches could show as a message of the person's.
- Stop while the model was only thinking threw the thought away. Text in the same place is kept.
- A failed web search was said by the answer, by a red card under it and by each step, with the addresses asked and the instructions meant for the model. Without a connection the card offered a search key, which would not help.
- A question of the model's was said in four places: the title of the steps, the step, a line under it, and the card.
- The message box showed a gateway's id, such as `lab/gpt-5-mini`, and the "…" menu of an app showed four classification levels to everyone.

## What Changes

- A question in a Code chat has one answer. The engine asks again only in a run nobody watches, or when a reply says that it changed something and nothing changed. The instructions say that a question changes no file.
- A search for files ignores case and takes `a|b` as either text.
- The engine's own check is a note in the reply, never a message of the person's.
- Stop, or a connection that breaks, keeps what the model had thought.
- A failed web search is one quiet line under the answer with the next step. The step says it once, with the reason in words. Without a connection the line says so and offers no key.
- A question of the model's is on its card only.
- A model has the same readable name everywhere. The full id is in the full list, and in a tooltip with advanced options.
- Classification is in the menus with advanced options, or where something is already marked.

## Capabilities

### New Capabilities
- `chat/reply-record`: what a reply keeps and shows of its own work, of the app's messages and of a failed search.
- `chat/model-names`: how a model is named where one is shown.

### Modified Capabilities
- `code/task-shell`: when a reply without changes is asked about again.
- `artifacts/classification`: where the classification is offered.

## Impact

`src-tauri/src/chat/turn/engine`, `src-tauri/src/chat/grounding/search`, `src-tauri/src/tools/connectors/filesystem`, the `cortex-kernel` and `cortex-store` crates, and `webview/pages/app`. Saved chats gain one optional field for thoughts that were cut. Chats saved before open as they did, and an older version ignores the field. New strings in five languages. No command, permission or network address changes. No difference between Linux, macOS and Windows.
