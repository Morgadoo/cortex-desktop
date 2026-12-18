## Why

Roadmap phase **R6** (Agentes), package R6.27 `agent-computer-ux`, from the owner's demo of an agent with its own machine on 18/12 (`fix/agent-machine-demo`) and report 07 (§2 Grok Bot, §6.5 live screen, §6.7 tools inside and outside the machine, §6.8 budget, §8 risks).

The demo worked, but a normal person would not trust or even find it:

- The agent page said "Custo desconhecido": the agent ran on a gateway model (`openai/claude-sonnet-5-5`), which rig's catalog does not price under that vendor, so its $3 monthly budget never counted anything and could not stop it. The budget was only checked before a turn, never during one.
- The wizard had no way to give an agent its own computer; the machine was created afterwards on the agent page. Its Web and Files choices did not say where they run, and for an agent with a machine the `browser` and `filesystem` tools still ran on the person's computer, around the machine's domain list.
- The live screen lived only on the agent's page, far from the steps in the chat.
- Every new site raised its own blocking card; three sites meant three cards in a row. A scheduled run with nobody there waited on the card until someone came back, although the spec says such a run is refused and goes on.
- The agent narrated in English between actions in a Portuguese interface, and the wizard named an agent "Navegador web: usa" from the first words of its description.

xAI's Grok Bot (report 07 §2) shows what people expect: a bot with "its own computer", watched while it works, that does not stop to ask about every site. Cortex keeps its differences: one machine per agent, local, private, with a domain list.

## What Changes

- **A budget that holds.** A model without a catalog price under its vendor takes its maker's price by its base id (`openai/claude-sonnet-5-5` is priced as `anthropic/claude-sonnet-5-5`); an advanced setting lets the person enter a price for any model. A model with no price at all is counted at a conservative price ($15 in, $75 out per million tokens) and the page says the cost is an estimate. An agent's run stops at its monthly budget mid-turn, not only before the next one, and says so.
- **"Este agente tem o seu próprio computador"** on the wizard's second step, as one plain choice shown only when Podman is ready; otherwise a short "Ligar o Podman" hint. Choosing it creates the machine as the agent is saved. Web and Files say where they run, and for an agent with a machine its page reads (`browser`) and its files (`filesystem`) run inside the machine: pages through the machine's proxy and domain list, files in its home folder.
- **The live screen beside the steps.** A chat of an agent with a machine shows a compact view-only screen in the side panel, with "Assumir controlo"; it can be collapsed, and shows the same way when the chat is opened from Atividade.
- **Fewer domain cards, still safe.** Sites blocked together are asked about on one card ("Permitir estes 3 sites"). A run with nobody to answer never waits on a card: the site is skipped, the agent is told, the run's report lists the skipped sites, and one notification at the end asks the person to allow them from the agent's page, which offers "Permitir todos".
- **One language.** The machine agent's prompt names the interface language for everything the person reads, including the notes between actions. The wizard suggests a clean short name.

## Capabilities

### New Capabilities

- `agents/run-budget`: prices for gateway and unknown models, and an agent budget that stops a run mid-turn.

### Modified Capabilities

- `agents/create-wizard`: the machine choice, where Web and Files run, and a clean suggested name.
- `agents/machine-live-screen`: the screen beside the steps in the chat.
- `agents/machine-network`: grouped domain asks, and runs with nobody to answer skip sites instead of waiting.
- `agents/machine-computer-use`: page reads and files of an agent with a machine run inside it; its prompt names the interface language.

## Impact

- Rust: `chat/models/pricing.rs` (new), `chat/models/providers.rs` (`model_prices`), `cortex-kernel/src/context.rs` (`estimated_cost`), `chat/turn/engine/{steps.rs,compaction.rs,limits.rs,engine.rs,prompt.rs}`, `chat/automation/agents/budget.rs`, `chat/turn/tools/on_machine.rs`, `chat/turn/tools/machine_tools.rs` (new), `chat/toolkit/machines/{proxy.rs,web.rs (new),files.rs (new)}`, `chat/automation/run_results.rs`, `chat/turn/engine/scheduled.rs`.
- Window: `pages/agent-wizard*.ts`, `pages/agent-status.ts`, `pages/agent-machine*.ts`, `chat/machine-screen.ts` (new), `chat/chat-view.ts`, `chat/approvals.ts`, `settings/model-prices.ts` (new); translations in pt, es, fr, de, ar.
- No new dependency, network destination or process-wide static. Linux only for the machine parts, as the machines are (macOS and Windows show the "Ligar o Podman" hint where Podman is missing; pricing and budgets work on all three).

## Out of scope

- **"Navegar livremente (só pede para enviar dados)"**: the proxy never opens TLS, so it cannot tell a GET from a POST on HTTPS; the design records why and what it would take. "Internet aberta" stays the advanced alternative.
- `web_search` inside the machine: the search goes to the provider the person set up, from the app; only the pages it leads to are opened in the machine. The wizard says so.
- Machine hours and computer-use step caps (report 07 §6.8): later.
- Replays of the screen.
