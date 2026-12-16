# Design: simple-mode-chat

## Context

See proposal.md for why. Current behaviour, `master` at `a71190c` (R2.2 merged):

- `core/prefs.ts` has `showAdvanced` (`cortex.showAdvanced`, off by default), the switch at the foot of Settings' navigation. Turning it calls `changed()`, which makes an open chat draw its header again (`ChatView.update()`), not its transcript. Today it hides only the token meter, Code's Debug panel, "See all models" and some settings.
- `chat/composer/plus-menu.ts → openPlusMenu` builds 15 entries (items and `sub(…)` rows with a flyout) in one `popover()`.
- `chat/chat-view.ts → renderHeader` builds the title button (it opens `conversationMenu`), Files/Terminal/Changes/Debug for a Code session, the meter, outline, bookmarks, outputs, pin and share.
- `chat/turn-actions.ts → renderActions` builds the version switcher, good, bad, regenerate (last answer), copy, fold (long answers), bookmark, edit, branch here (not last), translate, ⚡ actions and read aloud. Translate, ⚡ and branch open popovers anchored on their own button.
- `chat/conversation-menu.ts → conversationMenu` builds 18 entries; `shell/nav.ts` opens it from a sidebar row too.
- `chat/transcript.ts → segmentParts` cuts an answer into standalone parts and activity groups; `renderGroup` draws each group as a `<details class="activity">` with a one-line summary (`groupSummary`), folded once the answer is done.
- `ui/overlay.ts → popover` closes on an outside click only; there is no Escape and no keyboard movement. The slash menu (`composer/menus.ts`) is a popover anchored on the textarea, whose own keydown handler moves through it and closes it on Escape.

## Goals / Non-Goals

**Goals:** report 04 §3.6's simple column for the `+` menu, header, answer actions and ⋯ menu; one activity line per finished answer; Escape and arrow keys in menus; everything unchanged with the switch on.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. One pure module holds the lists per mode

New `chat/simple-mode.ts` (layer: chat, no DOM, no imports beyond types) exports, for each surface, the ordered entry ids per mode, and a `visible(surface, advanced)` lookup:

