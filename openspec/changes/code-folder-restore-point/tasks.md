## 1. The store

- [ ] 1.1 Save and read a point: objects, point files, symbolic links, permissions, the limits, free
      space. Tests with links out of the folder, a file that changes while read, an unreadable file.
- [ ] 1.2 Seal through `at_rest`, keyed object names; test that nothing readable is on disk and that
      turning the switch converts.
- [ ] 1.3 Retention and deletion with the chat, the project and a temporary chat.
- [ ] 1.4 Measure with the app's code on 100, 10,000 and 100,000 files, cold and warm, and correct
      the limits and the figures in the design.

## 2. Requests

- [ ] 2.1 Save before the first change (whole picture, or per file), record how the request left it,
      and say when there is no point. A delete runs without a card only with a point.
- [ ] 2.2 Going back: the plan of changes, later edits kept, the undo point, the full-disk case.

## 3. What the person sees

- [ ] 3.1 The list and the dialog in the Code panel and the chat's folder box, the total and "Delete
      all" in Settings, the limits under advanced options; all new strings in five languages.
- [ ] 3.2 A journey: a command renames and deletes in a Code folder, the person edits one file, goes
      back, and the edit stays.

## 4. The card (after 1 to 3)

- [ ] 4.1 `request_capability` for writing the chat's folder, the grant, the writable root and
      sandbox mount, "Can change" on the box; tests of revocation at the next call.
- [ ] 4.2 A journey: a chat renames files in its folder after one card, and goes back.

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md under "Before you push", and a security review.
