# Design: pillar-sidebar

## Context

See proposal.md for why. Current behaviour, `master` at `17f607e` (R2.2, R2.3, R2.8 and R2.9 merged):

- `core/state.ts` holds `mode: 'work' | 'code' | 'agents'` and `contextOpen`. `shell/sidebar.ts → renderSidebar` draws the top bar, a three-tab `.mode-switch`, then per mode: Agents (New agent, All agents, Scheduled, the agent tree with up to four runs each) or Work/Code (New Chat/New Session, Apps (Preview) in Work, a "Context" toggle with a `.subnav` of Skills, Agents, Knowledge, Connections, Libraries, Workflows, Resources and Instructions, Connections in Code, Scheduled in Work), then projects and chats (`shell/projects.ts`, `shell/chat-list.ts`, which filters chats by `Boolean(c.workdir) === (mode === 'code')`).
- `state.mode` is also read outside the sidebar: `chat/home-view.ts` draws the Code home (folder picker, worktree toggle) when it is `code`; `chat/send.ts` and `chat/composer/menus.ts → workdir()` use `state.workdir` for a new chat only then; `shell/main.ts` keys the home view on it and sets it from links (`cortex://new?mode=code`, opening a chat); `shell/nav.ts → switchMode` (Ctrl+K "Switch to …", shortcuts `work`/`code`/`agents` on Ctrl+Shift+1/2/3); and `conversation-menu.ts`, `composer/menus.ts`, `shell/search.ts` set it to `agents` before opening an agent chat.
- `core/prefs.ts` has `showAdvanced` (`cortex.showAdvanced`) and `programmer` (`cortex.programmer`, stored by the welcome's last step for R2.7). Turning the switch calls `changed()`, which redraws the sidebar.
- `core/connections.ts → openConnections(group?)` opens Ligações; its test requires `shell/sidebar.ts` to call it.

## Goals / Non-Goals

**Goals:** report 04 §3.2's fixed navigation; one list per pillar; the Código entry behind one condition R2.7 can change in one place; no `state.mode` and no Context submenu; everything that was reachable stays reachable; keyboard use.

**Non-Goals:** see proposal, Out of scope.

## Decisions

### D1. A pure navigation model: `core/pillars.ts`

New module (layer: core, no DOM; imports only types from `state.ts`, so no import cycle):

- `type Pillar = 'chat' | 'projects' | 'code' | 'agents'`, `PILLARS` in canonical order, and `type Hub = 'library' | 'connections'`.
- `codeVisible({ advanced, programmer, codeSessions })` → `advanced || programmer || codeSessions > 0`. The one condition for the Código entry; R2.7 changes only this function and its test.
- `navEntries(conditions, current)` → `{ pillars, hubs }`: the pillars to draw (Código only when `codeVisible` or `current === 'code'`) and the bottom entries `['library', 'connections', 'settings']`. The sidebar draws exactly this; the tests assert it per condition.
- `pillarOf(view, conversations)` → the pillar a view belongs to, or `null` for views outside the pillars. Home: `code` → code, `agentId` → agents, `projectId` → projects, else chat. Chat: its conversation's `workdir` → code, `agentId` → agents, `projectId` → projects, else chat (unknown conversation → null). Agent → agents. Pages: `agents`, `scheduled` → agents; `projects` → projects; `chats` → chat; the rest → null. Compare → chat.
- `pillarView(pillar)` → where choosing a pillar goes: Chat → `{ kind: 'home' }`, Projetos → `{ kind: 'page', page: 'projects' }`, Código → `{ kind: 'home', code: true }`, Agentes → `{ kind: 'page', page: 'agents' }`.
- `LIBRARY_PAGES` (knowledge, skills, libraries, workflows, resources, apps) and `isLibraryPage(view)`, for Biblioteca's active state and tabs.

Why a module of its own: the rules ("which entries for which conditions", "which pillar for which view") are what the tests must pin, and they do not need a window.

### D2. `state.pillar` replaces `state.mode`, and follows the view

`state.mode` and `state.contextOpen` are removed; `state.pillar: Pillar` starts at `chat`. `navigate`, `back` and `forward` set `state.pillar = pillarOf(view, state.conversations) ?? state.pillar` after changing the view, so:

- opening a Code chat from search, a link or a shortcut selects Código; an agent's chat selects Agentes; the assignments `state.mode = 'agents'` before `navigate` in `conversation-menu.ts`, `composer/menus.ts` and `shell/search.ts` are deleted;
- Ligações, Biblioteca pages and settings keep the pillar (and its list) the user came from.

The Code home is the view `{ kind: 'home', code: true }` instead of "home while mode is code": `home-view.ts`, `send.ts` and `composer/menus.ts → workdir()` read `view.code`; `main.ts → viewKey` and `HomeView.key` include it. A `cortex://new` link with `mode=code` opens that view (the Rust side and the link format are unchanged).

Why derive rather than store per click only: the old mode drifted from what was on screen (a Code chat opened from Ctrl+K while in Work left the Work list); deriving from the view keeps sidebar and main area in step, and one rule replaces three hand-written assignments.

### D3. The sidebar

`renderSidebar()` draws, top to bottom:

1. The top bar as today (≡, fold, back, forward, search).
2. `nav.sidebar-nav` (`aria-label="Main navigation"`): New Chat, then one entry per `navEntries().pillars` (icons: chat, folder, code, user). An entry is active when it is `state.pillar` and the view is not a page outside the pillars; it carries `aria-current="page"` when active.
3. `.sidebar-scroll` with the pillar's list:
   - **Chat**: `renderConversations('chats')` (pinned agents and chats, then chats without workdir, project or agent, as Work showed).
   - **Projetos**: `renderProjects()` (today's section).
   - **Código**: `renderConversations('sessions')` (chats with a workdir) with a `+` in its heading that opens the Code home.
   - **Agentes**: the agent tree with runs (today's `renderAgents`), a `+` in its heading for New agent, and a Scheduled entry.
4. `nav.sidebar-hubs` (`aria-label="Places"`): Biblioteca (opens Knowledge; active on any `LIBRARY_PAGES` view), Ligações (`openConnections()`; active on the connections page), Definições (`openSettings()`).
5. The footer as today (R2.17 changes it).

The `.mode-switch`, the Context toggle and `.subnav`, "All agents", "New Session" and Apps (Preview) go. Folded, the sidebar shows the top bar, New Chat, the pillars and the hubs as icon buttons with titles.

### D4. Biblioteca's tabs (until R2.10)

New `shell/library-tabs.ts` draws a tab row (`role="tablist"`): Knowledge, Skills, Libraries, Workflows, Resources, Apps, Instructions (the last opens the instructions dialog, as the Context submenu did). `main.ts → renderMain` puts it above the page when `isLibraryPage(view)`; the pages themselves are not touched (R2.16 is changing `canvas/`, and R2.10 rebuilds these pages anyway). This keeps every Context item reachable in two clicks without a submenu in the navigation.

### D5. The Projetos page

New `pages/projects.ts → ProjectsPage` (layer: pages): header "Projects" with "New project", then one row per project (icon, name, how many chats) that opens its new-chat view, or an empty state with the same button. `newProject()` moves here from `shell/projects.ts`, which calls it for the section's `+`. R4.1 replaces the row's target with the project page.

### D6. Keys

- `nav.sidebar-nav` and `nav.sidebar-hubs` together are one list for ↑/↓/Home/End, computed with `ui/menu-keys.ts → menuKey` (only `move` is applied; Escape and ←/→ do nothing here). Tab still moves in and out as usual.
- `core/shortcuts.ts`: actions `work`/`code`/`agents` become `chat`, `projects`, `code`, `agents` (named after the pillar, so `isPillar(action)` opens it) on Mod+Shift+1…4, labelled Chat, Projects, Code, Agents. A binding saved for `work` is no longer read, and one saved for `code` now opens Code at its new place in the order (no migration, per the project rules).
- Ctrl+K: "Switch to Work/Code/Agents" become Chat, Projects, Code and Agents (each `openPillar`), plus "Show advanced options"/"Hide advanced options", which flips `showAdvanced` and calls `changed()`. R2.7 decides whether Code shows there.

`shell/nav.ts → switchMode` becomes `openPillar(pillar)`: `navigate(pillarView(pillar))`, and New Chat also focuses the composer as today.

### D7. Strings

New: "Main navigation", "Places", the Projetos page's texts, "Show advanced options"/"Hide advanced options" in Ctrl+K if missing, `{0} chats`/"1 chat". Labels Chat, Projects, Code, Agents, Library, Connections, Settings, Knowledge, Skills, Libraries, Workflows, Resources, Apps, Instructions, Scheduled exist. Portuguese "Chat" becomes "Chat" (canon: "Chat" is the pillar's name, never "Conversa") and "New Chat" becomes "Novo chat" (wireframes).

### Approval and sandboxing

Nothing here runs commands, reads files or lets a model act. Picking a Code folder keeps its existing approval (`approveCodeFolder`), unchanged.

### Platforms

Webview only; Linux, macOS and Windows alike. Mod is Ctrl, or Cmd on macOS, as for every shortcut.

## Risks / Trade-offs

- **Users of the Work/Code/Agents tabs lose a habit.** The same lists are one click away as pillars, and Ctrl+Shift+1…4 still switch (with Projetos now at 2).
- **The pillar follows the view**, so opening a project chat from Ctrl+K switches the sidebar to Projetos. That is the point (the sidebar shows where you are), but it moves the list under the user; pages outside the pillars never do.
- **Biblioteca's tab row is interim.** It is drawn outside the pages so R2.10 can remove it in one place.
- **Código hidden on a fresh install**: a user who wants it turns on advanced options or "I'm a programmer"; opening a Code chat or Ctrl+Shift+3 still works and shows the entry while there.