| Surface | Simple | Advanced (today's order) |
|---|---|---|
| `plus` | upload, folders, projects, web-search, more | upload, recent, improve, folders, skills, knowledge, connectors, projects, libraries, workflows, chats, canvas, image, tools, reset |
| `header` | title, code (Files/Terminal/Changes when the chat has a folder), share | title, code, debug, usage, outline, bookmarks, outputs, pin, share |
| `turn` | copy, regenerate, good, bad, more | good, bad, regenerate, copy, fold, bookmark, edit, branch, translate, actions, read-aloud |
| `conversation` | rename, pin, move, share-export, archive, delete | rename, pin, move, branch, agent, select, markdown, link, beside, window, pdf, image, json, settings, unread, tags, archive, delete |

Plus `moreOf(surface)`: what "More…" (plus) or ⋯ (turn) adds, i.e. the advanced ids not in the simple list, in advanced order. The renderers build a map id → element (or menu row) and draw the ids the module gives; an id whose element does not apply (no regenerate on an earlier answer, no bookmarks yet) is simply null. The tests assert the lists, so a change to what simple mode shows is a deliberate test change.

Why a table and not `if (advanced)` at each element: one place to read and test "what does simple mode show", and the menus' order per mode is visible at a glance. The renderers keep building their elements as today.

### D2. The `+` menu's four entries

Upload files, Folders ▸, Projects ▸ (reports 03 §5 item 6 and 04 §3.6: "Adicionar ficheiros · Adicionar pasta · Usar projeto") and a **Web search** switch: report 03 §6 gives the simple composer a "Web" control, and today web search can only be turned off inside Tools ▸, which is advanced. The switch is the same per-composer `toolsOff` as the Tools ▸ row (`TOOL_GROUPS[0]`), so both stay in step. Recent files, Create an image and Connectors go under "More…" as report 04 says.

"More…" replaces itself, in the open menu, with the rest of the advanced list (in advanced order, without the four already shown), and moves the focus to the first entry it added; the grown menu is moved so it stays on screen (upward when it opened above the `+`). It is not remembered: the next `+` opens simple again. With the switch on the menu is today's 15 entries.

### D3. Answer actions: a labelled ⋯ menu

In simple mode the row under an answer is the version switcher (when there are versions), Copy, Regenerate (last answer only, as today), Good, Bad, ⋯ and the time. ⋯ opens a menu with labels (report 04 criticises 9 unlabelled icons): Fold this answer (long answers), Bookmark / Remove bookmark, Edit answer, Branch from here (not the last answer), Translate…, Ask about this answer…, Read aloud.

The actions that opened a popover on their own button (translate, ⚡ actions, branch here) are split into an `open…(anchor, …)` function and the button that calls it with itself; the ⋯ menu calls the same function with the ⋯ button as anchor (`popover()` closes the ⋯ menu first). Bookmark becomes `toggleBookmark(turn, id)` used by both. Edit and fold act on `anchor.closest('.turn-assistant')`. Read aloud keeps its stop state on its button (`speech.ts`), so from the menu the real read-aloud button is put into the row, before the time, and clicked: the user then sees where to stop it.

With the switch on, the row is today's icons. The ⚡ answer actions and their editor move from `turn-actions.ts` to a new `chat/answer-actions.ts` (layer: chat), which keeps `turn-actions.ts` under the 800-line limit of `measure-plan.py`.

### D4. Conversation menu: "Share or export ▸"

Simple: Rename, Pin/Unpin, Move to project, Share or export…, Archive/Unarchive, Delete. "Share or export…" opens a second menu at the same anchor (as "Continue with an agent…" does today) with Export as Markdown, Print or save as PDF, Export as image and Copy link. JSON export, tags, unread, settings, select, branch, agent, beside and new window are advanced. The sidebar's ⋯ uses the same function, so it follows too.

### D5. The header

Simple: the crumbs and title (its chevron opens the ⋯ menu), a Code session's Files/Terminal/Changes, Share. Advanced: today's header. Pin moves out of the simple header because Pin is in the ⋯ menu (report 04 §3.6: "Título · Partilhar · ⋯").

### D6. One activity line per finished answer

`collapseActivity(segments)` in `simple-mode.ts`: for a finished answer, every activity group is merged into one group at the place of the first one; standalone parts (text, cards, images, notices, knowledge pills) keep their order. `renderParts` applies it when the answer is not live and the switch is off, so `renderGroup` draws one `<details>` whose summary is `groupSummary` of all the steps ("2 searches · 1 page"), folded; opening it shows every step as today. While an answer streams nothing changes (`live-turn.ts` draws groups as they come; the finished answer is drawn again by `renderAssistantTurn`). Advanced keeps a line per run of tools.

Why merge rather than hide: report 03 item 14 asks for "Recolhido por omissão" with one line; the steps stay one click away, nothing is dropped.

### D7. Escape and keys in popovers

`popover(anchor, content, placement, options?)` gets a document keydown listener in the capture phase, removed on close:

- **Escape** closes the popover and, if the focus was inside it, gives it back to the anchor; the event stops there, so the chat's own Escape (closing a side panel) does not fire as well. Exception: when the anchor is a text field and the key comes from it (the slash menu on the composer's textarea), the popover does nothing: the composer's handler owns those keys, as today.
- With the focus inside the popover: **↓/↑** move to the next/previous focusable entry (buttons and switches, in the open flyout if the focus is in it, else in the menu), wrapping; **Home/End** go to the first/last; **→** on a submenu row (`.has-sub`) opens it, and the `+` menu focuses the flyout's first entry once it is filled; **←** in a flyout goes back to its row and closes the flyout. ←/→ in a text field are left to the field.
- `options.focus: true` moves the focus to the first entry when the popover opens. The `+` menu, the conversation menu and its share menu, the header's share menu and the answer ⋯ menu use it; other popovers (the model picker, the slash menu) do not, so a click there does not take the focus from the composer.

The key → action mapping is a pure function in new `ui/menu-keys.ts` (layer: ui, no DOM): `menuKey(key, { index, count, inSub, onSub, inText })` → `close | move(i) | openSub | leaveSub | null`, tested; `overlay.ts` applies it to the DOM.

### D8. Switching modes redraws an open chat

`ChatView` remembers the mode its transcript was drawn in (as `drawnPending`); `update()` draws the transcript again when `showAdvanced` differs, so the answer rows and activity lines follow the switch at once. The header is already redrawn by `update()`.

### D9. "Compare models…"

`pickers.ts` adds the entry only when `showAdvanced` is on (and, as today, on the home view with more than one model). The `models/profiles` requirement on the picker gains this, keeping its two scenarios.

### Approval and sandboxing

Nothing here runs commands, reads files or lets a model act; the web search switch only removes or restores `web_search` from the tools offered for messages sent from this composer, as Tools ▸ already does.

### Platforms

Webview only; Linux, macOS and Windows alike. Keys are the same on the three (no modifier keys involved).

## Risks / Trade-offs

- **Hidden features are harder to find in simple mode.** Everything stays one step away (More…, ⋯, Share or export ▸) or behind the switch; nothing is removed.
- **Global Escape in popovers** could swallow an Escape another handler expected. Only while a popover is open, and the text-field exception keeps the slash menu as it is.
- **Moving tool lines changes reading order** for answers that alternate text and tools. The merged line sits where the first activity was, before the text that followed it, which is where the work started.
