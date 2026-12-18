## Context

The plain new chat (`chat/home-view.ts`) shows a greeting, the message box and four generic suggestions (`core/welcome.ts → homeSuggestions`). The data a "today" view needs is already in the window: `state.approvals`, `state.live`, `state.conversations`, `state.projects`, `state.agents`, `state.scheduledTasks` (loaded at start by `watchActivity`, R6.18) and `state.codeTasks`. The Activity list's model (`pages/activity-model.ts`, R6.18) already turns them into "Needs you", "Working" and "Done" rows with the confidential rule (R5.10). Planned runs come from `chat_task_calendar` (the Scheduled page's calendar). Calendars are ICS links or files set up in Ligações (`grounding/calendar.rs`); today they are read only by the assistant's `calendar_events` tool, which fetches links every time.

## Research (17/12)

Pages read (SearXNG was mostly blocked by CAPTCHAs, so known docs were fetched directly):

- Things 3: Today is a short morning visit; calendar events are a compact read-only group at the top; "This Evening" keeps the list short. https://culturedcode.com/things/guide/ · https://culturedcode.com/things/features/
- Sunsama: one free-text box first; the inputs the agent uses are shown and editable. https://help.sunsama.com/docs/daily-planning
- Motion: tasks and meetings in one agenda; the badge counts only past-due items the person flagged. https://www.usemotion.com/help/time-management/ai-agenda.md
- Todoist Today: only today's dated tasks plus an "Overdue" section; "three most important". https://www.todoist.com/help/articles/plan-your-day-with-the-today-view-UVUXaiSs
- Linear: Inbox with a Priority tab; My issues has a fixed focus order and "some sections only appear when they apply". https://linear.app/docs/inbox · https://linear.app/docs/my-issues
- Notion Home: "pages and tasks that need your attention"; each section can be hidden, reordered and its count set. https://www.notion.com/help/home-and-my-tasks
- Raycast Automations: a run that needs approval pauses and waits; missed runs collapse into one. https://manual.raycast.com/ai/automations
- Claude Projects: "what's done and what's waiting on you". https://support.claude.com/en/articles/9517075-what-are-projects
- ChatGPT Pulse: cards built overnight in the cloud, "not to keep you scrolling", can be stale. https://openai.com/index/introducing-chatgpt-pulse/
- Apple widgets: "timely, glanceable content"; balance density. https://developer.apple.com/design/human-interface-guidelines/widgets
- Empty states: teach in context, one direct action, never "No records" while loading. https://www.nngroup.com/articles/empty-state-interface-design/ · https://www.pencilandpaper.io/articles/empty-states
- Calm technology: the smallest amount of attention; quiet until needed. https://calmtech.com/

What fits a calm, private, local assistant: a fixed order with what blocks the person first (Linear, Raycast); hidden empty sections (Linear); small caps with "See all" (Notion, Todoist); calendar as a compact read-only group (Things); "continue" on recent projects (Notion Recents, Claude Projects); one-sentence empty states with one action (NN/G); hideable sections (Notion).

## Layout

```
┌──────────────────────────────────────────────────────────────┐
│ ◆                                                            │
│ Boa tarde, Ana. Pronto quando estiveres                      │
│ quinta-feira, 17 de dezembro                                 │
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ Escreve / para acesso rápido                    [modelo] │ │  ← message box, focused
│ └──────────────────────────────────────────────────────────┘ │
│                                                              │
│ Precisa de ti                          Ver todos (5) em Atividade
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ ⚠ Notícias da manhã  Permitir que escreva um ficheiro? [Aprovar]
│ │ ⚠ Um chat confidencial  À espera da tua aprovação     [Rever] │
│ └──────────────────────────────────────────────────────────┘ │
│ (A trabalhar — só com opções avançadas)                      │
│ Hoje                                     Calendário lido às 08:12 ↻
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ Todo o dia  Feriado                         Casa          │ │
│ │ 14:00       Notícias da manhã               Agente Ana    │ │
│ │ 17:00       Ligar ao banco                  Tarefa agendada│ │
│ └──────────────────────────────────────────────────────────┘ │
│ Projetos ativos                                Todos os projetos
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ 📁 Viagem ao Porto  Orçamento da viagem · Hoje 10:02 [Continuar]
│ └──────────────────────────────────────────────────────────┘ │
│ Resultados recentes                                          │
│ ┌──────────────────────────────────────────────────────────┐ │
│ │ 🕑 Notícias da manhã  Execução agendada · Hoje 08:00 [Relatório]
│ └──────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘

Fresh profile:            greeting · date · message box
                          Para começar: [Novo projeto] [Novo agente] [Experimentar] (one sentence each)
                          the four everyday suggestions
```

One column, 800 px wide like the home screen today: it reads top to bottom, and nothing competes with the message box.

## Decisions

