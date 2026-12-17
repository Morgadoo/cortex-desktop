# Tasks: agent-create-wizard

## 1. Detection

- [x] 1.1 `chat/automation/agents/needs.rs`: `Connection`, `detect` (words, template tools, schedule) (design D1)
- [x] 1.2 Tests: Portuguese and English descriptions, the `ux-47` sentence, false friends, template tools, every schedule form and written times
- [x] 1.3 The Decisor question for unclear hints, local tier only, and `chat_agent_needs` (D2); a test that with no local tier a hint stays "maybe"
- [x] 1.4 `email` in the draft's tool list; the advanced switch in the settings schema and its row

## 2. The wizard

- [x] 2.1 `agent-templates.ts` and its test against `templates.rs` (D5)
- [x] 2.2 `agent-wizard-model.ts`: steps, connections, schedule, saving, the fallback agent (D3)
- [x] 2.3 Tests: nothing is saved before the end; "Connect" returns to step 2 with readiness refreshed; the `ux-47` journey (email offered, morning schedule, agent with the email tool and a daily task)
- [x] 2.4 `agent-wizard.ts`: the three steps, the cards, "Connect", "Advanced"; "New agent" opens it; Escape closes only the top modal (D6)

## 3. The form and the page

- [x] 3.1 `editAgent` with the basic fields and "Advanced"; Email and Calendar tool choices; "When it runs" (D4)
- [x] 3.2 The agent page: "Chat", wrapping actions, "Chat's model", the title without brackets, the neutral idle badge

## 4. Translation

- [x] 4.1 `node scripts/ui-strings.mjs`; the new strings and the templates in pt (tu), es, fr, de and ar; `npm run check:i18n`

## 5. In the app

- [x] 5.1 Own Xvfb, fresh home, mock keyring, Haiku 5.5: create "um agente que lê os meus emails todas as manhãs e me resume"; "Connect Email" and the morning schedule shown before saving; screenshots; delete the test agent

## 6. Checks

- [x] 6.1 track.md and the plan row R6.7 in progress
- [x] 6.2 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate agent-create-wizard --strict`; all pass

## 7. Follow-up

- [x] 7.1 Deleting an agent deletes its scheduled tasks, with a count in the confirmation and a checkbox to keep them; Rust and TypeScript tests
- [x] 7.2 The draft and refine prompts ask for the interface language, European Portuguese with "tu" for pt; prompt tests
