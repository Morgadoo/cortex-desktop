# Tasks: model-profiles-picker

## 1. Profiles in the backend

- [x] 1.1 Add `src-tauri/src/chat/models/profiles.rs` (`Profile`, `ProfileModels`, `ProfileSettings`, `classify`, `cloud_provider`, `pick_cloud`, `pick_local`, `resolve`); add `profiles` to `ProvidersFile`; re-export from `chat.rs`; verify unit tests `gateway_ids_map_to_haiku_sonnet_and_sonnet`, `catalogue_models_pick_the_newest_of_each_tier`, `a_missing_tier_falls_back_to_the_nearest`, `a_users_choice_wins_even_when_unlisted`, `private_picks_local_models_by_size`, `private_never_falls_back_to_the_cloud`, `the_provider_follows_the_setting_then_the_default_model`, `profile_references_round_trip`
- [x] 1.2 List the three profiles in the model list (`providers::models`) and start new installs on Equilibrado (`chat_list_models`); `chat_set_default_model` saves the previous provider when a profile is chosen and none is saved
- [x] 1.3 Resolve profiles for turns (`profile_route` in `turn/engine/routing.rs`, called after `auto_route`) with the implied thinking level, and for errands (`connect_model`); verify `a_profile_turn_runs_on_the_mapped_model` (changing profile changes the model the turn used) and `the_profile_sets_a_thinking_floor` (also `changing_profile_changes_the_resolved_model`, `private_without_a_local_model_stops_the_turn`, `names_are_read_as_words`, `saved_settings_drop_empty_and_looping_choices`)
- [x] 1.4 Commands `chat_model_profiles` and `chat_set_model_profiles`; run `python3 scripts/generate-commands.py` and `LC_ALL=C bash scripts/generate-types.sh`

## 2. The window

- [x] 2.1 Profile helpers in `core/profiles.ts` (a pure module, so it is tested without the backend) and API calls in `core/api.ts`; verify a `.test.ts` for the helpers (labels, `isProfile`, bar label)
- [x] 2.2 Rewrite `openModelPicker`: three profile rows with the model each uses, the Privado switch, "See all models ›" only with advanced options on (the existing list, without the profiles), back to profiles
- [x] 2.3 Composer bar: the profile's label on the model button; the thinking control hidden for profiles; picking a profile resets the thinking level
- [x] 2.4 Advanced "Model profiles" card in Settings → Providers & models (provider, three cloud and three local choices with free text), only with advanced options on; settings search entry
- [x] 2.5 Styles for the profile rows (light and dark)

## 3. Translations

- [x] 3.1 Run `node scripts/ui-strings.mjs`; add the new strings to `src-tauri/i18n/{pt,es,fr,de,ar}.json` (European Portuguese with "tu"; Rápido, Equilibrado, Inteligente, "Privado (no computador)"); verify `npm run check:i18n`

## 4. Verification in the app

- [x] 4.1 On :99 with the owner's gateway: switch profile, send a short turn on Rápido and on Equilibrado (only claude-haiku-5-5 / claude-sonnet-5-5), confirm the model used each time; screenshots of the picker in light and dark, and of "See all models" with advanced options on; delete the test chat in the UI and restore any setting changed (done on Linux: Rápido mapped to claude-haiku-5-5 in the advanced card, the turn ran on `openai/claude-haiku-5-5`; Equilibrado ran on `openai/claude-sonnet-5-5`, per traces.db and the conversation; Privado with no local model stopped the turn with the set-up message and no model call; screenshots light and dark; chat deleted, settings and theme restored)

## 5. Checks

- [x] 5.1 Run the checks in CONTRIBUTING.md "Before you push" (`npm run typecheck && npm run lint && npm run build:webview && npm run check:i18n && npm test`; in `src-tauri` `cargo fmt --all --check`, `cargo clippy --workspace --features cortex/test-utils --all-targets -- -D warnings`, `cargo test --workspace --features cortex/test-utils`; `python3 scripts/check-layers.py`, `check-statics.py`, `measure-plan.py --check`, `generate-commands.py --check`) and `bash scripts/openspec.sh validate model-profiles-picker --strict`; all pass
