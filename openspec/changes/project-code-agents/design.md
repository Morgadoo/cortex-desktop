# Design

## Context

R4.11 · Projetos. In `webview/pages/app`, `pages/project-home.ts` maps six tabs to panels, `pages/repo-board.ts` resolves a board by repository ID, and `pages/agents.ts` starts from the workforce. Today a person who remembers the project must also remember two other names. R4.10 proposes one shortcut to a board. Extend that relationship once; avoid keeping both a primary repository field and a list.

## Goals / Non-Goals

Make “What needs me on Garden?” a project question and “What is running anywhere?” an Agentes question. Keep the four pillars in `goal.md`. Organisation means ownership and continuity here. No teams, invitations, new cloud service, editor or voice controller.

## Research · public pages read 19 December 2026

The home column describes the documented starting surface or example shown. A dash means the source does not establish a dedicated home. The last column is a Cortex proposal.

| Reference | Organisation unit | Code and agent attachment | Home or starting surface | Navigation → decision for Cortex |
|---|---|---|---|---|
| [Orca](https://github.com/stablyai/orca#readme) | Repository / parallel worktree | Isolated workspaces let agents edit concurrently | Development workspace with review tools | Switch worktrees → put isolation under the task; show its repository in review |
| [T3 Code](https://t3.codes/) | Thread | Multiple harnesses, model switching and inline Git differences | Thread with change summary and branch | Review before push → keep one task surface and one advanced execution selector |
| [Claude Desktop projects](https://support.claude.com/en/articles/9517075-what-are-projects) | Classic project | Chats, documents, code as knowledge and instructions; no executor implied | Project history and knowledge | Enter by project → keep instructions visible and distinguish reference files from editable repositories |
| [Claude Code desktop](https://code.claude.com/docs/en/desktop) | Session and folders | Local Git branch and optional isolated worktree in Runs on | Session setup | Open another session or archive → make resuming distinct from starting new work |
| [Grok Bot](https://grok.com/news/introducing-grok-bot) | Teammate and thread | Specialists work on their own computer and return for approval | Message a Bot | Resume the thread → use role names and show the pending decision first |
| [Grok Build](https://docs.grok.com/build/agents-window) · [Projects](https://docs.grok.com/build/agents-window/agent/projects) | Named project | Eligible cloud agent chats join a project; changes return for review | Agents Window with Projects sidebar | Drag or use Add to Project → give every drag a named menu action |
| [Codex app](https://developers.openai.com/codex/app) · [review](https://developers.openai.com/codex/app/review) | Project and chat | Parallel work; diff by file, inline feedback and staging | Desktop sidebar and new chat | Follow a result into a particular change → link the task review directly, keep merge separate |
| [Skydive](https://openai.com/index/meet-skydive/) | Live desktop session | Voice and text steer the same computer actions; no repository hierarchy described | Overlay on current work | Visible stop and interruption → keep Stop reachable on a live run after navigation |
| [Raycast Agents](https://www.raycast.com/agents) | Project and thread | Claude Code and Codex, parallel worktrees and changes | Projects, Recents, Done; Threads and Activity with a year of PRs | Return by recency or activity → show personal dated sources, omit team scores |
| [Linear](https://linear.app/docs/conceptual-model) | Workspace, teams owning issues, projects grouping deliverables | Issues connect work across teams; no required executor in this model | Team workflow or filtered view | Views reuse issues → give one local project many views; omit team administration |

The strongest combination for a personal app is Claude's project context and Linear's views. A repository-first hierarchy like a coding workspace would give a research project nowhere to start. Orca and Codex become useful one level down, where concurrent edits and inspection matter. `docs/feature-parity.md` already records T3 control styling: use existing tokens, badges, popovers and focus rings. `docs/extensoes.md` discusses extension trust; appearing in a project confers no such trust. Keep the approval ordering established in the archived `today-home` and `agent-needs-you-list` designs.

## Decisions

**What stays separate inside a project.** [Claude's projects guide](https://support.claude.com/en/articles/9517075-what-are-projects) also describes a beta with one conversation per project. Keep the classic multiple-chat pattern: a person can resume the budget discussion while a developer works on the website. The notebook and decisions carry agreed context between those threads under the existing sharing rules. Files supply references, memories retain relevant facts, and a task links back to the decision that prompted it. Opening the project never combines transcripts.

**One switcher, explicit scope.** In Projetos, the project name opens a searchable list (recent first, then alphabetical, plus All projects and New project). Arrows and Enter choose, Escape restores focus. All returns to the project index. Switch to another project at its landing tab; prompt before discarding an unsaved edit. In global Chat, Código and Agentes the same picker filters the current list (All, named, No project). Show scope in the heading, clear in one click, never silently carry a filter into another pillar. Creating from a project preselects it visibly; a global filter alone never assigns work. Back restores scope, scroll and invoking row. Resolve by ID and disambiguate equal names with icon and short ID.

**Project landing page, example in pt-PT:**

```text
Jardim ▾                         Novo chat   Definições
Instruções: …                    Editar
Resumo  Tarefas (3)  Código  Agentes  Caderno  Decisões  Ficheiros  Chats  Memórias
Precisa de ti    Rever alteração em Site → Ver alterações
Tarefas abertas  Escolher fotografias → Ver todas
Agentes a trabalhar   Pesquisa na Web · A verificar fontes → Abrir · Parar
Chats recentes   Orçamento → Continuar
Atividade        Ontem · Site · Alteração integrada → Abrir tarefa
```

Keep three rows per section with a scoped “Ver tudo”; prioritise the chosen next task, then due date, otherwise latest first. Suppress empty blocks; a new project offers “Começa um chat” and “Cria uma tarefa”. Mask confidential titles. Use a single column on narrow windows with a scrollable tab strip that reveals focus. Preserve explicit deep links and the advanced Notebook preference. Activity initially uses available task/run/chat summaries; [R6.31](../home-activity-days/design.md) adds date navigation. Project chat opens the same conversation as [global Chat](../chat-organisation/design.md).

**Code.** Show Código for linked repositories or when the shell exposes Code; offer the first link via advanced project settings otherwise. Use “Adicionar repositório”, then the existing approved repository picker. Global Código nests project → named repository → task → worktree, preserving loose sessions under No repository. A standalone repository belongs under No project. Display the repository name, with path details on demand. A project to-do may link to a code task by ID; completing one never silently closes the other.

**Agents.** Project Agentes and global Agentes resolve the same agent IDs. Offer editable examples, never pre-create them:

| Role | Model choice | Harness | Initial scope |
|---|---|---|---|
| Developer | Inteligente | Cortex | Selected task worktree |
| Web researcher | Equilibrado | Cortex | Approved web tools, no repository needed |
| Reviewer | Compatible configured model | Codex via ACP when explicitly selected | Selected diff, read-only |

Start with role and request. Under “Mostrar opções avançadas” show model, harness and provider profile. The native Cortex Code engine displays as **Cortex** (F6/R3.16). R3.13 supplies compatible ACP choices: Claude Code through Claude Agent, Codex, Mistral Vibe and OpenCode. Only offer supported model pairs and execution modes; do not assume a code adapter can run a general routine. A task override wins over the chosen role, then the repository default, then Cortex. Resolve and show the effective model and runner before sending; freeze both on the run. `chat/task-agent.ts` already separates task execution from the composer model. R3.15 limits provider access. Missing adapter, incompatible model, private-mode conflict or unenforceable scope blocks submission with a route to settings. Never install or switch providers implicitly.

**Choosing a target.** [Grok Build Projects](https://docs.grok.com/build/agents-window/agent/projects) lets a coordinator ask for access to another repository. In Cortex the person chooses the destination. With one linked repository, show its name preselected. With several, ask “Em que repositório?” and list only those in this project. With none, offer to link one or keep a regular project task. Research can start without this step. If a global agent page opens a task owned by another project, offer to open that project and choose one of its agents there. Keep the original draft separate. Never transfer its instructions or attachments across the boundary.

**Walkthrough.** From a Garden decision choose Create task, then link a code task in Site. Confirm the developer and worktree. While it runs, open the researcher's report from Agentes filtered to Garden. Return via the project badge, inspect Site's diff, request a reviewer on that revision and approve any merge separately. The activity item returns to that task even if another repository has a task with the same title.

**Review across repositories.** The [Codex review pane](https://developers.openai.com/codex/app/review) distinguishes a last-turn view across repositories from staging in one selected repository. In Cortex, show all pending reviews on Overview. Opening one shows `Jardim → Site → Atualizar preços`, branch and revision above the changed files. Choosing API returns to API's task list. Never carry a diff selection, reviewer request or approval across repositories. If the branch advances, mark the old review out of date and require inspection of the new diff before approval.

## Layers, approvals and risks

Store optional owner IDs in local repository and agent metadata, with project identity in storage (layer 0), agent resolution in automation (2), thin IPC commands and shared webview selectors. Validate owner IDs at save and launch. Linking reads metadata only. Use existing folder approval, task sandbox, egress, budgets, tool approvals and explicit Git confirmations. External work requiring mediation waits for R6.14. A link never sends project knowledge or grants file access.

One owner keeps the default unambiguous. For reassignment show both projects and require confirmation; block while work runs. Before project deletion disclose detached resources and keep existing deletion rules for project content. Keep historical attribution by ID, hide unavailable names and exclude old runs from the new owner's history. If a folder disappears offer reconnection without starting work. Test the same routes on Linux, macOS and Windows.
