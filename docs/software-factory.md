# From a world design to a verified game interaction

**Assessment for review, 20 December 2026.** Cortex can already take a project
decision into a Code task. The first missing link is knowing which version of
the design each worker used. The second is proving that the resulting game
behaves as specified. Test both with one crossing between two regions before
investing in eight specialist teams.

This is a source review of this branch. Package IDs refer to the
[implementation plan](plano-de-implementacao.md); a planned package is not
evidence of working behaviour. Paths below use `UI` = `webview/pages/app/pages`,
`Chat` = `src-tauri/src/chat` and `Vault` = `src-tauri/crates/cortex-vault/src`.
The design follows [goal.md](../goal.md), [architecture](architecture.md) and
the [canonical vision](reports/VISAO-CANONICA.md) §§5–8: local by default,
explicit publication and one home for each decision.

## Nine steps, traced to the implementation

### 1. Create “open-world game” with a description

- **Exists:** `UI/projects.ts` asks for a name. `UI/project-home.ts` edits
  instructions; `UI/project-settings.ts` handles project state (R4.1, R4.9).
- **Partial:** the owner can describe the game in instructions after creation
  and link its repository (R4.10). A description can mix intent and commands.
- **Missing:** capture the brief at creation and distinguish a measurable goal,
  constraints and acceptance criteria from background prose (R15.1).

### 2. Research a world encyclopedia

- **Exists:** `Chat/grounding/search.rs` and `Chat/grounding/reader.rs` support
  web research. `Chat/grounding/project_search.rs` searches shared chat material
  and the project library with sources (R4.5).
- **Partial:** an owner can copy findings into Notes. The folder and URL list in
  `Chat/grounding/project_sources.rs` is for people; listing a source does not
  put it into chat context.
- **Missing:** R8.35–36 cover cited edits and project folder binding. R15.5
  must turn research into reviewable lore, map and character drafts, preserving
  origin and distinguishing sourced claims from invented details.

### 3. Design four regions, story and interactions

- **Exists:** `UI/notes.ts`, `UI/notes-editor.ts` and `Vault/resolve.rs` support
  local Markdown, link completion, navigation and backlinks. `Vault/files.rs`
  and `Chat/commands/vault_commands.rs` handle files in the chosen folder.
- **Partial:** use a world index linking four region notes, a story and crossing
  conditions. R8.30–34 supply the editing tools; the consolidated project
  notebook (`Chat/grounding/project_notebook.rs`, R4.3) is a separate document.
- **Missing:** identify a reviewed root and pin its linked contents (R15.2).
  A link alone cannot say whether a crossing is legal (R15.6).

### 4. Organise specialist agencies

- **Exists:** `UI/agents.ts` configures agents. `Chat/automation/org.rs` limits
  managers to descendants and constrains inherited tools. `Chat/automation/agents/team.rs`
  handles group delegation, messages and shared files; `Chat/automation/agents/notebook.rs`
  keeps an individual agent's memory.
- **Partial:** configure eight leads with roles today. `UI/project-agents.ts`
  and `Chat/automation/agents.rs` explicitly separate navigation from access.
  R6.7 helps create agents; R4.11 covers project delegation and revision review.
- **Missing:** scoped team membership, memory boundaries and acceptance of
  another team's output (R15.7). A role prompt cannot supply a simulator.
  The following are proposed deliveries, each with a receiving team:

| Agency | Output and check |
|---|---|
| Terrain | Houdini-like procedural heightfield; engine checks seed, units and seams. |
| Characters | Rigged traveller; engine loads named joints and animations. |
| Clothing | Cloth simulation cache; characters check fit on that rig revision. |
| Engine | Rust + Bevy scene; QA can replay the crossing from a fixed save. |
| VFX | EmberGen-like fire or fluid cache; engine checks bounds and frame cost. |
| Vegetation | Seeded placement; terrain checks exclusions around paths. |
| Environment art | Composed region; QA checks landmarks against the vision. |
| QA/playtest | Reproduction trace and failing save; engine reruns the same case. |

### 5. Share the vision, check rules and ask the owner

- **Exists:** `UI/project-decisions.ts` and `Chat/grounding/decision_log.rs`
  separate proposals from confirmed decisions (R4.4). Agents can exchange
  messages and excerpts through `Chat/automation/agents/team.rs`.
- **Partial:** neither an excerpt nor a notebook summary proves that every
  authorised worker saw the same source. Backlinks resolve paths, not meaning.
- **Missing:** common scoped reads (R15.2), durable clarification (R15.3)
  and executable constraints with counterexamples (R15.6). For example,
  a portal to a fifth region should point back to the offending note.

### 6. Steer from a control panel

- **Exists:** `UI/activity.ts` combines approvals, questions and runs (R6.18,
  R6.24–25). `Chat/automation/live_runs/control.rs` supports live intervention
  (R13.13). `UI/project-tasks.ts` tracks project work (R4.9).
- **Partial:** a running process and a completed task say little about how
  many world interactions passed. `Chat/automation/tasks.rs` documents that
  unattended questions receive a best-judgement instruction.
- **Missing:** filter Activity by goal, count verified milestones, hold dependent
  tasks for an answer and resume only the intended revision (R15.3, R15.8).
  Reuse R13.29 for delivery receipts where available.

### 7. Hold every worker to Rust + Bevy

- **Exists:** `UI/project-repository.ts` associates repositories;
  `UI/project-delegate.ts` carries project, role, task and review information
  into execution. R3.17 supplies worktree execution.
- **Partial:** instructions and repository manifests communicate a stack.
  They cannot ensure a delegated worker uses the approved versions.
- **Missing:** check the charter at dispatch and the actual dependency graph
  at review (R15.1, R15.4). Reject a conflicting engine even on passing tests;
  record a proposed exception for the owner instead of silently switching.

### 8. Start “water simulation” with prior work

- **Exists:** `Chat/grounding/libraries.rs` retrieves documents;
  `UI/agent-templates.ts` offers agent presets. `Chat/automation/skill_manifest.rs`
  records skill provenance and classification (R8.25).
- **Partial:** R8.34 covers note templates and R10.3 proposes Hub publication.
  Neither establishes that a reusable component builds in a second project.
- **Missing:** select a lesson, template and tested component, check licences
  and compatibility, then import pinned copies without private notes, live
  permissions or a dependency on the first project's continued existence (R15.9).

### 9. Build, test, validate and learn

- **Exists:** `Chat/turn/engine/verification.rs` collects turn evidence before
  clipping. `Chat/automation/learning.rs` describes optional evaluations and
  review. R13.7a guards against empty success; R13.33 detects repetition.
- **Partial:** R13.7b and R13.30 address attempt checks and evidence; R13.23
  proposes lessons for review. A successful build cannot prove a game event.
- **Missing:** run a reproducible playtest against the agreed world revision,
  feed failures back to a named task and retain only demonstrated, reviewed
  lessons (R15.4). Automate replanning separately (R15.8).
