## Why

Roadmap phase **R2 (simple and polished by default)**, new package R2.22 `palette-and-stop` (plan row added on 2026-12-18 as "auditoria UX 17/12"). It comes from the UX audit of 17/12, report U2 "Avançado": U2-11 and U2-12, and the synthesis's wave 2 ("Ctrl+K like Raycast and Esc to stop").

- **U2-11.** Ctrl+K found chats and a fixed list of actions only. "resumo" found conversations but not the agent "Resumo da manhã"; "atividade" found nothing. A person who works from the keyboard had to click through menus to run an agent's task, open a page or reach a setting.
- **U2-12.** Nothing stopped a streaming reply from the keyboard. Claude Code and Claude's apps stop on Esc; here only the stop button did. "Esc twice" (R6.6, pausing the agents' machines) existed but was not listed among the shortcuts.

## What Changes

- **The palette finds everything a person names**, from what the window already holds, with no network call: chats (archived ones when searched), projects, agents (Enter opens the agent, Mod+Enter starts a chat with it), each scheduled task (Enter runs it now), pages (pillars, Activity, Scheduled, the Library's tabs, Ligações), every setting (opened at its row) and actions: new chat, new project, new agent, Privado on/off, normal or full width, light/dark/system theme, plus the actions it had. After `project-tasks` (R4.9) merged: "Nova tarefa" (the project on screen, else the person's own list), the open tasks of every list found by title, and the typed words added as a task.
- **Ranking like Raycast's root search:** exact and prefix matches first, then what was chosen from the palette recently, then looser and fuzzy matches; accents and case do not matter, and the interface language's words match as well as English ("correr" finds "Run now"). Results come in a few sections (at most five rows each), ordered by their best match.
- **Empty query:** recent choices, pinned chats, the newest chats and a short list of actions. `#tag` still filters chats; what was said in chats still comes from the local index.
- **Keyboard and screen readers:** a combobox with a list box: ↑/↓ move, Enter runs, Mod+Enter runs the second action when the row has one, Esc clears the text and then closes; a footer shows these keys; focus stays trapped in the dialog and returns where it was.
- **What it did:** "Run now" says that the run started; Privado and the theme say what changed, with "Anular".
- **Esc stops a reply**, the same as the stop button, once nothing else answers it, in one order: a field or menu that took the key, an open menu, a dialog (the palette is one), a focused field, the side panel when the focus is in it, the streaming reply, then the side panel. A second Esc does nothing more to the reply. Esc twice (R6.6) keeps working as before. "Esc para parar" shows beside the stop button. Settings → Shortcuts and keyboard (advanced) lists Esc and Esc twice, and has "Esc stops a reply" (on by default) for people who press Esc out of habit.
- **R5.10:** a confidential chat shows its title on its own row, as the sidebar does, and never its bookmarks' or messages' text.

## Out of scope

- A launcher outside the app (Raycast's global bar): the quick-ask bar already exists.
- Learned ranking per query (Raycast's "picks for a given query"), aliases, hotkeys per item, an action panel per row (Raycast's ⌘K): more than a calm personal assistant needs.
- Pausing a task from the palette ("Pausar", U2-11's proposal): the Scheduled page has it; Mod+Enter opens it.

## Capabilities

### New Capabilities

- `shell/command-palette`: what Ctrl+K finds, how it ranks and groups it, its empty state, keys, actions and toasts, privacy and no network.
- `chat/stop-reply`: Esc stops a streaming reply, the order of who answers Esc, the hint and the setting.

### Modified Capabilities

None. `shell/navigation`'s requirement on the palette's pillar actions still holds as written.

## Impact

- New: `webview/pages/app/shell/palette-model.ts`, `palette-items.ts`, `palette-run.ts` (+ `palette-model.test.ts`); `chat/esc-order.ts` (+ test), `chat/stop-on-esc.ts`; `styles/app/shell/palette.css`.
- Changed: `shell/search.ts` (the palette's view, rebuilt on the model), `shell/main.ts`, `chat/chat-view.ts` (the panel's Esc), `chat/composer/composer.ts` (hint), `chat/composer/private-badge.ts` (`setPrivate`), `chat/conversation-menu.ts`, `ui/overlay.ts` (a dialog's Esc is marked taken), `settings/general.ts`, `src-tauri/src/settings/schema.rs` and the generated settings; two source-scan tests now look at the palette's items and runner; strings in five languages.
- Platforms: Linux, macOS and Windows alike; Mod is Ctrl, or Cmd on macOS.
- No data migration; one local preference (`cortex.palette.recent`, `cortex.escStopsReply`).
