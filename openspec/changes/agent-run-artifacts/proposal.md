## Why

Roadmap phase **R6 (Agentes)**, package R6.8, from report 09 §9.1 (row "Agentes": "Resultados" of each run, `origin.agentRun`, the run's report, and "um agente agendado que refaz o mesmo relatório cria **versões** do mesmo artefacto, não artefactos novos"), §5.3 (a run's report is a Documento of subtype `run-report`) and §14 R6. Today a scheduled or manual run of an agent leaves only its chat: nothing of it reaches the artifact store (R2.11), the gallery or the agent's page. The envelope's `origin` has only an `agentRunId` string, which says neither which agent ran, nor how it was started, nor when.

## What Changes

- **`origin.agentRun`** in the envelope v1 (schema, Rust types, example, fixtures): the agent's id and name, the run's id, the task that ran, the trigger (`schedule`, `manual`, `folder`, `feed`, `api`) and the start and end times. It replaces `origin.agentRunId` (no migration: nothing wrote it).
- **One report per run of an agent**: when a task that runs as an agent ends (scheduled, Run now, a watched folder, a feed, the local API), a Documento (`subtype: run-report`) is written to the store: what it was asked, the tools it used (names and counts, no inputs or outputs), whether it finished, and its answer. A later run of the same task by the same agent adds a **version** to that report instead of a new artifact.
- **Produced files, off by default**: the owner's rule (report only by default). A per-agent advanced switch, "Keep the files its runs write", also keeps the text files the run wrote with the file tools (at most 10, up to 1 MiB each), each versioned by its name across runs.
- **Classification**: the report and files take the agent's own "Classification of its results" when set (a new advanced agent option), else the person's default for new artifacts (R5.10); a run whose chat read confidential content writes them at least `confidential`. The R5.10 gate then applies as to any artifact.
- **Gallery**: a card from a run says "From a run of the agent {name}"; the Origin filter gains the group "Agent runs" (all, then each agent). The agent page gains a "Results" button that opens the gallery filtered to that agent.
- Strings in five languages (pt with "tu"); CSS on tokens.

## Capabilities

### New Capabilities

- `agents/run-artifacts`: what a run of an agent leaves in the store, how a rerun versions it, its classification, and how the agent page reaches it.

### Modified Capabilities

- `artifacts/envelope`: an added requirement for `origin.agentRun` (the existing provenance requirement already names "agent run" as an origin and keeps its scenarios).
- `artifacts/gallery`: added requirements for the card's run origin and the "Agent runs" filter.

## Impact

- `src-tauri/crates/cortex-artifacts` (`Origin.agent_run`, `AgentRun`, `RunTrigger`), `docs/schemas/artifact-envelope-v1.schema.json`, its document example and four invalid fixtures.
- New `src-tauri/src/chat/automation/run_results.rs` (layer 2) with tests; `turn/engine/scheduled.rs` records the run; `run_task` takes the trigger (its callers in `tasks/scheduler.rs` and `integrations/api_server`).
- `chat/automation/agents.rs`: `Agent.results_classification`, `Agent.keep_run_files`.
- `chat/toolkit/gallery.rs`: `GalleryItem.agent_run`.
- Window: `canvas/gallery-model.ts` (label, filter), `canvas/gallery.ts`, `pages/agents.ts` (Results button, two advanced options); generated types; translations.
- No new dependency, no network call, no new static.

## Out of scope

- The screen recording of a run with a machine (`run-recording`, needs R6.5's live screen).
- The end-of-run notification linking to the report (the notification has no link target today).
- Binary files a run writes (images, Office files), files written inside an agent's machine, and artifacts the run made with the canvas (they are already in the store, with the run's chat as origin).
- The report's fixed headings in the interface language: the backend does not know it for a scheduled run (the run's notification is English too). Recorded as a follow-up.
