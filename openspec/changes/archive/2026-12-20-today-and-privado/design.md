## Context

- Hoje (R6.22, #146) builds its sections in `pages/today-model.ts` from the window's state and local reads: today's planned runs (`chat_task_calendar`), today's calendar copies, and the task lists' overview (`chat_tasks_overview`, R4.9, #152), which gave only what is due today or earlier and today's reminders.
- Privado's state reaches the composer through `chat/composer/private-badge.ts`, which reads `chat_model_profiles`. The model button named the chosen model. A model picked by name that runs elsewhere is refused by the backend (`connect::PRIVATE_CHAT`). The card in `chat/private-card.ts` offered "Desligar o Privado", which turned it off and resent the message at once.
- A turn's tools come from `turn_parts::tools_for_turn`. `turn/deferred.rs` already holds back connector tools past 30, names them in the prompt under "More tools", and loads them with `find_tools`. Loaded tools stay with the chat (`Conversation.loaded_tools`). The engine dispatches a call by the tools offered, not by the definitions sent.
- Agendado's suggestions were a fixed list of four in `pages/tasks.ts`.

## Decisions

### D1. Hoje: what is due, then the open work, then tomorrow (M1)

The overview gains two lists, computed where the others are (`project_tasks::overview`, the person's day): `tomorrow`, the open tasks due tomorrow or reminding tomorrow (each once), and `undated`, the open tasks with neither a day nor a reminder, oldest first. "Hoje" keeps its order for what is dated (day-long events, untimed due tasks with the overdue first, then by time), and adds the undated tasks after it. A project's next step is left out there because the project row already shows it. Tasks of paused or finished projects stay out, as before. The six-row limit and "E mais N hoje" still apply.

"Amanhã" comes after "Projetos ativos" and before "Resultados recentes". It reads tomorrow's planned runs with the same `chat_task_calendar` command over tomorrow's window, plus the overview's `tomorrow`. It shows at most three rows and is **hidden when empty**, like "Precisa de ti". A heading that says "nothing tomorrow" would put a fourth section above the fold for no action. The person can still hide it (Settings → Aparência → "Ecrã inicial", a new switch, on). The project row adds "N tarefas por fazer" from the overview's per-list `open`. The empty "Hoje", when something exists but nothing is left today, now teaches one step with "Experimentar", instead of "Nada mais para hoje".

Considered: tasks due later this week on Hoje. They are not today's work and would push the projects down, so they wait on the Projects page.

### D2. The composer names who answers (C9)

`chat/composer/private-answer.ts` (window logic, no DOM) decides who answers with Privado on, from the profiles' view that `private-badge.ts` now keeps:
- a profile → its model here, or none;
- a model here → itself;
- anything else (a cloud model, Automático) → the local model nearest to Equilibrado (Equilibrado, then Rápido, then Inteligente), the rule errands already follow (`connect::errand`).

The button shows that model's name with the shield icon. With none, it says "Sem modelo local". Clicking it opens one sentence, the download of `recommendedOffer` (the Privado card's, #145) and "Desligar o Privado". The view is read again when Privado changes and after a download from this popover (`PRIVATE_CHANGED`). A change in the local models also redraws the button.

To keep "what the button says is what answers" (U2-03's rule), `send.ts` sends a model picked by name that runs elsewhere as the local model the button names (`privateSendModel`). The backend's refusal stays in place for every other path: edits, retries and other windows. Profiles and Automático are left to the backend, which already keeps them here. With no model here nothing is swapped, and the backend refuses with the card that offers the download.

Considered: keeping the cloud name with a warning. It still does not say who answers, and the next press is a refusal. The owner's rule (doubt → setting) does not apply: sending to a cloud model with Privado on is never allowed, so there is no second valid behaviour.

### D3. Turning Privado off does not send (C10)

"Desligar o Privado" only calls the setting and redraws the card: title "O Privado está desligado", text "A mensagem não saiu deste computador. Envia-a quando quiseres.", and one button "Enviar para {serviço}". The service comes from `route-reason.ts → destination`: the provider label of the model picked by name, else the profiles' provider; it reads "Enviar" when the service is unknown. The message stays in the chat as it was, and the person's press sends it with `resume`, as before. The composer's own text is not touched.

Doubt → setting: some people want the one click back. `privateOffSends` (window preference, advanced, off) makes the card's turn-off button read "Desligar e enviar para {serviço}", still secondary to the download or the local model.

### D4. A lighter request (M4)

`deferred::Deferral` replaces the `defer: bool` with two flags: `connectors` (the old rule: past 30 connector tools, the non-core ones wait) and `occasional` (new). With `occasional`, the built-ins a chat uses now and then wait: `canvas`, `delegate`, `save_skill`, `query_traces`, `get_run`, `usage_stats`, `failure_summary`, `run_code`, `run_script`, `create_tool`, `promote_tool`, `retire_tool`, `request_capability`, `propose_change` (`OCCASIONAL`). The prompt's "More tools" lists them by name ("the app's own canvas, delegate, …"), so the model knows they exist and loads them with `find_tools`. `find_tools` and the meaning ranking search every tool that can wait, whatever the flags. A few connector tools still go out with every request, as before.

`occasional` is on unless the person turned on "Enviar todas as ferramentas em cada pedido" (`AccountSettings.send_all_tools`, advanced, off), or the turn is an agent's or a worker's with `only_tools`: their tools are chosen on purpose, and an unattended run should not spend a step loading one. The setting is read before the turn's state reads are counted, so the cache's "no reads on an unchanged turn" rule holds. The task list's tools stay core, as R4.9's spec requires.

Why a fixed list and not a per-message router: the Decisor exists, but asking a model which tools a message needs adds a call before every turn, and a wrong guess removes a tool. The static split costs one extra step for a rare tool and cannot remove one: a waiting tool is loaded on request, and **a call by name still runs**, because the engine dispatches on what was offered (test `a_waiting_tool_called_by_name_still_runs`).

Measured with the engine's request (`lean_tools_tests.rs`, characters / 4): "Olá" went from 36 tools, about 6,849 tokens of definitions (8,116 for the whole request), to 24 tools, about 3,134 (4,499). A message that needs `usage_stats` loads it in one `find_tools` step and calls it at the next. Its first request is about 4,505 tokens; once `usage_stats` is loaded, about 6,896. In the app, one real "Diz olá numa palavra" to Claude Haiku 5.5 came back with 8,107 input tokens, counted by the provider, against the audit's about 10,000 before (the real prompt also carries the system text and the tool schemas as the provider counts them).

### D5. Routine suggestions per profile (M7)

`pages/routine-suggestions.ts` holds a list per place (`personal`, `work`, `study`, from the welcome's first step, `workPlace`). No place counts as personal, since the app is personal first. The page leaves out any suggestion whose title, in English or in the person's language, matches a routine the person already has. A routine made from a suggestion is filled in the person's language (`translate`), as they would have typed it. The weather routine asks the person for their town in a chat if it is unknown: a scheduled run cannot ask.

## Layers

- `chat/grounding/project_tasks.rs` (grounding) and `chat/turn/deferred.rs`, `turn/engine/*` (turn): no new imports across layers. `settings.rs` is read from the turn layer, as `always_ask_to_send` already is.
- Window: `chat/composer/private-answer.ts` and `pages/routine-suggestions.ts` are pure logic. `private-model.ts` is window code under `chat/composer`. `check-import-cycles` passes.

## Approval and sandboxing

Nothing new runs commands or reads files. Loading a tool on demand does not change how it is approved: each call goes through the same gate as before. Swapping a cloud model for a local one under Privado only keeps data on this computer. Sending after Privado is off needs the person's own press, unless they turn on the advanced setting.

## Systems

Everything is the same on Linux, macOS and Windows: no platform code.

## Risks

- A model that ignores "More tools" never uses the canvas without being asked. Mitigation: the canvas is named in the prompt, and a direct call runs anyway. The setting restores everything.
- The undated list can be long. It is capped by Hoje's six rows, after what is due.
