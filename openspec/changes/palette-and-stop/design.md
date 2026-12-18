## Context

Ctrl+K (`shell/search.ts`) was a modal with a text field and buttons: pinned chats and agents ("Chat with …"), bookmarks, a fixed list of about 30 actions filtered by `includes`, and chats from the local full-text index (`api.search`, an IPC call). Enter clicked the first button; there were no arrow keys, no sections by kind, no projects, tasks, pages beyond the list, or settings. The settings dialog has its own search over the schema (`settings/schema.ts → searchSettings`), and `openSettings(section, id)` opens a setting at its row.

Esc was answered by many handlers with no shared order: popovers (capture on the document, stopping propagation), modals (document), the chat view's side panel (the view's element), fields (their own element: slash menu, suggestion, Vim keys, inline editors, the question card), and Esc twice for the agents' machines (R6.6, capture on the window, independent of the rest). The stop button calls `api.cancel(conversationId)`.

## Research

What the best desktop palettes do, read on 2026-12-18:

- **Raycast** (manual.raycast.com/search-bar; raycast.com/changelog/1-40-0; developers.raycast.com/utilities/react-hooks/usefrecencysorting): ranks exact alias, alias prefix, then title fuzzy score, subtitle and keywords, and frecency; favourites and recent items when empty; Enter runs the primary action, ⌘Enter the secondary, ⌘K opens an action panel; ↑↓, ⌘↑↓ between sections; Esc clears the search, then closes.
- **VS Code** (code.visualstudio.com/docs/getstarted/userinterface): Quick Open matches fuzzily, keeps recently used first, shows each command's keybinding on its row, Ctrl+Enter opens to the side (a secondary action).
- **Slack** (slack.com/help/articles/201374536): Ctrl+K jumps to a conversation, recent ones when empty.
- **Linear, Arc** (their docs refused automated reads; known from use): one Cmd+K for navigation and actions on the current object, grouped by kind, shortcut shown on each row.
- **Claude Code** (code.claude.com/docs/en/interactive-mode): "Esc: interrupt Claude, or close a dialog… When a dialog is open, Esc closes the dialog"; the work done so far is kept. ChatGPT's desktop help lists no stop key (help.openai.com/en/articles/9295241).

What fits a calm personal assistant: one list, few sections, exact/prefix/recent/fuzzy, a footer with the keys, Enter and an optional Mod+Enter, recent items when empty. Not taken: Raycast's action panel per row, aliases, learned per-query picks, a global launcher.

## Goals / Non-Goals

**Goals:** find chats, projects, agents, tasks ("Run now"), pages, settings and actions from one box, fully by keyboard, ranked sensibly, without the network; Esc stops a reply without ever stealing Esc from a menu, dialog, field or the machines' Esc twice.

**Non-Goals:** a launcher outside the app; Raycast's action panel; learned ranking per query; new backend commands.

## Decisions

**D1. Extend, with a model.** `shell/search.ts` stays the palette's entry point and view, rebuilt on three window-free modules so the rules are unit-tested (the project's pattern: `today-model.ts`, `activity-model.ts`): `palette-model.ts` (items, matching, ranking, sections; layer: shell, imports types only), `palette-items.ts` (sources from a plain `PaletteInput` read from `state`), `palette-run.ts` (a closed `PaletteAction` union carried out through injected `PaletteEffects`). The old view's rows were buttons a Tab could reach and Enter clicked; they become options of a list box. Every action it had is kept (labels and translations reused).

**D2. Matching.** Text is folded (NFD, marks removed, lower case). An item matches on its title (and the title's translation unless it is the person's text), then its detail, verb, keywords and section name, in English and translated (`core/i18n.ts → translate`). Levels: exact, prefix, a word's prefix, every query word a word's prefix, contained, fuzzy (letters in order, two or more). A row's verb reads as the start of its title ("Correr agora Resumo da manhã"), so "correr" ranks the task above a setting that merely has "correr" in it (found in the app check). Fuzzy matches show only when fewer than five real ones were found: in the app check, "tema" listed "Iniciar com o sistema" and "Terminal" above the theme actions.

**D3. Ranking.** Group 1: exact, prefix, a word's prefix. Group 2: anything else chosen recently from the palette. Group 3: the rest. Inside a group: the stronger match, the more recent choice, the newer chat, the shorter title. The recent list is the last 8 ids chosen, kept on this device (`cortex.palette.recent`); a frecency counter was not worth its state for a personal app. With a query, sections show at most 5 rows and come in the order of their best item, so the first row is the best overall. Message hits from the local index follow under "In your messages", without the chats already listed.

