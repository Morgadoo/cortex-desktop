## Context

Cortex Desktop is a GPL-3.0 fork of Proton's Lumo Desktop. The rename to Cortex (R0) kept internal names and data markers so existing data kept loading, and added a one-time migration from the old bundle id `me.proton.lumo-app`. goal.md now says there are no migrations until the first public release, and the R8 exit criterion asks that `grep -ri lumo` find only documentation. Before planning, the owner's computer was checked: no old folders, no keychain items under the old service, no sealed or synced files with the old markers, no saved email account (only a `connector_state.json` line for `proton_mail`, which becomes an orphan entry and is ignored), and no `lumoAppFiles` canvas.

## Goals / Non-Goals

**Goals:** no "lumo" in code, configuration or tests; the email connection is `email`; one link scheme.

**Non-Goals:** migrating anything; touching licence or attribution text; the accounts model; the word "Proton" where it names a real service; R8.11 email presets.

## Decisions

### D1. Rename the email connection id everywhere at once

`CONNECTOR_ID = "email"`, `SECRET_NAME = "email:password"`, settings file `email.json`. The id also appears as a match arm in `cortex-tools` (`exposure.rs`: private data, tools that read mail; `registry/dispatch.rs`), `tools/icons.rs`, the connector catalog JSON, `tool-labels.ts` and `pages/connections.ts`. The `cortex-tools` tests that use `proton_mail` as the example of a private connector use `email`. No migration (goal.md); the orphan entry in `connector_state.json` is harmless because state is looked up by id.

The hosts keep their `127.0.0.1` default (a local bridge such as Proton Mail Bridge listens there); only the comment that tied it to the old file goes.

### D2. Drop the `proton-lumo` scheme

`links::parse` accepts only `cortex`; `tauri.conf.json` `deep-link.desktop.schemes` and the Flatpak `MimeType` list only `cortex`. The test that a `proton-lumo://` link worked becomes a test that it is ignored.

### D3. Delete the Lumo-to-Cortex migration

Delete `rename_migration.rs` and its call in `app.rs`, `LEGACY_KEYCHAIN_SERVICE` and the legacy branches in `keyring_secrets.rs` (read fallback, delete loop, macOS and Linux account wipes), and `core/storage-migration.ts` with its import in `shell/main.ts`. The bundle identifier constant moves to `settings.rs` as `APP_ID` (it already defines `KEYCHAIN_SERVICE` from it, and `reporting.rs` reads it); the test that it matches `tauri.conf.json` moves with it.

### D4. New data markers, old ones not read

Same lengths, so offsets do not move: at rest `b"CRTXREST1\0"` (10 bytes), sync `b"CRTXSYNC1"` (9 bytes), sync file extension `.cortex`, canvas key `appFiles`, agent bundle format only `cortex-agent`. A file with an old marker is treated as plain (at rest) or skipped (sync), as any unknown file is today.

### D5. Tests and comments

Tests that use Lumo URLs as examples of outside sites (`webview.rs`, `microphone.rs`) use other outside URLs; comments that name Lumo are reworded (`connector-catalog.ts`: the catalog is handed to the page through the bridge). README loses the "Coming from Lumo Desktop" paragraph and keeps the credit line; the changelog's Unreleased entry no longer promises carry-over; docs/architecture.md drops `rename_migration.rs`.

## Layers

No new module. `rename_migration.rs` (app shell) and `core/storage-migration.ts` (webview core) are deleted; everything else is edited in place. `scripts/check-layers.py` is unaffected.

## Approval and sandboxing

Unchanged: the email tools keep their approval and exposure rules under the new id.

## Risks / Trade-offs

- Anyone with a saved email account, sealed data or sync files from before would lose access → accepted by goal.md (no users); checked absent on the owner's computer.
- A missed `proton_mail` match arm would silently drop the email connection's privacy rules → the `cortex-tools` exposure tests run against `email`, and a grep for `proton_mail` must return nothing.

## Platforms

Linux, macOS and Windows alike. The macOS keychain wipe and the Linux Secret Service wipe both lose their legacy loop; Windows had no legacy service. The Flatpak desktop file is Linux only.
