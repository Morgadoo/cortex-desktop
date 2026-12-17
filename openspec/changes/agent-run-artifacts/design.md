## Context

A run of an agent is a run of a task (`automation/tasks.rs`) whose `agent_id` is set: `turn/engine/scheduled.rs::run_task` opens (or continues) a chat, runs one turn under the agent and records the task's status. It is started by the scheduler (`tasks/scheduler.rs`: due tasks, the weekly review, new files in a watched folder, new feed items), by Run now (`run_now`) and by the local API (`integrations/api_server`, REST and MCP). The artifact store (R2.11) and the envelope v1 exist; R8.25 (`skill_manifest.rs`) showed how a module of the automation layer writes artifacts with provenance and the person's default classification, and how the R5.10 gate then applies. The envelope's `origin` has an `agentRunId` string that nothing writes.

## Goals / Non-Goals

**Goals:** every run of an agent leaves one report in the store with where it came from; a rerun versions it; produced files on request; classification from the agent or the person, with the R5.10 gate; the gallery shows and filters it; the agent page links to it; little data kept.

**Non-Goals:** run recordings (R6.5), notification links, binary files, files inside a machine, translated report headings (see Risks).

## Decisions

### D1. `origin.agentRun` in the envelope (`cortex-artifacts`, leaf crate)
`origin.agentRun` is an object, closed like the rest of the envelope:

| Field | Type | Required |
|---|---|---|
| `agentId` | `localId` | yes |
| `agentName` | string, 1–200 | yes |
| `runId` | `localId` | yes |
| `taskId` | `localId` (the task that ran) | no |
| `trigger` | `schedule` \| `manual` \| `folder` \| `feed` \| `api` | yes |
| `startedAt`, `endedAt` | timestamp | yes |

It **replaces** `agentRunId` (report 09 §5.4 drew `agentRun` as one field; a bare id says neither the agent nor the trigger). Nothing wrote `agentRunId`, and the no-migration rule applies; the example and the four invalid fixtures that carried it now carry `agentRun`. Rust: `Origin.agent_run: Option<AgentRun>`, `AgentRun`, `RunTrigger` (closed enum). `check_limits` checks `agentName`'s length as the schema does. The origin records the run that **created** the artifact (`prov:wasGeneratedBy`); each later run is a version whose message names it (D3).

### D2. What a run leaves (`automation/run_results.rs`, layer 2)
Report 09 §9.1 says a run's results are its report (and, with a machine, its recording). So by default a run leaves **one report**: a Documento, `subtype: run-report`, Markdown, titled with the task's title. Its body:

- the agent, the trigger, start and end, and whether it finished;
- **What it was asked**: the task's prompt, cut at 2,000 characters;
- **Tools it used**: each tool's name with its count, in order of first use; no inputs or outputs (they can be large and private, and the run's chat keeps them);
- **Result**: the last answer's text, cut at 20,000 characters.

Only runs with an agent write one: a task without an agent is the assistant's chat, not an agent's run.

**Produced files** (the owner's rule: report only by default, plus a setting). `Agent.keep_run_files` (advanced switch "Keep the files its runs write", off) also keeps the text files the run wrote with `filesystem__fs_write` or `filesystem__fs_edit`: the path is the one the tool's result reports (already resolved inside the session's folders), else the call's absolute `path`. At most 10 files, each at most 1 MiB and valid UTF-8; others are skipped and logged. Type by extension: `.md`/`.markdown`/`.txt` → Documento; `.csv` → Folha; `.mmd` → Diagrama; other text → Código. Each file's artifact carries the same `origin.agentRun` and is titled with the file's name.

### D3. Versions on a rerun
The "same output" is found among the store's envelopes: for the report, a `document` of subtype `run-report` whose `origin.agentRun` has the same `agentId` and `taskId`; for a file, a non-report artifact with that same pair and the file's name as title (the oldest wins should two first runs have raced, as in R8.25). Found: `store.save` adds a version (none when the content is the same), with the message `Run <runId> (<trigger>), <start> – <end>`. Not found: `store.create` with the origin. A run of another task, or of the same task by another agent, makes its own artifact.

### D4. Classification and the R5.10 gate
`Agent.results_classification: Option<Classification>` (advanced select "Classification of its results": "As for new artifacts" (default), Public, Internal, Confidential, Restricted). The class is the agent's when set, else `privacy::new_artifacts` (the person's default). If the run's chat read confidential content (`Conversation.confidential`, set by the gate during the turn) and the class would let it go to the cloud, it becomes `confidential`: the report holds the answer, which may quote that content. Set only on creation; a later version keeps whatever the person set since (as with any artifact). From there the gate of R5.10 decides who reads it, as for every artifact.

### D5. Where it is recorded
`run_task(app, task, trigger)`: the callers pass `Schedule` (due tasks, the weekly review), `Folder`, `Feed`, `Manual` (Run now) or `Api` (REST and MCP). `run_task` notes the start time and the chat's length before the turn; after the turn and the task's status, it calls `run_results::record(config_dir, Run { … })` with the agent, task, trigger, times, the chat's new messages and whether it finished. `record` never fails the run: a store that cannot be written is logged (as R8.25). The run id is a new UUID per run (a follow-up run continues a chat, so the chat id is not one run).

### D6. Gallery (`toolkit/gallery.rs`, layer 1; `canvas/gallery-model.ts`, `gallery.ts`)
`GalleryItem.agent_run: Option<AgentRun>`, the envelope's own record (layer 1 cannot read the agents' file; the window resolves the agent's current name from `state.agents`, else the recorded name). The card's origin line: "From a run of the agent {0}" (this wins over the chat line: the chat is the run's). The Origin select gains an optgroup "Agent runs" with "All agent runs" (`agents`) and one option per agent (`agent:<id>`), shown whenever an artifact came from a run (as the repositories are). Skills and reports never mix: reports are documents.

### D7. The agent page
A "Results" button in the agent page's actions opens Biblioteca → Artefactos with the Origin filter on `agent:<id>`: `gallery-model.ts` keeps the wanted filter for the next gallery that opens (`wantOrigin`), which reads and clears it. The two options of D2 and D4 go under the editor's "Advanced".

### D8. Keep it light
No tool inputs or outputs, no intermediate messages, cut prompt and answer, at most 10 files of 1 MiB, text only; identical content adds no version (the store's rule). A run that answered nothing still records its report (status "did not finish") so a failing schedule is visible.

## Approval and sandboxing

Nothing new runs or is exposed to a model. `record` reads only files the run's own tools wrote, and only when the person turned the agent's switch on; the file tools already confined those paths to the session's folders. The artifacts it writes are private and local, with a classification the R5.10 gate enforces. No network.

## Platforms

Linux, macOS and Windows alike: the store, the scheduler and the file tools are the same on the three.

## Risks / Trade-offs

- **Headings in the interface language**: a scheduled run has no window to ask. The window asks for its translations at startup (`chat_ui_translations`, now also in English), and the backend keeps that code in `chat/ui-language.json`; the report's fixed labels go through `ui_language::shown_text`, whose `ui_text("…")` literals `scripts/ui-strings.mjs` adds to the catalog, translated in the 5 bundled languages. The prompt and the answer stay in whatever language they were; the version message stays English.
- **A renamed task** keeps its report (found by task id); the title stays the first one's.
- **Many runs** add many versions; the store keeps every version (decision C3). A daily task adds about 365 small versions a year.