**D4. Empty query.** Recent choices (5), pinned chats (5), the newest chats (5) and suggested actions (new chat, project, agent, Privado, width, the other theme, Agents, Activity, Settings). A recent switch that is already in effect (the theme in use) is left out. Settings, projects, agents, tasks and archived chats appear only for a query, so the empty palette stays short.

**D5. Agents and tasks.** An agent: Enter opens its page, Mod+Enter starts a chat with it (what the old palette did). A scheduled task: Enter runs it now (`chat_run_task`, the Scheduled page's button), Mod+Enter opens Scheduled. "Run now" has no Undo: the run has already asked the model; a grace delay would slow the palette's most useful action and differ from the Scheduled page. The toast says the run started; an error ("already running") is shown as the page shows it.

**D6. Switches.** Privado: the palette reads the state from the backend, switches it as the model menu does (`setPrivate`, shared in `private-badge.ts`), and says so with "Anular". Theme: the other theme is suggested, all three are found; the toast offers "Anular". Width: the change is visible at once; no toast.

**D7. Keyboard and accessibility.** The field is a `combobox` with `aria-activedescendant` on a `listbox` of `option`s grouped by `group`s named by their headings; the dialog has a hidden heading ("Command palette") and keeps the focus trapped (`ui/overlay.ts → modal`) and returned. ↑↓ move (wrapping), Enter runs, Mod+Enter runs the second action, Esc clears the text first (as Raycast and the settings search) and closes when empty. Rows keep the focus in the field on click. The footer shows the keys and the selected row's second action.

**D8. Privacy (R5.10).** A confidential chat's title shows on its own row, as the sidebar shows it. Its bookmarks are not items, and its message hits show no snippet.

**D9. Who answers Esc.** One pure function, `chat/esc-order.ts → escOwner`, in this order: taken already (`defaultPrevented`: slash menu, suggestion, Vim keys, the palette clearing its text, a dialog closing), an open menu, an open dialog (the palette), a focused field (text fields other than the message box, selects, editable areas, the question card that skips on Esc), the side panel when the focus is in it, the streaming reply of the open chat, then the side panel. `chat/stop-on-esc.ts` listens on the window in the bubble phase, after every other handler, and calls the stop button's `api.cancel`; while that stop is on its way the chat counts as not streaming, so a second Esc does nothing more. The modal now marks its Esc as taken (`preventDefault`), and the chat view's panel and the selection mode use the same order. This replaces "Esc in the message box only" from the audit's proposal: Claude Code stops from anywhere once no dialog takes the key, and the order makes that safe.

**D10. Esc twice (R6.6) is untouched.** It listens in the capture phase on the window and counts every Esc, whoever answers it. So Esc to stop a reply and Esc again within 600 ms also pauses the agents' machines; and Esc Esc meant for the machines also stops the reply in the open chat. Both are an emergency stop, which is what the person means; the toast says what was paused.

**D11. Hint and setting.** Beside the stop button: "Esc to stop" (`aria-hidden`; the button carries `aria-keyshortcuts="Escape"` and the title "Stop (Esc)"). Per the owner's rule (several valid options: a default and a setting), Settings → Shortcuts and keyboard (advanced) has "Esc stops a reply", on by default, for people who press Esc by habit; the same card lists Esc and Esc twice, which cannot be rebound.

**D12. Project tasks (R4.9, after `project-tasks` merged).** The palette uses the existing lists and calls (`chat_tasks_overview`, `chat_tasks`, `chat_add_task`, `chat_remove_task`); it keeps no store. When it opens it reads the open tasks of every list that has any, in the background; a query typed meanwhile is ranked again when they arrive, so opening stays instant. A task is found by its title, shows its list (the project's name, or "Your tasks"), and Enter opens its list: the project's Tasks tab, or Projects for the person's own list. "Nova tarefa" goes where a person on that screen would expect: the project whose page or chat is open, else their own list; it opens that list with the focus in its new-task field, so the task is written where it is seen, with its due day and reminder at hand. With two or more letters typed (not `#tag`), the last action adds the words as a task to that same list, as Raycast's fallback commands do with the query; it is last so it never takes Enter from a real match, and the toast offers Undo (`chat_remove_task`). Tasks show only for a query, like projects.

## Risks / Trade-offs

- Settings are many (≈80): they match only with a query and cap at five rows, so a broad word does not flood the list.
- A field the order does not know (a new inline editor that does not `preventDefault`) would let Esc stop a reply while it is focused; text fields are covered by the selector, and the rule is written in `esc-order.ts` for new code.
- Vim keys keep Esc for Normal mode in the message box; there, Esc from the conversation or the stop button stops the reply.

## Approval and sandboxing

Nothing here runs commands, reads files or lets a model act. "Run now" calls the existing `chat_run_task`, which runs under the task's own approvals (R6.19); Privado and the theme use the existing settings calls.
