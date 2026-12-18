## Why

Roadmap phase **R6 (Agentes)**, new package R6.22 `today-home` (plan row added on 2026-12-17 as "pedido do dono / auditoria UX 17/12"). It comes from the UX audit of 17/12: U3-02 ("O ecrã inicial não serve o propósito pessoal") and U3's top 1, "O ecrã Hoje, com Precisa de ti e os projetos ativos"; U1's finding that a reminder should show "no início (Hoje / Próximos)"; and the personal part of the Raycast analysis (section 3, "uma lista única do que precisa de ti"). The owner's focus is the personal app: an agent that helps one person manage their day-to-day projects.

Opening the app today shows a greeting and four generic suggestions (dinners, an exam, an email). Nothing says what waits for the person, what is planned today, or which project to pick up: "Precisa de ti" lives three clicks away in Agentes › Atividade (R6.18), scheduled runs on the Scheduled page, projects in their pillar, results in the gallery (R6.8).

## What Changes

- **Hoje replaces the generic suggestions on the plain new chat.** Under the greeting: today's date in the interface language, the message box (unchanged, still first and focused), then calm sections:
  - **Precisa de ti:** the Activity list's own "Needs you" rows (R6.18 model, no second rule), at most 3, with the row's one action (Approve, Review, Open) and "See all in Activity". Hidden when empty.
  - **Hoje:** the scheduled runs still to come today and, when a calendar is set up in Ligações, today's events: day-long first, then by time; at most 6.
  - **Projetos ativos:** the 3 projects with the newest chat, each with that chat's title and when, and "Continuar" (or "Novo chat" for a project without chats).
  - **Resultados recentes:** the Activity list's "Done" rows of agent and scheduled runs this week, at most 3, opening the R6.8 report.
- **Empty states teach in one sentence with one action:** the first reminder ("Try it" puts an example in the message box), the first project, the first agent. A profile that has made nothing yet gets one "Get started" section with those three steps and the four everyday suggestions, instead of a column of empty sections.
- **Simple and advanced.** Every section above shows in simple mode. With "Show advanced options", "Working" (runs in progress, from the same model) is added. A new advanced setting, Settings → Appearance → "Start screen", hides Hoje, Projetos ativos or Resultados recentes; "Precisa de ti" cannot be hidden.
- **No network to build the screen.** Everything comes from the window's state plus two local reads: `chat_task_calendar` (existing) and a new `chat_calendar_today`, which reads calendar files where they are and linked calendars from a local copy. The copy is kept whenever the app already reads a link (the assistant's `calendar_events`, saving in Ligações) and on the person's "Read the calendar again" on Hoje (`chat_calendar_refresh`), never on its own. It is sealed like the calendar list, and dropped when its calendar is removed.
- **Privacy (R5.10).** A confidential chat lends no title: its project shows "A confidential chat", its row "A confidential chat". Calendar events show only title, time and calendar name, never notes or place.

## Out of scope

- A reminder type that only notifies (U1-06/U1-08): wave 2, `naming-and-ia`. Today a reminder is a scheduled task; Hoje lists it as one.
- Project tasks and a "next step" (U3 top 2): wave 2, `project-tasks`; Hoje's project row will show it then.
- An AI-written daily summary (ChatGPT Pulse, Gemini Daily Brief): rejected, it needs a model call to build the screen (design D8).
- CalDAV or Google Calendar connectors: Ligações has ICS links and files only; Hoje shows what they hold.
- A project's or an agent's new chat: unchanged (its title and starters).
- Organisation features (R10/R11).

## Capabilities

### New Capabilities

- `shell/today-home`: the Hoje start screen, its sections, empty states, modes, setting and local-only reads.

### Modified Capabilities

- `shell/home-and-footer`: the four everyday suggestions show only for a profile that has made nothing yet.

## Impact

- New: `webview/pages/app/pages/today-model.ts` (+ test), `pages/today.ts`, `settings/home.ts`, `styles/app/pages/today.css`, `src-tauri/src/chat/grounding/calendar/copies.rs` (+ tests).
- Changed: `chat/home-view.ts` (the panel in place of the suggestions, the date line), `pages/activity.ts` (exports only), `core/prefs.ts`, `settings/cards.ts`, `settings/schema.rs`, `chat/commands/tasks_commands.rs`, `chat/turn/builtins/work.rs`, `grounding/calendar.rs`, generated files; strings in five languages.
- Data: new sealed file `chat/calendar-copies.json`. No migration (the app has no users yet).
- Platforms: Linux, macOS and Windows alike; nothing here is platform-specific.
