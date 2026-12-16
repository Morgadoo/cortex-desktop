# Proposal: pillar-sidebar

## Why

Roadmap phase **R2 (Simples e avançado)**, package R2.6. Report 04 L1 ("Navegação por pilares"), §1.1 (the sidebar today), §3.1–§3.3 (destinations, not modes; the proposed map; the four pillars), §3.6 (the sidebar row of the simple/advanced table) and wireframes 01 and 02; the canonical vision §1 (four pillars Chat · Projetos · Código · Agentes; Código hidden until "sou programador", a repository or advanced options; Ligações and Biblioteca as the single homes of connections and knowledge). R2's "Feito quando": on a fresh install the sidebar shows Chat, Projetos and Agentes, with Ligações and Definições at the bottom; Código appears with "sou programador", when a repository is opened, or with advanced options.

Today the sidebar is driven by `state.mode` (Work / Code / Agents tabs): each tab rewrites the whole sidebar, so projects and chats vanish in Agents; "Agents" is both a mode and a page of the "Context" submenu; "Context" hides eight destinations behind a word from model jargon; "Apps (Preview)" sits in the main navigation; and Scheduled appears twice. R2.2 and R2.3 (the simple/advanced switch and the simple chat) are merged, so the sidebar can now follow the same switch.

## What Changes

- **Pillars replace modes.** The sidebar shows a fixed navigation: New Chat, then the pillars **Chat, Projetos, Código, Agentes** (in that order), and at the bottom the hubs **Biblioteca** and **Ligações**, then **Definições**, then the profile footer. Choosing a pillar opens its page and shows that pillar's own list under the navigation: recent chats (Chat), projects with their chats (Projetos), Code sessions (Código), agents with their latest runs and Scheduled (Agentes). The navigation itself never changes with the pillar.
- **One condition for Código.** The Código entry is shown when `codeVisible()` holds: advanced options on, OR "I'm a programmer" on, OR a Code session exists. R2.7 refines this condition only; the entry also shows while Código is the pillar in use, so the place the user is in is always visible. The pillar works whether or not its entry is shown (shortcut, a Code chat opened from search).
- **The pillar follows the view.** Opening a chat, a project, a Code session, an agent or a page selects the pillar it belongs to (a Code chat selects Código, an agent run selects Agentes); pages outside the pillars (Biblioteca's pages, Ligações) keep the last pillar's list. `state.mode` and the scattered `state.mode = 'agents'` assignments go away; the Code home becomes a property of the home view (`{ kind: 'home', code: true }`).
- **No "Context" submenu.** Its items move to **Biblioteca**: the Biblioteca entry opens the Knowledge page, and every Biblioteca page (Knowledge, Skills, Libraries, Workflows, Resources, Apps, and Instructions, which opens its dialog) shows a row of tabs to the others. R2.10 replaces this with the one Biblioteca page. Agents is reached through its pillar only.
- **"Apps" leaves the main navigation** (report 04 §3.2 and R2.17): it is a Biblioteca tab and a Ctrl+K action.
- **Projetos page.** Choosing Projetos opens a small page listing the projects (each opens its new-chat view) with "New project"; R4.1 adds the per-project page.
- **Keyboard.** ↑/↓/Home/End move between the navigation's entries; Ctrl+Shift+1…4 open Chat, Projetos, Código and Agentes (rebindable, replacing Work/Code/Agents); the active entry is marked `aria-current="page"`. The folded sidebar shows the pillars and hubs as icons.
- **Ctrl+K** offers Chat, Projects, Code and Agents in place of "Switch to Work/Code/Agents", and a "Show/Hide advanced options" switch (simple-mode-chat left this to R2.6).
- **e2e:** the `checklist` journey gets a navigation step (pillars and hubs); `adapt` reaches Knowledge and Agents through Biblioteca and the Agentes pillar.
- New strings in five languages; the Portuguese "Chat" becomes "Chat" (canonical term) and "New Chat" "Novo chat".

## Capabilities

### New Capabilities

- `shell/navigation`: the sidebar's entries and when each shows, what a pillar shows, how the pillar follows the view, Biblioteca's tabs, and the navigation's keys.

### Modified Capabilities

- `chat/streaming-render`: the sidebar redraw rule names the pillar in place of the mode.

## Impact

- Webview only: `shell/sidebar.ts`, `shell/nav.ts`, `shell/chat-list.ts`, `shell/projects.ts`, `shell/search.ts`, `shell/main.ts`, `core/state.ts`, `core/shortcuts.ts`, `chat/home-view.ts`, `chat/send.ts`, `chat/composer/menus.ts`, `chat/conversation-menu.ts`; new pure module `core/pillars.ts` with tests; new `shell/library-tabs.ts` and `pages/projects.ts`; `webview/styles/app/shell/sidebar.css`.
- `e2e/user-journeys/checklist.py`, `adapt.py`, README.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No Rust, no stored format, no network call. Linux, macOS and Windows alike.

## Out of scope

- Refining when Código shows and hiding it from Ctrl+K (R2.7); the one Biblioteca page and its project scope (R2.10, R4.8); the per-project page (R4.1); grouping Code sessions by repository (R3.3).
- The footer's name and monthly spend, the home screen's suggestions, and new screenshots in `docs/screenshots/` (R2.17).
- Moving back/forward and the ≡ menu out of the simple sidebar (report 04 §3.6, wireframe 02): they need shortcuts and Ctrl+K actions first; they stay as they are.
- "Pinned" shown only in advanced mode, and Biblioteca shown only when it has content (report 04 §3.2, §3.6): the wireframes show Biblioteca always, and knowledge (memories) builds up by itself, so Biblioteca always shows; Pinned stays in the Chat list.
- The indicator on Ligações when a connection fails (report 04 §3.4).
- Data or settings migrations (none planned; the old shortcut ids simply stop being read).
