## 1. The store

- [x] 1.1 Records and objects (`toolkit/folder_points/`): found and left, moves without content,
      symbolic links, permissions, access for the person only. Tests with links out of the folder, a
      file that changes while read, an unreadable file.
- [x] 1.2 Seal through `at_rest`, keyed object names; test that nothing readable is on disk. The
      contents out of the check at start, still counted as sealed data, converted one at a time by the
      switch: cut short and continued, turned back in the middle, read while mixed.
- [x] 1.3 Keep the copies where they are: one test each for the daily backup, `data-backups/`, export,
      sync, the evaluation profile (`NOT_COPIED`), the file tool and an isolated command.
- [x] 1.4 Retention, and deletion with the chat, a temporary one too.
- [x] 1.5 The whole picture: limits, free space, ignored folders of a repository over the limits.
      Measure with the app's code on 100, 10,000 and 100,000 files and a folder of photos, cold and
      warm, and put the figures in the design. A copy that is missing or cut short; stopping in the
      middle; a reply in another chat while 10,000 files are saved.

## 2. Requests

- [x] 2.1 Saving before every change of `fs_write` and `fs_edit`.
- [x] 2.2 The picture before the first command not known to only read, and before `run_code` only
      where it can write; test that a request that only reads takes none.
- [x] 2.3 Going back: the chain over several requests, other chats, the person's changes, moves,
      refusal while the folder is in use, the undo, the full disk, the app ended at every step.

## 3. What the person sees

- [ ] 3.1 The list and the dialog in the Code panel and the chat's folder box, the total and "Delete
      all" in Settings, the limits under advanced options; all new strings in five languages. Left:
      the entry in the chat's folder box, which comes with 4.1, and the limits as options.
- [x] 3.2 When something cannot be saved: the `raised` reason, one card for the rest of a request, a
      delete runs without a card only with a saved copy or a complete picture, "Go on without it"
      while a picture is slow. Table of verdicts for chat and Code folders.
- [x] 3.3 A journey: a command renames and deletes in a Code folder, the person edits one file, goes
      back two requests, and the edit stays.

## 4. The card (after 1 to 3)

- [x] 4.1 `request_capability` for writing the chat's folder, the grant, the writable root and sandbox
      mount, "Can change" on the box; both card texts; tests of revocation at the next call.
- [ ] 4.2 `fs_move` and `fs_delete`; effects in `facts.rs`; tests with 500 renames and no copy, an
      existing target, a hidden file.
- [ ] 4.3 A journey: a chat renames files in a folder over the limits after one card, and goes back.

## 5. Checks

- [ ] 5.1 Run the checks in CONTRIBUTING.md under "Before you push", and a security review.
