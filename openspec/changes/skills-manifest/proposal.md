## Why

Roadmap phase **R8 (Emagrecer)**, package R8.25, from report 09 §14 (R8: "Manifesto nas competências") and §6.7 (skills: "`type: skill`, fonte `SKILL.md`"; migration step 4: "só acrescentar o manifesto ao lado do `SKILL.md`; o formato não muda"). Depends on R2.11, the artifact store. Today a skill is a folder with a `SKILL.md`; where it came from is a free-text `provenance` column in `traces.db` ("user", "assistant" or a chat id), and an imported skill does not say from where. The envelope already has the `skill` type, provenance and, since R5.10, a classification that decides which models may read an artifact; skills use none of it.

## What Changes

- Every save of a skill also records it in the artifact store as a `skill` artifact: `artifact.json` (the envelope) next to its `SKILL.md`, unchanged in format. The first save sets the provenance: who made it (the user, or the assistant with its chat), the chat it came from, and the outside source it was imported from (a file, a link, the catalog, a plugin). Later saves add versions; deleting the skill deletes its artifact.
- Skills get a **classification** (R5.10): new skills take the user's default for new artifacts. The gate applies to them: `use_skill` refuses a skill a model elsewhere may not read, and such a skill is left out of the skills the prompt lists for that model.
- **Competências** shows each skill's origin ("Written by you", "Saved by the assistant in the chat X", "Imported from …").
- The **Artefactos** gallery keeps its default view (user types only) and gains a **Skills** choice in its Type filter: skills listed with their origin, and their classification can be set from the card. Deleting a skill stays in Competências.

## Capabilities

### New Capabilities

- `artifacts/skills`: skills as `skill` artifacts in the store, their provenance and classification, and the gate on them.

### Modified Capabilities

- `artifacts/gallery`: the gallery lists skills when the person picks Skills in the Type filter.

## Impact

- Rust: new `chat/automation/skill_manifest.rs`; `automation/skills.rs` (save and delete call it), the places that save a skill pass where it came from (`commands/knowledge_commands.rs`, `turn/builtins/work.rs`, `toolkit/proposals.rs`, `automation/learning.rs`, `automation/skill_catalog.rs`, `automation/plugins.rs`, `automation/agents.rs`, `automation/agents/bundles.rs`); `turn/builtins.rs` (`use_skill` gated), `turn/engine.rs` (prompt list), `toolkit/gallery.rs`; `cortex-store` gains `ArtifactStore::create_with_sources` (a few lines).
- Webview: `pages/skills.ts`, `canvas/gallery.ts`, `canvas/gallery-model.ts` (+ test).
- `src-tauri/i18n/*.json`; plan row R8.25, `track.md`.

## Out of scope

- Moving skills' runtime folder or their own history into the store (R8's single version mechanism is its own package).
- Manifests for skills saved before this change (no migrations): they get one at their next save, and until then the gate treats them as `internal`.
- Built-in skills (they are part of the app, not artifacts).
- Script tools as `tool` artifacts.
