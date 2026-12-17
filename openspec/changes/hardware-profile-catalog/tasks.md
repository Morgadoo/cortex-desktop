# Tasks: hardware-profile-catalog

## 1. Catalogue and pins (Rust)

- [x] 1.1 Move `Entry`, `ModelFile`, `CATALOG`, `RETIRED` to `local_models/catalog.rs`; add `bytes`, `revision` and `LlamaChat` (family, size, active parameters, projector) (design D1, D2, D7)
- [x] 1.2 The new entries with SHA-256, sizes and revisions from Hugging Face's metadata (never from memory, no download); sizes for the existing weights; harrier's revision and the comment on its source (design D2, D10)
- [x] 1.3 Downloads fetch the pinned revision and use pinned sizes; the projector on request (design D2, D6)
- [x] 1.4 Candle guard in `models()` and `connect()`; the tier's context for the chat server (design D3, D7)
- [x] 1.5 Tests: pins, sizes, revisions, URLs, projectors, candle guard

## 2. The table (Rust)

- [x] 2.1 `local_models/device/table.rs`: `Tier`, `tier()`, the table, picks with alternatives and the stored choice (design D3, D8)
- [x] 2.2 `device.rs`: verdicts from the table in place of the ladder; `Stored.hardware` and `choices`; detection stores the hardware (design D4, D9)
- [x] 2.3 Tests for every tier (no GPU, 4, 8, 16, 32 GB, cards, Apple), Equilibrado's projector, `Ram32` = R5.1's defaults; R5.3's verdict tests moved to the table

## 3. Privado (Rust)

- [x] 3.1 `profiles::pick_private` and `resolve` with this computer's table; the not-available message (design D5)
- [x] 3.2 `download_profile` and the commands `chat_download_profile_model`, `chat_set_profile_model`; `ProfilesView` lists this computer's picks (design D6, D8)
- [x] 3.3 Tests with fakes: the pick per tier, the fallbacks, the download plan with the projector, a fake `llama-server` started with `--mmproj` and the tier's context

## 4. Interface

- [x] 4.1 `core/this-computer.ts`: size, download offer, the alternatives' options; tests
- [x] 4.2 `settings/this-computer.ts`: Download on the screen (confirm above 5 GB); the advanced card `local-model-per-profile` in the schema; the model menu's Privado row offers the downloads
- [x] 4.3 `node scripts/ui-strings.mjs`; translations in pt ("tu"), es, fr, de, ar; `npm run check:i18n`

## 5. Docs and checks

- [x] 5.1 `track.md` (R5.2 D8, R5.3 ladder, R5.6 harrier closed), `docs/modelos-locais-medicoes.md` pointer to the table
- [x] 5.2 App check on a private Xvfb, fresh HOME, private D-Bus, mock keyring: the screen with this PC's table, Privado and the model it offers; at most one ≤ 1 GB model run and deleted; screenshots. Findings fixed: the 4/8 GB context is 16K (the chat's prompt alone is 8.2K tokens), the menu offers only models that fit the free memory, the model menu scrolls, pt uses "Transferir"
- [ ] 5.3 CONTRIBUTING.md "Before you push" checks and `bash scripts/openspec.sh validate hardware-profile-catalog --strict`
