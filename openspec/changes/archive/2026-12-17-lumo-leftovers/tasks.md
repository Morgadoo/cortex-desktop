## 1. Email connection id

- [x] 1.1 Rename `proton_mail` to `email` in `tools/connectors/email.rs` (id, secret name), `email/config.rs` (file `email.json`, comment), `tools/icons.rs`, `keychain/dpapi_paths.rs` test, `cortex-tools` `exposure.rs` and `registry/dispatch.rs` and their tests (design D1)
- [x] 1.2 Rename it in the webview: `shared/connector-catalog.json`, `chat/tool-labels.ts`, `pages/connections.ts`

## 2. Link scheme

- [x] 2.1 `links.rs` accepts only `cortex`; module comment; the old-scheme test asserts it is ignored (design D2)
- [x] 2.2 `tauri.conf.json` and the Flatpak desktop file register only `cortex`

## 3. Lumo-to-Cortex migration

- [x] 3.1 Delete `rename_migration.rs`, its `mod` and its call in `app.rs`; move the identifier to `settings::APP_ID` with its tauri.conf test; update `reporting.rs` (design D3)
- [x] 3.2 Remove `LEGACY_KEYCHAIN_SERVICE` and the legacy branches in `keyring_secrets.rs`
- [x] 3.3 Delete `core/storage-migration.ts` and its import in `shell/main.ts`

## 4. Data markers

- [x] 4.1 At rest `CRTXREST1`, sync `CRTXSYNC1` and `.cortex` (design D4); existing tests pass with the new markers
- [x] 4.2 Canvas key `appFiles` in `canvas.rs`, `canvas/app-files.ts` and `canvas/canvas.ts`
- [x] 4.3 Agent bundles accept only `cortex-agent`; the existing test that another format is refused covers it (a test naming the old format would put the old name back in the code)

## 5. Tests, comments and docs

- [x] 5.1 Reword the Lumo URLs in `webview.rs` and `microphone.rs` tests and the comment in `shared/connector-catalog.ts` (design D5)
- [x] 5.2 README (keep the credit line), changelog Unreleased, docs/architecture.md; `grep -ri lumo` outside docs, changelog, README credit, track.md and openspec finds nothing; `grep -r proton_mail` in code finds nothing

## 6. Checks

- [x] 6.1 No new user-facing strings (nothing to translate); run the checks in CONTRIBUTING.md "Before you push" and `bash scripts/openspec.sh validate lumo-leftovers --strict`; all pass
- [x] 6.2 In the running app, Ligações shows the email connection and its set-up dialog opens; screenshot
