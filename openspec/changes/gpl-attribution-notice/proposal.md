## Why

Roadmap phase **R8 (Emagrecer)**, follow-up to R8.4 `lumo-leftovers`: track.md left open "no NOTICE file and no mention of Lumo in About: a legal question for the owner". The owner asked us to do what the licence requires. Cortex Desktop is a modified version of Proton's Lumo Desktop, which is GPL-3.0-only. The licence asks a modified work to carry a notice that it was modified and when (§5(a)), an interactive program to show its Appropriate Legal Notices (§5(d), defined in §0: a copyright notice, no warranty, the licence and how to read it), recipients to get a copy of the licence (§4) and a way to the corresponding source (§6). Today the app ships no LICENSE in its packages, and About shows only the version in a native dialog. This is our reading of the licence, not a legal opinion.

## What Changes

- A top-level `NOTICE`: Cortex Desktop is a modified version of Lumo Desktop by Proton AG (upstream `https://github.com/ProtonLumo/lumo-desktop`, GPL-3.0-only); modifications began on 2026-11-17 and the git history lists every change; where the source is; "Proton" and "Lumo" are trademarks of their owners and Cortex is not affiliated or endorsed. No Proton logos.
- About Cortex becomes a dialog in the page, opened from the app menu, the account menu's licence line and the tray: version, copyright line, "This program comes with ABSOLUTELY NO WARRANTY", free software under GPL-3.0 with the licence readable in the app (offline), the credit "Based on Lumo Desktop by Proton AG" ("Baseado no Lumo Desktop, da Proton AG"), the trademark line, and links to the source and to Lumo Desktop.
- Packages ship LICENSE and NOTICE: Tauri bundle resources (deb, rpm, AppImage, macOS, Windows) and the Flatpak's `/app/share/licenses/<app-id>/`. The bundle gets a `copyright` string.
- The README credit links to NOTICE.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `shell/app-identity`: the attribution requirement now names NOTICE, the About notices and the packaged files; "lumo" may appear in the attribution code and its tests.

## Impact

- Rust: new `src-tauri/src/about.rs` (app shell: the tray's About, the licence text command, config tests); `tray.rs`; generated `handlers.rs` and `permissions/commands.toml`; `capabilities/chat.json`.
- Webview: new `shell/about.ts`, `shell/about-notices.ts` and its test; `shell/sidebar.ts`, `shell/footer.ts`, `shell/main.ts`; `styles/app/ui/menus-dialogs.css`.
- Packaging: `tauri.conf.json`, the Flatpak manifest.
- Eight new strings in five languages. No new network call (the links open only when clicked), no setting, no stored data.

## Out of scope

- A legal opinion: the owner may still ask for one (goal.md).
- Third-party notices beyond what THIRD-PARTY-NOTICES.md already covers.
- Copyright headers in source files: upstream had none (checked in the import commit 44d10320), so none were dropped or need restoring.
