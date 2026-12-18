# Tasks: palette-and-stop

## 1. Plan

- [x] 1.1 Research (design "Research"), proposal, design, specs, tasks; plan row R2.22 marked "auditoria UX 17/12"; `openspec validate palette-and-stop --strict`

## 2. The palette's model

- [x] 2.1 `shell/palette-model.ts`: items, folding, matching levels, ranking (exact/prefix, recent, fuzzy), sections, empty query, `#tag` (D2–D4)
- [x] 2.2 `shell/palette-items.ts`: actions, chats and bookmarks (R5.10), projects, agents and tasks, pages, settings (D5, D8)
- [x] 2.3 `shell/palette-run.ts`: each action through injected effects; toasts and Undo (D5, D6)
- [x] 2.4 Tests: ranking; each source appears; actions run, "Run now" included; confidential titles; translated words; no fetch

## 3. The palette's view

- [x] 3.1 `shell/search.ts` on the model: combobox and list box, ↑↓, Enter, Mod+Enter, Esc clears then closes, footer with keys, recent list, message hits (D7)
- [x] 3.2 `setPrivate` in `chat/composer/private-badge.ts`; projects open through `openProject`; the source-scan tests read the palette's items and runner
- [x] 3.3 `styles/app/shell/palette.css` on tokens only

## 4. Esc stops a reply

- [x] 4.1 `chat/esc-order.ts` (the order, the setting's preference) and `chat/stop-on-esc.ts` (window listener, one stop at a time) (D9, D10)
- [x] 4.2 Dialogs mark their Esc as taken (`ui/overlay.ts`); the side panel and the selection mode follow the order
- [x] 4.3 "Esc to stop" beside the stop button; setting `esc-stops-reply` (schema, row) and Esc / Esc twice listed in Shortcuts (D11)
- [x] 4.4 Tests: the order (menu, dialog, palette, field, panel, stream), a second Esc, the setting, Esc twice still pausing machines

## 5. Strings

- [x] 5.1 `node scripts/ui-strings.mjs`; pt (tu), es, fr, de, ar; `npm run check:i18n`

## 6. Project tasks (after project-tasks merged)

- [x] 6.0 Rebase on `project-tasks` (R4.9); "Nova tarefa" (project on screen, else own list, field focused), open tasks searchable by title (Enter opens the list), typed words added as a task with Undo; tests; strings (D12)

## 7. Verify

- [x] 7.1 App check on its own Xvfb, fresh HOME, private dbus, mock keyring, claude-haiku-5-5: find an agent's task and run it now, open a setting, toggle the width, stop a long reply with Esc, close a menu with Esc without stopping the reply; light and dark; stop everything by pid
- [x] 7.2 CONTRIBUTING "Before you push", `generate-types.sh --check` (LC_ALL=C), `openspec validate palette-and-stop --strict`
