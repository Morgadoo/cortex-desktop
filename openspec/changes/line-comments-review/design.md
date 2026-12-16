# Design: line-comments-review

## Context

On `master` at `14e5b8d` (R3.1 merged):

- `chat/changes.ts → openChanges` draws the Alterações panel: a file list and, for the chosen file or all of them, each file's diff through `diffLines` (Unified) or `splitDiffLines` (Split). It reads `chat_code_changes(conversationId, mode)` with `mode` "uncommitted" or "branch"; `splitDiff` cuts the `git diff` text into lines per file (hunk headers kept, file headers dropped).
- `diffLines` and `splitDiffLines` are also used by the transcript's edit steps (`chat/transcript.ts`) and must stay as they are there.
- Sending: `chat/send.ts → send(text, conversationId)` posts a message in an existing chat and shows it optimistically. While a reply runs, the composer either steers (`api.steer`) or queues (`queue.ts → setQueue`, sent by `turn-end.ts` when the reply ends; `composer.renderChips()` redraws the queue's chips).
- Per-conversation page state kept on the device goes through `core/prefs.ts → json` (`cortex.drafts`, `cortex.queue`).
- Interface tests run in Node without a DOM (`scripts/test-webview.mjs`): what must be tested has to be in modules that do not need a window.

## Goals / Non-Goals

**Goals:** comments on lines and ranges in every mode and view, kept until sent, sent as one well-formed message the model can act on, usable from the keyboard.

**Non-Goals:** see the proposal's Out of scope. No backend change.

## Decisions

### D1. Two new modules in `chat/` (layer: chat, page code)

- `chat/review-comments.ts`, no DOM: numbering diff lines (`numberLines`), the rows of each view (`unifiedRows`, `splitRows`), the comment type, the store (`ReviewStore`, over a `Pref`), which row each comment goes under (`placeComments`), labels, and the message (`reviewMessage`). Everything the tests cover is here.
- `chat/review-diff.ts`: draws a file's commentable diff from those rows (gutter with line numbers, selection, the comment form, inline comments) and the panel's send bar.
- `chat/changes.ts` calls `reviewDiff` instead of `diffLines`/`splitDiffLines` for the panel; those two stay for the transcript.

Both import only from `core/`, `ui/` and `chat/` (check-layers: chat may use core and ui).

### D2. Numbered lines and rows

`numberLines(lines)` walks a file's diff: a hunk header `@@ -a,b +c,d @@` sets the old and new counters; a `-` line takes the next old number, `+` the next new number, a context line both; `\ No newline at end of file` and empty trailing lines get none. Each line keeps its index in the file's diff.

A line is referred to by `LineRef { side: 'old' | 'new', n }`: removed lines by their old number, added and context lines by their new number (the number in the file as it is now, which is what the agent sees when it opens the file).

A row is what one keyboard step and one gutter click select: in Unified one line; in Split a pair (removal beside the addition that replaces it, as `splitDiffLines` pairs them) or a context line. A row has `lines` (the numbered lines it shows) and `ref` (the new side when it has one, else the old). Hunk header rows have no ref and cannot be selected.

### D3. The comment and where it shows

```ts
interface ReviewComment {
  id: string;
  mode: ChangesMode;          // the panel mode it was written in; it shows only there
  path: string;
  at: LineRef;                // the last line of the selection: the comment shows under it
  lines: { new: [number, number] | null; old: [number, number] | null };
  code: string[];             // the selected lines as diff lines (`+x`, `-y`, ` z`), at most 40
  text: string;
}
```

`placeComments(rows, comments)` gives, for each row index, the comments whose `at` is one of that row's lines; comments whose line is not in the diff any more come back as `orphans` and are drawn at the end of their file, so nothing pending is hidden. Because placement is computed from the stored comments every time a file is drawn, comments survive re-rendering, mode and view switches, and reopening.

The label uses the new range when the selection has new-file lines ("Line 12", "Lines 10–13"), else the old range ("Removed line 8", "Removed lines 8–9").

Comments are kept per mode because line numbers in "Ramo" refer to the branch's last commit and in "Por confirmar" to the working tree; the send bar counts all of the conversation's comments and sends all of them.

### D4. Storage: `cortex.reviewComments`

`json<Record<conversationId, ReviewComment[]>>('cortex.reviewComments')` through `core/prefs.ts`, like drafts and the queue: per device, surviving a restart, dropped silently when storage is unavailable (then kept for the panel's life in memory). `ReviewStore` wraps the pref with `list`, `add`, `update`, `remove` and `clear`, keeps at most 50 conversations (oldest first out, as drafts do), and takes the pref as a parameter so the tests use an in-memory one. One module-level store instance in `review-diff.ts`; it holds no state of its own beyond the pref.

### D5. The message

`reviewMessage(comments)` sorts by file, then by line, and writes:

````text
Review comments on the changes. Address each one in the code; where a comment asks a question, answer it.

1. `app.py`, line 12
```diff
+    total = a + b
```
Rename this to sum_ab.

2. `util.py`, lines 3–4
...
````

- A path in backticks, the lines in words ("line 12", "lines 3–4", "removed line 8 (old file)"), then the code as a `diff` block, then the comment text as written.
- The fence is one backtick longer than the longest run of backticks in the code (at least three), so code containing a fence cannot break the message.
- The instruction line is English and fixed, like the composer's other directives (`Use a canvas for this.`): it is for the model, and a fixed text keeps the format testable. The user's comments are sent as typed.
- Code is capped at 40 lines per comment, with "… n more lines" after, so a large range cannot crowd out the rest.

### D6. Sending

"Send comments to the agent" builds the message and:
- when the chat has no running reply: `send(text, conversationId)`; on success clears the comments and closes the panel so the reply is visible;
- when a reply is running (`state.live` has the chat and no error, the composer's own test): appends the message to the chat's queue (`setQueue`), redraws the composer's chips, clears the comments and says so in a toast.

No new approval or sandbox: the message is an ordinary user message, and the agent's turn runs with the chat's existing folder scope (R1.4) and approval mode; nothing runs a command or reads a file because of a comment by itself.

### D7. Interaction and accessibility

- Each file's diff is a `role="listbox"` with `aria-multiselectable="true"` and an `aria-label` naming the file; rows are `role="option"` with `aria-selected`. One Tab stop per file (roving `tabindex`). ArrowUp/ArrowDown move, Shift+Arrow extends the selection, Home/End jump, Enter (or C) opens the form for the selection.
- Mouse: each row starts with a gutter button-like cell with the line numbers (old and new in Unified, one per column in Split); a click picks the row, Shift+click extends from the last picked row in the same file. Clicking the code text does nothing, so text can still be selected and copied.
- The form: a textarea with an `aria-label` showing which lines it is about, "Add comment" (also Ctrl/Cmd+Enter) and "Cancel" (also Escape); focus returns to the row afterwards. A comment shows its label, text, and "Edit" and "Remove" icon buttons with titles and `aria-label`s.
- Styles in a new `styles/app/chat/review-comments.css` using tokens only (`check-tokens`), with an inset accent ring for the focused row (the diff box clips outer shadows) and the selection drawn with `--accent-soft`.

### D8. Platforms

Page code only; the shortcut is Ctrl+Enter or Cmd+Enter (`metaKey`) so it works on Linux, Windows and macOS alike.

## Risks / Trade-offs

- **Line numbers drift after the agent edits.** A comment keeps the numbers and the code it was written on; the code in the message lets the agent find the place even when numbers moved. Re-anchoring is out of scope.
- **Long diffs.** Each row gets a gutter element and event handling is delegated to the file's listbox, so a 2,000-line diff adds one listener per file, not per line. The backend already truncates very long diffs.
- **Local storage is per device.** Comments do not follow the conversation to another computer; acceptable for a short-lived draft, as drafts already behave.
