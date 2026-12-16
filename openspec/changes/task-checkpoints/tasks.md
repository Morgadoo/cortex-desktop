# Tasks: task-checkpoints

## 1. Points in git (`toolkit/code/checkpoints.rs`)

- [x] 1.1 `capture` (temporary index from a copy of the real one or `read-tree HEAD`, `add -A`, `write-tree`, always removed); `worktrees.rs → snapshot` uses it (design D1, D2)
- [x] 1.2 `create` (commit-tree with the app's identity and the `kind`/`turn`/`conversation` body, next number, not made again when the tree equals the newest point's) and `list` (newest first) (design D2)
- [x] 1.3 The linked-worktree check before every operation (design D3)
- [x] 1.4 `restore`: undo point, removals and writes from the point's tree, path checks (design D5)
- [x] 1.5 `revert_file` and `revert_hunk` with `RevertTo { Head, Base, Point }` (design D6)
- [x] 1.6 `prune` and `chat/checkpoints.json` (`keep`, default 20, 5–200) (design D7)
- [x] 1.7 `diff_trees` in `workspace.rs` and `diff_since(point)` for the panel (design D8)

## 2. Automatic points and commands

- [x] 2.1 `TurnSteps.checkpointed`; a point before the first editing step of a turn in a task's chat, not in Plan, failures logged (design D4)
- [x] 2.2 Commands `chat_checkpoint_list/create/restore`, `chat_code_revert_file/hunk`, `chat_checkpoint_settings`, `chat_set_checkpoint_settings`; `ChangesMode::Checkpoint` with `checkpoint` in `chat_code_changes`; handlers, permissions, generated types and command list (design D8, D9)
- [x] 2.3 Settings schema: "Restore points" card in Tools and access, advanced (design D7)

## 3. The panel (`chat/changes.ts`, `chat/checkpoints.ts`, `chat/review-diff.ts`, `chat/hunks.ts`)

- [x] 3.1 `hunkAt(lines, index)` in `chat/hunks.ts`, no DOM
- [x] 3.2 "Restore points" mode: the list (time, turn or kind, "Go back here"), "Create restore point", the diff since the chosen point with comments off (design D8)
- [x] 3.3 "Revert file" on file heads and "Revert hunk" on hunk rows in every mode, with confirmation, refresh and toast (design D6, D8)
- [x] 3.4 The settings card in `settings/permissions.ts`; `styles/app/chat/checkpoints.css` (tokens only, in `order.txt`)

## 4. Tests

- [x] 4.1 Rust, with temporary repositories: making a point leaves index, HEAD and branch untouched and captures untracked and staged files; not made again; numbering; list order and turn
- [x] 4.2 Restore brings the files back (removed and added files), leaves HEAD and index, is undoable through its undo point; the main checkout is untouched; a main checkout is refused
- [x] 4.3 File revert to a point, to HEAD and to the base (present and absent); hunk revert of one of two hunks; a stale hunk is refused and changes nothing
- [x] 4.4 Pruning keeps the newest N; the settings file's bounds
- [x] 4.5 Turn: a step with a file-writing call in a task's chat makes one point per turn; a read-only turn makes none
- [x] 4.6 TypeScript: `hunkAt` (first, middle and last hunk; no hunk at a line)

## 5. Strings

- [x] 5.1 Run `node scripts/ui-strings.mjs`; translate the new strings into pt (European, "tu"), es, fr, de, ar; `npm run check:i18n` passes

## 6. Verification in the app

- [x] 6.1 On :99 with a fresh test HOME and a throwaway repository: a task chat (claude-haiku-5-5) makes two rounds of edits; the panel lists two points; go back to the first; revert a hunk; screenshots (done on Linux in Portuguese: two turns made points #1 "Antes do turno 1" and #2 "Antes do turno 2"; going back to #1 left `calc.py` as at the base with HEAD and the main checkout unchanged and made undo point #3; reverting the `div` hunk of the diff since #3 brought `div` back alone and made #4. The screenshots showed the picked point was not marked and the setting's choice was cut: both fixed)

## 7. Checks

- [x] 7.1 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate task-checkpoints --strict`; all pass
