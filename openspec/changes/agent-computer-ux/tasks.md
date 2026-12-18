## 1. Budget (D1–D3)

- [x] 1.1 `chat/models/pricing.rs`: the person's price, the maker's catalog price by base id, free here, or a conservative estimate; `ProvidersFile.model_prices`
- [x] 1.2 `UsageTotals.estimated_cost` and `charged()`; the engine prices each call before the trace and the conversation record it (steps and compaction)
- [x] 1.3 `limits::for_turn` gives an agent's turn what is left of its monthly budget; the last step's note says so; `check_budget` counts estimates
- [x] 1.4 Agent page and chat meter: real cost, or "≈ $X (estimativa)" with its note; advanced "Preços dos modelos" setting
- [x] 1.5 Tests: gateway reference priced by its maker; the person's price wins; local is free; unknown is estimated; a run stops at its cap; spend shows an estimate

## 2. Wizard and where tools run (D4, D5, D9)

- [x] 2.1 Wizard model: machine choice offered only with Podman ready; `create` asks the page to make the machine; clean suggested name
- [x] 2.2 Wizard step 2: the machine card, the "Ligar o Podman" hint, Web and Files saying where they run
- [x] 2.3 Agent page creates the machine the wizard asked for, showing each build step
- [ ] 2.4 (deferred, see design D5 status) `toolkit/machines/web.rs` and `files.rs`; `turn/tools/machine_tools.rs` swaps `browser` and `filesystem` for them for an agent with a machine
- [x] 2.5a Tests: names; wizard offers and creates
- [ ] 2.5b (deferred with 2.4) Tests: path checks; argv only; tools swapped; a page read goes through the proxy

## 3. Live screen in the chat (D10)

- [x] 3.1 `chat/machine-screen.ts`: the side panel's "Ecrã do agente" for a chat of an agent whose machine runs, on open and on a turn's start; collapse and header button
- [x] 3.2 Tests of the rule (when it opens, stays collapsed)

## 4. Domain asks (D6, D7)

- [x] 4.1 One card for the domains pending since the last action; the card's words for several
- [x] 4.2 A run with nobody to answer skips: refused for the run, noted for its chat; report section and one notification at the end; `wait_for_sites` advanced switch
- [x] 4.3 "Permitir todos" on the agent page
- [x] 4.4 Tests: grouped decision applies to all; unattended never asks and records; report lists skipped sites

## 5. Language (D8)

- [x] 5.1 The interface language section in the prompt of an agent with a machine
- [x] 5.2 Test of the section

## 6. Strings, plan and checks

- [x] 6.1 New strings in pt, es, fr, de, ar
- [x] 6.2 Plan row R6.27 and track.md
- [ ] 6.3 Verify in the app: wizard choice, chat with the screen, grouped asks, a scheduled run's report with skipped sites, budget with a real cost; screenshots and a short video
- [ ] 6.4 Run the checks in CONTRIBUTING.md "Before you push", check-network, measure-plan, generate-types and generate-commands `--check`, `openspec validate agent-computer-ux --strict`