**D1. Hoje is the plain new chat, below the message box.** The message box stays where it was, focused, so typing is still one step away (the owner's "composer still prominent"). A project's or an agent's new chat keeps its own title and starters: it is about that project or agent. *Rejected:* a separate "Hoje" pillar or page (a second place for the start, against "uma ideia, um sítio"); the message box below the sections (typing would move down as the day fills).

**D2. Reuse R6.18's model, not a second rule.** "Precisa de ti", "A trabalhar" and "Resultados recentes" are `activityList()` groups: needsYou, working and the done rows whose source is an agent or a scheduled run. The rows' action is the Activity page's own `actionButton` (Approve only for a simple step; Review, Open, Report), exported from `activity.ts`. The Hoje row is more compact (title, one status line, one action; no place or model line) because the full row lives in Atividade one click away.

**D3. Order and caps.** Needs you → Working (advanced) → Today → Active projects → Recent results. What blocks an agent comes first (Linear's priority, Raycast's paused runs). Caps: 3 / 3 / 6 / 3 / 3, then "See all" to the page that has them all. *Rejected:* three columns (U3's sketch): at 800 px each column holds ~25 characters, titles truncate, and the eye zig-zags; a stats header ("3 runs, 2 approvals, $0.12"): a stats wall.

**D4. Empty states.** "Needs you" and "Working" hide when empty (quiet until needed, calm technology; an empty "Needs you" is good news, not a call to action). The others teach one next step in one sentence with one button: Today → "Ask for a reminder" (puts an example in the message box: the assistant schedules it); Active projects → "New project"; Recent results → "New agent", only while there is no agent (with agents but no results this week, the section hides). Today with tasks but nothing left today says "Nothing else today." A profile that has made nothing (no chat, project, agent or task) gets one "Get started" section with the three steps and the four everyday suggestions, instead of four empty headings. Today waits for its two reads instead of flashing "nothing" (NN/G).

**D5. The four suggestions stay, only for a fresh profile.** The audit asked for them only "quando está tudo vazio" (U3-02). They keep the welcome's place first, so the existing requirement holds with a narrower condition. *Rejected:* dropping them (a person who has never used an assistant still benefits from an example); keeping them always (generic, U1/U3).

**D6. Calendar without the network.** Ligações' calendars are ICS files or private links. A file is read where it is. A link is shown from a local copy (`chat/calendar-copies.json`, sealed like `calendars.json`, at most 8 MB per calendar), written whenever the app already reads that link on purpose: the assistant's `calendar_events`, saving in Ligações, or "Read the calendar again" (↻) on Hoje. Hoje never fetches on its own, and says when the copy was read ("Calendar read at 08:12") or that a link was not read yet. Removing a calendar drops its copy. Only title, start and calendar name reach the window; notes, place and attendees do not. *Rejected:* fetching links when Hoje opens (a network call to build the screen, against the brief and Privado); a timer refreshing the copy (same); hiding linked calendars entirely (a Google or iCloud link is the common case). CalDAV or Google API connectors do not exist; ICS links are how Google, iCloud, Proton and Outlook export.

**D7. Simple and advanced, and a setting (owner's rule).** Everything except "Working" shows in simple mode: the screen is the personal app's start. Advanced adds "Working". Settings → Appearance (advanced) → "Start screen" has three switches (Today, Active projects, Recent results), on by default; "Needs you" has none, because hiding what waits on the person defeats the screen. Window preferences (`cortex.home.*`, `core/prefs.ts`), like the Activity list's switch.

**D8. No AI summary.** A written "your day" paragraph (Pulse, Gemini) needs a model call every time the screen opens, may go to the cloud, and can be wrong. Hoje lists facts the person can open. *Rejected* for this change; if ever offered, opt-in and local model only.

**D9. Loading and redraws.** The sections redraw from the state on every `changed()` (no DOM beyond a few rows). The two reads happen when Hoje is built, on a new day, and when `state.scheduledTasks` is replaced (a new reminder, a run ending: `chat://scheduled-runs`, already listened to). A failed read is empty, so the screen draws. No timer. Found in the app check: the assistant's `schedule_task` tool sends no event, so a reminder asked in a chat did not appear until the next visit. Hoje now also reads again when a turn ends, and when a planned run names a task the window does not know it reloads the task list once (`loadScheduled`, exported from `activity.ts`).

**D10. Privacy (R5.10).** Rows never carry a call's arguments (the R6.18 model). A confidential chat lends no title: "A confidential chat" in Needs you, Results and as a project's latest chat. Calendar notes never leave Rust.

## Layers

- Rust: `grounding/calendar/copies.rs` (layer 1, grounding; uses `support::settings_file` and `support::http` through `calendar::fetch`). `turn/builtins/work.rs` (2) and `commands/tasks_commands.rs` (3) call it downward. Two thin commands: `chat_calendar_today` (sync, local) and `chat_calendar_refresh` (async, the person's request).
- Interface: `pages/today-model.ts` (no DOM, tested), `pages/today.ts` (DOM), `settings/home.ts`, `chat/home-view.ts`.

## Approval and sandbox

Hoje runs no command, reads no file beyond the calendars the person set up, and lets no model act. Approve on a row is the Activity list's existing rule (simple steps only, D2 of R6.18).

## Risks

- A linked calendar's copy can be old: the read time is shown and ↻ reads it again.
- `pages/activity.ts` is shared with the Activity page: only `export` keywords were added.
