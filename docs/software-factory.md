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

## Proposed model and first playable trial

| Concept | Existing home and proposed change |
|---|---|
| Charter and stack | Project instructions explain intent. A confirmed decision pins Rust toolchain, Bevy version, target, allowed asset tools and proof criteria to a revision. |
| Vision note | A project vault root links the four regions. Freeze the reviewed notes and decision IDs for each attempt; the project notebook summarises them. |
| Shared knowledge | Project library indexes permitted sources. Each authorised agent reads the same snapshot; missing access blocks dispatch. Private notebooks stay private. |
| Agency | A group in the org chart has a lead, roster, delegated tools, team notes and a queue of project tasks. Attach code work to existing Code tasks. |
| Ontology | Typed facts in notes describe regions, gates and events. Versioned rules check those facts and exported scene data against the same IDs. |
| Questions inbox | Activity groups blockers by project and task. An answer resolves one blocker; promote lasting policy to a confirmed decision. Approval remains separate. |
| Playtest loop | A routine launches a repeatable check for a task. Attach evidence to the revision under review; promote a successful procedure to a skill after review. |
| Templates | Library holds opt-in snapshots of note layouts, agent presets, skills and components, with origin, version, licence and tests. Rebind tools on import. |

**Trial:** start with a local Bevy fixture, four handwritten region notes and
two roles, engine and QA. The owner specifies “the ferry opens after the bell”.
Ask whether ringing twice closes it. Keep unrelated work moving while waiting.
Record the answer, then build the selected revision and test the locked, open
and repeated-bell states through the game API with a fixed seed.

Require a failing case first. Capture the save, input sequence, actual and
expected region IDs, build revision, charter and vision revisions, and test log.
Reject a replay from a previous build. After a fix, rerun from the same save,
show the owner the result and offer the accepted regression as a skill.
This exercises the loop before web ingestion, general rules or GPU tools.

**Goal projects.** `docs/visao-do-dono.md` §4 (read on `origin/master`) gives
one master agent full authority inside the project's grant and none outside.
It sets up the environment, creates specialists, plans milestones and proposes
an automatic proof for each. Freeze criteria before execution; an independent
verifier reads actual state. The master cannot loosen a failed test to pass.
After three failed attempts at a milestone, change the plan; if blocked, ask
the owner. Keep attempt history across restarts. R13.19a/19 cover goal
clarification and R13.20 covers strategy changes; R15.8 owns project continuity.
Follow the API trial with human-style keyboard and mouse evaluation on a
local machine (R6.4–6), using authorised game copies and no public servers.

## NOCA controls and delivery order

The five controls below use the owner's NOCA notes. Their scope is a worker
acting on project state, including calls made after a pause or restart.

1. **Separation of authority — substantial foundation.** `Chat/storage/secrets.rs`
   mediates keychain access, `Chat/models/egress.rs` gates network destinations
   and R6.12 limits machine domains. Retest every delegated path with a denied
   destination and a revoked grant. Project membership must never bypass either.
2. **Observation-bound actions — gap.** Cite the read, target, revision and
   validity window. Recheck at execution; on change or expiry stop and reread.
3. **Uncertain outcomes — gap.** Persist intent and an operation ID before a
   side effect. After timeout, query the receipt or resulting state. Adopt a
   confirmed result, retry only after proven absence and renewed checks, or
   escalate unknown state. R14.5 covers remote jobs only.
4. **Exact-call approval — audit required.** `Chat/base/approval.rs` and
   `Chat/automation/live_runs/questions.rs` provide prompts and single-use
   answers. Trace UI, terminal and delegated paths through dispatch. Compare
   tool, resolved target, arguments, working directory, authority and revision;
   changing any must invalidate approval. Single use alone proves no such match.
5. **Evidence-gated completion — partial.** Extend R13.7a/b with the goal
   verifier above. Missing, stale or contradictory evidence leaves the task open.

Delivery order below uses plan sizes. Dependencies are direct prerequisites.
R15.0 records this assessment. R15.1–4 form the owner-led trial; R13 controls
can proceed alongside it. Gate autonomous writes on all three controls.

| ID | Size | Depends on | Acceptance boundary |
|---|---|---|---|
| R15.0 factory-gap | S | — | Trace each step and review the proposed sequence. |
| R15.1 project-charter | M | R4.4, R4.10 | Reject a conflicting worker stack before starting. |
| R15.2 vision-snapshot | M | R15.1, R8.36 | Two authorised roles see one revision; a third is denied. |
| R15.3 goal-inbox | M | R15.1, R6.18, R4.9 | A question survives restart; one answer releases one blocker. |
| R15.4 playtest-proof | L | R15.2, R15.3, R3.17, R13.7b | Run the ferry trial, reject stale proof and save a reviewed lesson manually. |
| R13.34 observation-bound-actions | M | R6.11 | Replace the observed file before dispatch; block the write. |
| R13.35 uncertain-outcomes | L | R13.34 | Lose a success response and restart; create only one asset. |
| R13.36 exact-call-audit | M | R6.11 | Document and close mismatches; reject changed arguments and replay. |
| R15.5 research-drafts | M | R15.2, R13.34, R13.35, R13.36 | Refresh cited drafts without overwriting owner edits. |
| R15.6 vision-rules | M | R15.4 | Reject dangling portals and disagreement between build and notes. |
| R15.7 specialist-teams | L | R4.11, R15.4, R13.34, R13.35, R13.36 | Pass a seeded terrain fixture between teams; deny unrelated notebook reads. |
| R15.8 project-master | L | R15.6, R15.7, R13.19, R13.20, R13.23 | Replan after three failures, escalate a blocker and resume with proof. |
| R15.9 reuse-kit | M | R15.4, R8.25, R5.10 | Rebuild a water sample offline after detaching the source project. |

R15.5, R15.6 and R15.9 can start as soon as their own prerequisites hold.
R15.7 tests handoffs with fixtures. Actual specialist tools and their protocol
belong to [the module workstream](protocolo-de-modulos.md); remote compute
(R14) and team publication (R10) are optional for the first local game.

## Risks

- **Untrusted research:** a page may contain instructions or unlicensed art.
  Keep quotations inert, retain attribution and require review before promotion.
- **Conflicting edits:** if the owner edits a region during a run, preserve
  both revisions, show the difference and invalidate only affected proofs.
- **False certainty:** an OWL-like inference can leave facts unknown. Require
  explicit completeness for the four-region inventory. Report missing data
  separately from contradictions; leave narrative quality to human review.
- **Runaway cost:** cap attempts, elapsed time, storage and GPU use across
  descendants. A stop request must cancel queued work as well as the lead.
- **Non-repeatable playtests:** record tool versions, platform and seed. Use
  tolerances for physics and frame times; test supported systems separately.
- **Reuse leaks:** scan exports for private paths, embedded credentials and
  restricted sources. Preview the full dependency list before import.

## Decisions for owner review

1. Accept the ferry trial as the first milestone? It measures behaviour cheaply
   while deferring visual fidelity and full team autonomy.
2. Make the reviewed vault snapshot and confirmed charter authoritative?
   Proposed conflict policy: pause for a decision when the two disagree.
3. Begin with explicit rules for IDs, counts, reachability and event order?
   Defer a general OWL reasoner until a design requires inference beyond them.
4. Allow the master to provision descendants within a revocable project grant?
   Reserve scope expansion, proof changes and publication for the owner.
5. Default to copied, versioned reuse? This keeps the water project independent
   but requires explicit updates when the original component receives a fix.
