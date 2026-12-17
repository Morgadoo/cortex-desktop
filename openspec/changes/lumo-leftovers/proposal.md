## Why

Roadmap phase **R8 (Emagrecer)**, package R8.4, from report 02 §5.1 point 4 and §5.3, and report 00 §11 point 10. Cortex Desktop began as a fork of Proton's Lumo Desktop, and the code still carries the old identity: the email connection's id is `proton_mail`, links answer to `proton-lumo://`, and about twenty files mention "lumo" in names, data markers, migrations and tests. R8 is done only when `grep -ri lumo` finds documentation alone. goal.md allows changing stored formats without migrating, because nobody uses the app yet.

## What Changes

- The email connection's id becomes `email`: its tools, approvals and exposure rules, its settings file (`email.json`), its keychain entry (`email:password`), its icon and the Ligações page. **BREAKING** (no users): an email account saved under the old id must be set up again.
- **BREAKING** The `proton-lumo://` link scheme is no longer registered or accepted (Tauri config, Flatpak desktop file, link parser). `cortex://` stays.
- The Lumo-to-Cortex migration goes: moving `me.proton.lumo-app` folders at start, moving keychain secrets from the old service, and copying `lumo.*` interface preferences to `cortex.*`.
- Data markers take Cortex names, without reading the old ones: at-rest encryption `LUMOREST1` becomes `CRTXREST1`, sync `LUMOSYNC1` becomes `CRTXSYNC1` and sync files `.lumo` become `.cortex`, the multi-file app key `lumoAppFiles` becomes `appFiles`, and agent bundles accept only the `cortex-agent` format.
- Tests and comments that use Lumo URLs or names are reworded.
- README, changelog and docs/architecture.md stop describing the migration.

## Capabilities

### New Capabilities

- `shell/app-identity`: the names the app answers to and writes (link scheme, connection ids, data markers), and the attribution it keeps to the project it was forked from.

### Modified Capabilities

None.

## Impact

- Rust: `chat/integrations/links.rs`, `tools/connectors/email*`, `tools/icons.rs`, `tools/keychain/`, `settings.rs`, `app.rs`, `lib.rs`, `reporting.rs`, `rename_migration.rs` (deleted), `chat/storage/sync.rs`, `chat/toolkit/canvas.rs`, `chat/automation/agents/bundles.rs`, `webview.rs`, `microphone.rs`; crates `cortex-store` (`at_rest.rs`) and `cortex-tools` (`exposure.rs`, `registry/dispatch.rs`, tests).
- Webview: `pages/connections.ts`, `chat/tool-labels.ts`, `canvas/app-files.ts`, `canvas/canvas.ts`, `core/storage-migration.ts` (deleted), `shell/main.ts`, `shared/connector-catalog.json` and `.ts`.
- Packaging: `tauri.conf.json`, `flatpak/io.github.morgadoo.cortex-desktop.desktop`.
- No new user-facing strings, no new network call, no new setting.
- Checked on the owner's computer before planning: no `me.proton.lumo-app` folders, no keychain items under the old service, no files with the old markers, no saved email account, and no `lumoAppFiles` canvas. Nothing of theirs is lost.

## Out of scope

- Attribution and licence text: LICENSE, the README credit that the project began as a fork of Proton's Lumo Desktop, and any copyright notice. They stay as the GPL-3.0 requires.
- Historical documentation: changelog entries of past releases, reports, archived OpenSpec changes and track.md notes.
- The single-profile `accounts/<id>/` model (report 02 §5.1 point 4, first half) and the word "Proton" where it names a real service (Proton Mail Bridge as an email server, Proton calendars).
- Email server presets (R8.11).
