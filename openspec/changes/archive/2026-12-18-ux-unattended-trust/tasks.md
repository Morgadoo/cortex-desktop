# Tasks: ux-unattended-trust

## 1. Pause instead of refusing (U2-01)

- [x] 1.1 `code_gate(…, pauses)`: a pausing run asks before code, unsandboxed code with its reason (D1)
- [x] 1.2 `start_gate` for background commands; a pausing run asks, hard-to-undo still refused (D1)
- [x] 1.3 An agent's "ask first" tool asks in a pausing run; `run_task` registers the wait also when the task allows changes (D1)
- [x] 1.4 Tests: `a_paused_scheduled_run_asks_before_running_code`, `unattended_tests` (ask-first, code, background commands)

## 2. A failed run says so (U2-09)

- [x] 2.1 `tasks/run_end.rs`: `RunProblem`, `TaskRun`, `problem_of`, `record_end`, `report_status`; `Task.runs`, kept when the editor saves (D2)
- [x] 2.2 `scheduled.rs`: status, activity log, notification and report from the problem
- [x] 2.3 Atividade: failed rows with the reason; "Done" becomes "Ended"; CSS on tokens
- [x] 2.4 Tests: `run_end` tests; `activity-model.test.ts` failed run

## 3. The wizard's choices reach the agent (U2-02, U2-08)

- [x] 3.1 `DEFAULT_TOOLS`, never every tool; `WizardPreset` with schedule, prompt and model; `scheduleTask` (D3)
- [x] 3.2 Step 3 model (advanced); full form carries and saves the schedule (`agent-schedules.ts`)
- [x] 3.3 Agent card: Working / Scheduled with next run / Ready (`agent-status.ts`), from tasks loaded with the agents
- [x] 3.4 Tests: wizard model tests, `agent-status.test.ts`

## 4. The model that answers (U2-03) and its cost (U2-17)

- [x] 4.1 `answering.ts`; composer button and `send`/`regenerate` use the agent's model (D4)
- [x] 4.2 `profiles::default_model` skips external agents; Automático only with a real model; "Claude Agent"; group label translated
- [x] 4.3 `Spend.unpriced_tokens`; "Cost unknown" (D5)
- [x] 4.4 A scheduled task with no model runs on Equilibrado, as the composer shows (`task_model`)
- [x] 4.5 Tests: `a_task_with_no_model_runs_on_the_default_the_composer_shows`, `answering.test.ts`, `an_installed_agent_program_is_never_the_default_on_its_own`, `tokens_without_a_price_are_counted_apart`

## 5. Texts (U2-04, U2-05)

- [x] 5.1 Telegram texts consistent with R6.21 (D6)
- [x] 5.2 `wantsLabel`, `awaitsApproval`; steps, runs, group header and status line (D6); test in `tool-labels.test.ts`
- [x] 5.3 Strings in pt (tu), es, fr, de, ar; `npm run check:i18n`

## 6. Real run

- [x] 6.1 Own Xvfb, fresh HOME, private D-Bus, mock keyring, claude-haiku-5-5: repeat U2-01, U2-02 and U2-03 before and after, with screenshots; stop everything by pid

## 7. Checks

- [ ] 7.1 CONTRIBUTING.md "Before you push", `LC_ALL=C bash scripts/generate-types.sh --check`, `bash scripts/openspec.sh validate ux-unattended-trust --strict`
