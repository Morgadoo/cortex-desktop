# Proposal: project-page

## Why

Roadmap phase **R4 (Projetos)**, package R4.1. Sources: report 08 §4.4 (the project page: a header, then the tabs Caderno · Decisões · Ficheiros · Chats · Memórias); report 04 L2 (a project page with the shared knowledge in place of the "Project settings" dialog); report 03 §5 item 9 (no project page; the instructions should be in sight) and item 29 (nothing happens after a project is created: open its page at once). R4's "Feito quando": "A página do projeto tem as abas Caderno · Decisões · Ficheiros · Chats · Memórias e abre logo ao criar o projeto."

Today a project has no page. Choosing it in the sidebar or on the Projects page opens an empty new chat in it; its instructions, tone, files and sharing switch live in a dialog reached from the sidebar row's "…" menu. A new project opens nothing: the user is left on the list.

## What Changes

- **A project page** replaces the new-chat view as the place a project opens. It has:
  - a header with the project's icon and name, a **New chat** button (a new chat in the project) and a **Project settings** button;
  - the project's **instructions**, in sight under the name, editable in place (Edit, then Save or Cancel); a project with none says what they are for and offers to add them;
  - five tabs, **Notebook · Decisions · Files · Chats · Memories** (Caderno · Decisões · Ficheiros · Chats · Memórias), with counts where the page knows them.
- **What the tabs show now.**
  - **Chats**: the project's chats (not archived), newest first, with their preview and how long ago; one opens the chat. Empty: a "New chat" action.
  - **Memories**: the facts that apply only in this project (the assistant already saves facts scoped to the project it is chatting in); the user adds, edits and deletes them here. When memory is off, the tab says chats do not use them and links to Library → Memories.
  - **Files**: the project's reference files, which today live in the settings dialog: the list, and "Add files". R4.6 adds the project's artifacts here.
  - **Notebook** and **Decisions**: an honest empty state that says the project has none yet and points to the instructions; it promises no feature. R4.3 and R4.4 fill them.
- **Creating a project opens its page** (from the sidebar's `+` and the Projects page).
- **Navigation**: the sidebar's project rows, the Projects page's rows and a chat's project crumb open the page; the page belongs to the Projects pillar; the tab is part of the view, so Back and Forward walk tabs as they do the Library's; deleting the project shown goes back to the Projects page.
- **Keyboard and assistive technology**: the tabs are a tab list with roving focus (←/→, Home, End), a visible focus ring, `aria-selected`, `aria-controls` and a labelled tab panel.
- **The settings dialog shrinks** to what is not on the page: name, icon, tone and "Use other chats as context". Instructions and files move to the page.
- **Backend**: `chat_add_memory` takes an optional `projectId`, so a fact added on the page is scoped to the project.
- An offline user journey `projects` (no model) and unit tests; new strings in five languages (European Portuguese with "tu").

## Capabilities

### New Capabilities

- `projects/project-page`: the project page: when it opens, its header and editable instructions, its tabs and what each shows now, its keyboard behaviour, and how it takes part in navigation.

### Modified Capabilities

None. `shell/navigation` already says a page that belongs to a pillar selects it, and that Projects opens the list of projects; the project page is such a page.

## Impact

- Webview: new `webview/pages/app/core/project-page.ts` (pure: tabs, view, filters, keys) with tests; new `webview/pages/app/pages/project-home.ts` (the page and its tab registry), `pages/project-panels.ts` (the tabs' contents), `pages/project-settings.ts` (the reduced dialog, moved out of `shell/projects.ts`); changes in `core/state.ts` (`View`), `core/pillars.ts`, `shell/main.ts`, `shell/projects.ts`, `pages/projects.ts`, `chat/chat-view.ts`, `core/api.ts`; styles in a new `webview/styles/app/pages/project-page.css`.
- Rust: `chat_add_memory` (`src-tauri/src/chat/commands/knowledge_commands.rs`) and `grounding/memory.rs` (a project-scoped add, tested).
- `e2e/user-journeys/projects.py`, `run.sh`, `README.md`.
- `src-tauri/i18n/{pt,es,fr,de,ar}.json` and `catalog.json`.
- No stored format change, no network call. Linux, macOS and Windows alike.

## Out of scope

- The Notebook (R4.3), the decision log (R4.4), the project's artifacts and "save to a folder" (R4.6), chat cards, `share_mode` and "exclude this chat from sharing" (R4.2), "A usar: instruções + 2 chats" at the top of the chat (R4.2/R4.3), search in the project (R4.5), the Library's "all / this project" scope (R4.8).
- A composer on the project page (report 08's sketch puts one at the top): the New chat button opens the project's new-chat view, which has the composer; a second composer would duplicate drafts and attachments.
- Moving tone and the sharing switch onto the page: R4.2 reworks sharing; until then they stay in the smaller dialog.
- No data or settings migration (project rule).
