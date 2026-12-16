# Tasks: line-comments-review

## 1. The comment model (`chat/review-comments.ts`, no DOM)

- [x] 1.1 `numberLines` (old/new numbers from hunk headers), `LineRef`, `unifiedRows` and `splitRows` (design D2)
- [x] 1.2 `ReviewComment`, `commentFrom(rows, from, to)`, labels, `placeComments` with orphans (design D3)
- [x] 1.3 `ReviewStore` over a `Pref` (`cortex.reviewComments`): list, add, update, remove, clear, at most 50 conversations (design D4)
- [x] 1.4 `reviewMessage`: order, paths, line words, diff blocks with a safe fence, the 40-line cap (design D5)

## 2. The commentable diff (`chat/review-diff.ts`, `chat/changes.ts`)

- [x] 2.1 `reviewDiff`: gutter with numbers, rows as a listbox, click and Shift+click selection, keyboard (arrows, Shift, Home/End, Enter/C), the form (Ctrl/Cmd+Enter, Escape), inline comments with Edit and Remove, orphans at the end (design D7)
- [x] 2.2 Send bar: count with `plural()`, "Send comments to the agent", send or queue, clear, close (design D6)
- [x] 2.3 `chat/changes.ts` uses `reviewDiff` for both modes and views; `diffLines`/`splitDiffLines` unchanged for the transcript
- [x] 2.4 `styles/app/chat/review-comments.css` (tokens only, added to `order.txt`): gutter, selection, focus ring, comment cards, form, send bar

## 3. Tests (`chat/review-comments.test.ts`)

- [x] 3.1 Numbering across hunks, removed and added lines, "No newline" lines; Split rows pair removals with additions
- [x] 3.2 A selection's lines, label and code (single line, range, removed only, mixed); the code cap
- [x] 3.3 Comments survive re-rendering: placement after a store round trip, in Unified and Split, per mode, orphans
- [x] 3.4 Store: add, edit, remove, clear one conversation leaves another, the 50-conversation cap
- [x] 3.5 The message: order by file and line, path and line words, diff block, comment text, longer fence around backticks

## 4. Strings

- [x] 4.1 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 5. Verification in the app

- [x] 5.1 On :99 with a fresh test HOME and a throwaway repository: a Code chat (claude-haiku-5-5) makes a change; comment a line in Unified and a range in Split, close and reopen the panel, edit and remove one, send; the agent makes a follow-up change; screenshots (done on Linux in Portuguese with claude-haiku-5-5, "Por confirmar" mode in a plain repository: the agent added `mul`; a comment on line 10 by its number in Unified, a range 13–16 picked from the keyboard in Split (Escape, Shift+↓ three times, Enter), both still there after closing and reopening; a third comment added and removed, the first edited; the count read "2 comentários à espera de serem enviados"; sending posted one message quoting `calc.py`, line 10 and lines 13–16 with their code, and the agent added the docstring and the `mul(2, 5)` line; the panel had no comments afterwards. The screenshots showed the selection after an edit stayed on the earlier row, and the hint said "adds" while editing: both fixed. Ramo mode is covered by the unit tests, not by this run)

## 6. Checks

- [x] 6.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate line-comments-review --strict`; all pass (`measure-plan.py --check` reports "MISS Public functions in chat 400", the same as on master at 14e5b8d; this change touches no Rust)
