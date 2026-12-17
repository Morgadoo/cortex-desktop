## 1. Skills in the store

- [x] 1.1 `cortex-store`: `ArtifactStore::create_with_sources` (design D2), with a test
- [x] 1.2 `automation/skill_manifest.rs`: `SkillSource`, record on save (create or new version), forget on delete, `classification`, origin view (design D1, D2, D5)
- [x] 1.3 `skills::save_from`; each place that saves a skill passes where it came from
- [x] 1.4 Tests: the assistant's skill is in the store with its chat; an imported one with its source; a second save adds a version; delete removes it

## 2. Classification and the gate

- [x] 2.1 `use_skill` with the turn's gate; the prompt's skill list without refused skills (design D3)
- [x] 2.2 Tests: a confidential skill is refused to a cloud model and listed to none, loaded on a model here

## 3. Window

- [x] 3.1 `chat_skill_origin`; the skill editor's origin line (design D5)
- [x] 3.2 Gallery: skills in `gallery::list`, the Skills choice of the Type filter, classification on a skill card, no Delete, open in Competências (design D4); `gallery-model.test.ts`
- [x] 3.3 Strings: `node scripts/ui-strings.mjs`; pt (tu), es, fr, de, ar
- [x] 3.4 Regenerate commands and types; plan row R8.25 and `track.md`

## 4. Checks

- [x] 4.1 App check on a private Xvfb with claude-haiku-5-5: the assistant saves a skill; it shows in the gallery under Skills with its origin; screenshots; the test skill deleted afterwards
- [ ] 4.2 Run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate skills-manifest --strict`; all pass
