# Proposal: simple-mode-chat

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.3. Report 04 M3 and §3.6 (the simple/advanced table), report 04 §1.2–§1.4 (the inventory of the chat's header, answer actions and menus), report 03 §5 items 6 ("Compositor `+`: 15 entradas, 10 submenus, Escape não fecha") and 14 ("Resultados de pesquisa, páginas e 'Details' expandidos": collapsed by default, one line), report 03 §6 ("Compositor", "Conversa"), and the canonical vision's "simple by default". R2.2 (`settings-basic-advanced`) made "Mostrar opções avançadas" (`prefs.showAdvanced`, off on a new install) the one global switch; the chat still shows everyone the full machinery:

- the `+` menu has 15 entries, 10 of them submenus, and Escape does not close it;
- the chat header has up to 11 elements (outline, bookmarks, outputs, pin, share…);
- each answer has 9 unlabelled icons under it;
- the conversation's ⋯ menu has 18 entries;
- an answer that used tools shows one activity line per run of tools, between its paragraphs;
- the model picker offers "Compare models…" to everyone.

R2.6 (`pillar-sidebar`) depends on this change (`R2.2` and `R2.3` before `R2.6`).

## What Changes

With "Mostrar opções avançadas" **off** (simple mode, the default):

- **`+` menu: four entries and "More…"**: Upload files, Folders ▸ (add a folder), Projects ▸ (use a project) and a "Web search" switch, then "More…", which reveals the rest in the same menu. The four follow report 03 §5 item 6 and report 04 §3.6 (files, folder, project), plus the "Web" control report 03 §6 gives the simple composer, which today exists only inside Tools ▸.
- **Chat header**: the title (which opens the ⋯ menu) and Share; a Code session's Files, Terminal and Changes stay (report 04 §3.6: in Code the agent's options always show). The token meter, outline, bookmarks, outputs and pin are advanced.
- **Answer actions**: Copy, Regenerate (last answer), Good, Bad and ⋯; the ⋯ menu lists the rest with labels (fold, bookmark, edit, branch from here, translate, ask about this answer, read aloud).
- **Conversation ⋯ menu**: Rename, Pin, Move to project, Share or export ▸ (Markdown, PDF, image, copy link), Archive, Delete.
- **Tools in an answer**: a finished answer's activity collapses into **one** summary line ("2 searches · 1 page") at the place of its first activity; it expands to every step.
- **Model picker**: "Compare models…" shows only in advanced mode.

With the switch **on**, every list is today's full list, unchanged.

In both modes: **Escape closes** every popover menu (and gives the focus back to what opened it), and the menus of this change take the keyboard: the focus goes to the first entry, ↑/↓/Home/End move, → opens a `+` submenu and ← leaves it. Turning the switch on or off redraws an open chat.

New strings in five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `chat/simple-mode`: what the chat's `+` menu, header, answer actions, conversation menu and tool activity show in simple and advanced mode, and the keyboard behaviour of those menus.

### Modified Capabilities

- `models/profiles`: the picker's "Compare models…" joins "See all models" as advanced only.

## Impact

- Webview only: `chat/composer/plus-menu.ts`, `chat/chat-view.ts`, `chat/turn-actions.ts`, `chat/conversation-menu.ts`, `chat/transcript.ts`, `chat/composer/pickers.ts`, `chat/speech.ts` (read aloud callable from a menu), `ui/overlay.ts` (Escape and keys in popovers); new pure modules `chat/simple-mode.ts` (the lists per mode, the one-line activity) and `ui/menu-keys.ts` (the key → action map), with tests; `webview/styles/app/chat/*.css` for the "More…" row and labelled menu entries.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No Rust, no stored format, no network call. Linux, macOS and Windows alike.
- The sidebar's ⋯ on a conversation (`shell/nav.ts`) opens the same conversation menu, so it is simplified too.

## Out of scope

- The sidebar by pillars and the Code entry (R2.6, R2.7); the composer's other controls (mode pill, thinking level, voice buttons; report 03 §6 "Compositor" rows 3–5).
- Per-chat tool switches beyond web search, and translating the tool step labels (report 03 item 14's "em inglês" is the i18n work of the step labels, not this change).
- "Descoberta gradual" (an advanced item appearing after first use, report 04 §3.6).
- A switch in the profile menu or Ctrl+K (report 04 §3.6 places it there too; R2.6 redoes those menus).
- Data or settings migrations (none needed: the switch is the existing preference).
