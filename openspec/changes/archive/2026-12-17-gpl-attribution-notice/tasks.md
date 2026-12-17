## 1. NOTICE and packaging

- [x] 1.1 Write `NOTICE`: modified version of Lumo Desktop by Proton AG, upstream URL, GPL-3.0-only, modifications since 2026-11-17 with the git history listing every change, source URL, trademarks, not a legal opinion
- [x] 1.2 Check the upstream import for copyright headers (none, nothing to restore)
- [x] 1.3 `tauri.conf.json`: `bundle.resources` for LICENSE and NOTICE, `bundle.copyright`; Flatpak installs both into `/app/share/licenses/<app-id>/` (design D4)
- [x] 1.4 Rust tests: the licence is the GPL-3.0, NOTICE has the required statements, the bundle and the Flatpak ship both files

## 2. About Cortex

- [x] 2.1 `about.rs`: the tray's About shows the main window and emits `chat://open-about`; `about_licence_text` (design D1, D2); register and permit the command
- [x] 2.2 `shell/about-notices.ts` and `shell/about.ts`: version, copyright, no warranty, GPL-3.0 with the licence readable in the app, the credit, trademarks, source and upstream links; opened from the app menu, the account menu's licence line and the event (design D3)
- [x] 2.3 Styles with tokens only
- [x] 2.4 Translate the new strings into pt (with "tu"), es, fr, de and ar; the credit in pt reads "Baseado no Lumo Desktop, da Proton AG."
- [x] 2.5 Webview test: About's notices hold the copyright line, no warranty, the licence, the credit, the source and the trademark line

## 3. Records

- [x] 3.1 README credit links to NOTICE; track.md note answered (not a legal opinion)

## 4. Checks

- [x] 4.1 Open About in the app and take a screenshot
- [x] 4.2 Run the checks in CONTRIBUTING.md "Before you push", `generate-types --check` and `bash scripts/openspec.sh validate gpl-attribution-notice --strict`; all pass
