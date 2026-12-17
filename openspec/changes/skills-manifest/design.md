## Context

- Skills live in `<config>/skills/<name>/SKILL.md` with supporting files and their own `history/` (30 versions); enabled state in `chat/skills.json` (`automation/skills.rs`). Every way of making one goes through `skills::save`: the Competências editor and its imports (file or folder, link), the catalog, Claude plugins, agent bundles and templates, the assistant's `save_skill`, approved proposals, and skills learned from agent work.
- The free-text `provenance` in `traces.db` (`traces::register`) says "user", "assistant" or a chat id; it is used by the lifecycle and stays (report 09 §6.7 keeps `cortex-traces` for measurements).
- The artifact store (R2.11, `cortex-store::artifacts`) has the `skill` type (internal group), the envelope's `provenance` (`createdBy`, `origin.chatId`, `sources[]`) and, since R5.10, `classification`, read by `artifact_gate`. The gallery lists only user types (`toolkit/gallery.rs` `listed`), and its classification menu and Delete work only on what it lists.
- The decision log (`grounding/decision_log/stored.rs`) is the precedent for an internal type created and saved through the store.

## Goals / Non-Goals

**Goals:** a skill is a `skill` artifact with the envelope as its manifest and its origin in the provenance (the plan's check: "uma competência aparece no armazém com origem"); skills have a classification and the R5.10 gate applies to them; the person sees a skill's origin in Competências and, if they choose, in the gallery.

**Non-Goals:** replacing the skills folder or its history by the store; manifests for existing skills without a save; built-in skills.

## Decisions

### D1. The store keeps the manifest; the skills folder stays the runtime copy

`automation/skill_manifest.rs` (layer: automation, as `skills.rs`) records the skill in the store on each save: the artifact's source is `source/SKILL.md`, byte for byte what `skills::save` wrote (report 09 §6.7: the format does not change), and the envelope (`artifact.json`) sits next to it in the artifact's folder. The skills folder stays what the runtime reads (`use_skill`, supporting files, enabling), so nothing that loads skills changes. A skill's artifact is found by type `skill` and title = the skill's name (names are unique). A later save adds a version (`ArtifactStore::save`, author = who saved); deleting the skill deletes the artifact. A store failure is logged and does not fail the save: the skill itself is saved.

Alternative: write `artifact.json` inside `skills/<name>/` (rejected: it would not be "in the store", the gate and gallery read only the store, and it would be a second envelope writer).

### D2. Where a skill came from

`skills::save_from(config_dir, name, description, body, &SkillSource)`; `skills::save` keeps its signature and means "the user wrote it". The sources, set on the first save only (an origin does not change):

| Made by | `createdBy` | `aiGenerated` | `origin.chatId` | `sources[]` |
|---|---|---|---|---|
| Competências editor, restore | local user | none | — | — |
| Import of a file or folder | local user | none | — | `file`, `upload:<file or folder name>` |
| Import from a link, the catalog | local user | none | — | `web`, the URL |
| Claude plugin | local user | none | — | `web` (its link) or `file` (`upload:<plugin>`) |
| Agent bundle or template | local user | none | — | `file`, `upload:<bundle>` |
| Assistant (`save_skill`, approved proposal) | `agent:cortex` | generated | the chat | — |
| Learned from agent work | `agent:cortex` | generated | — | — |

`cortex-store` gains `ArtifactStore::create_with_sources(new, sources)`, which sets `provenance.sources` (a few lines; `Create` is unchanged, so no other caller moves).

### D3. Classification and the gate

A new skill artifact takes `privacy::new_artifacts` (the user's default for new artifacts, R5.10). `skill_manifest::classifications` reads them (a turn reads them from its cached envelopes); a skill with no artifact yet (saved before this change, or built-in) counts as `internal`, which any model may read, as today.

- `use_skill` runs with the turn's gate (`run_gated`): a skill the gate refuses is not loaded and the model is told the sentence the gate gives.
- The prompt's list of skills (`engine.rs`, `skill_list`) leaves out skills the gate refuses, so a model elsewhere does not even read their description.
- Saving a skill after a confidential read is already refused (R5.10, `handlers.rs`); unchanged.

The person changes a skill's classification from its gallery card (D4), with the same menu and command as any artifact.

### D4. The gallery: a Skills choice in the Type filter

The gallery spec says internal types are not listed, and a skill is managed in Competências. Both views are valid, so by the owner's rule the default stays (All types lists user types only) and the Type filter gets a **Skills** choice, shown when there are skill artifacts: it lists them, with their origin as the card's source line ("From the chat X", or "Imported from <name or URL>"). `chat_gallery` takes `skills: true` from the Artefactos gallery only (`gallery::list_with_skills`), so a project's Files tab and the code task deliverables list what they did; the window keeps skills out of All types and of the gallery's count. `set_classification` accepts skills; `delete` still refuses them (the card has no Delete for a skill; Competências deletes the skill and its artifact). Opening a skill card opens that skill's editor (the one Competências uses), and its menu offers "Edit in Skills" in place of Delete; it has no Export.

Alternative: a switch in settings (rejected: the filter is where a person already chooses what the gallery shows, and it needs no new setting).

### D5. Competências shows the origin

`chat_skill_origin(name)` returns the artifact's origin as the window shows it: the kind (`you`, `assistant`, `imported`), the chat id, the imported reference, and the classification. The editor shows one line under the name: "Written by you", "Saved by the assistant in the chat X", "Imported from …". One command in `knowledge_commands` (48 → 49, under 50).

### D6. Approval, sandboxing, network

Nothing new runs or reaches the network: the change writes the skill's text into the local, sealed store. No model can set a skill's origin (it is set by the code path that saves). The gate only narrows what models read.

## Risks / Trade-offs

- [Two copies of `SKILL.md`, folder and store] → the store copy is written by the same save; the single-version-mechanism package of R8 retires one.
- [A skill renamed outside the app has no artifact] → the next save creates one; the gate treats it as internal meanwhile.
- [Title lookup] → names are unique and validated; the oldest artifact wins if two raced.

## Migration Plan

None (goal.md). Existing skills get their artifact on their next save.
