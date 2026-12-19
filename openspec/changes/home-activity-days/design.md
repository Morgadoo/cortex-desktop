# Design

## Context

R6.31. `webview/pages/app/chat/home-view.ts` hosts Hoje. `pages/today-model.ts` selects recent work from current summaries. A chat's latest update cannot tell us every day it was used. The archived `today-home` design deliberately keeps approvals first and excludes statistics. Change that contract narrowly for date navigation.

[Raycast Agents](https://www.raycast.com/agents) shows Projects, Recents and Done alongside an example with Threads, Activity, PRs shipped over a year, month labels and a busiest day. Take the ability to look back from current work. The four event kinds, interaction and dimensions below are Cortex choices. See the [cross-product comparison](../project-code-agents/design.md). No assets or team productivity measures are needed.

## Goals / Non-Goals

Answer “What did I work on last Tuesday?” offline. Keep the composer focused, the existing calendar appointments separate and the first-run experience unchanged. No streaks, external Git scans or ranking.

## Decisions

**One monthly calendar with intensity shading.** A year of 53 weekly columns makes date selection difficult at desktop sidebar widths. A second chart would duplicate the same destinations. Use a familiar numbered month with locale weekday order, previous/next month buttons and “Hoje”. Place it after Recent results and reuse it inside project Overview → Activity with the project fixed. Project new chat stays a composer.

| Available width | Calendar | Selected day |
|---|---|---|
| ≥ 680 CSS px | Seven 44 px columns, 4 px gaps, up to six rows (332 × 284 px grid) | List alongside, today initially |
| 248–679 px | Seven 32 px targets, 4 px gaps (248 × 212 px maximum grid) | List below |
| Below 248 px or high zoom | Vertical date buttons, at least 32 px high | Inline details |

Use theme tokens for 0, 1–2, 3–5 and 6+ items, a visible activity mark, distinct today outline and selection ring. Each button announces full date and exact count. One tab stop; arrows move a day or week, Page Up/Down change month, Enter or Space selects. Disable future dates and dates before recording began. Show counts as text on focus and in the selected heading.

Example: “Terça-feira, 15 de dezembro · 2 chats · 1 tarefa · 1 integração · 0 execuções”. Under it, newest first, show time, kind, title and project. Open the chat, project task or code board card, merged task review or run report by ID. Back restores month, day, scope and focus. A removed target triggers a refresh and explanation. Day selection never executes work.

**Empty and partial states.** Keep Get started alone on a fresh profile. With no recorded history yet, show “A tua atividade aparece aqui quando enviares uma mensagem.” and “Novo chat”. A recorded quiet day says “Sem atividade neste dia” with Hoje. Distinguish an unavailable month from zero and offer retry. Show loading until resolved; discard late responses after scope changes. Advanced Appearance can hide the Hoje section without hiding approvals.

## Layers and counting rules

Record committed local events from existing operations in an encrypted-at-rest-compatible storage index (layer 0). Store kind, stable source ID, event ID, UTC instant and project ID at occurrence, never message bodies, paths or prompts. No guessed backfill from `updatedAt`. Keep a rolling 366 days and show the earliest available date. Resolve local dates using current system time zone and consecutive local midnights, including 23/25-hour days. Deduplicate event IDs before grouping:

| Kind | Count once per local day | Exclusions |
|---|---|---|
| Chat | Ordinary conversation with a submitted user message | Renames, assistant replies, task/run transcripts |
| Task | Project or code task created or completed, keyed by type and ID | Intermediate edits; a merge alone is only a merge |
| Merge | Confirmed local or forge merge by repository and merge identity | PR creation, retries and polling repeats |
| Agent run | Run ID at actual start, including scheduled starts | Scheduled intentions, streamed steps and completion echoes |

Filter to authorised sources and requested scope before counting. Exclude temporary, confidential or deleted work and purge invalidated entries. After a move, suppress historical project links that no longer resolve in that project; global history still opens the current source. Use one bounded local month query through thin IPC and `core/api.ts`, returning buckets and initial day rows; page further detail on demand. No model, command, user-file scan, approval or new connection. Test Linux, macOS and Windows.

## Risks / Trade-offs

Old activity expires and changing time zone can shift a date. Show the recorded range and local-time basis. An index write failure must leave the original action successful; mark history incomplete and never retry a merge or run to repair the index.
