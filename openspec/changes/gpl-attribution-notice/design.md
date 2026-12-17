## Context

Lumo Desktop 0.5.9 was imported as commit 44d10320; the first Cortex commit (b7add719) is dated 2026-11-17. The upstream repository is `https://github.com/ProtonLumo/lumo-desktop` (its README matches the imported one; GitHub reports GPL-3.0). Upstream source files carry no copyright headers and its About was a native dialog with the version only. The page already has an "About Cortex" item in its app menu that asked the backend for that native dialog.

This is a reading of GPL-3.0 §4, §5(a), §5(d), §6 and §0, not a legal opinion.

## Goals / Non-Goals

**Goals:** NOTICE with the §5(a) statement; Appropriate Legal Notices in About; LICENSE and NOTICE in every package; one About, reachable from the page and the tray.

**Non-Goals:** a legal opinion; Proton branding; relicensing.

## Decisions

### D1. About is a page dialog, not a native one

A native message box (`dialog::branded`) cannot hold a scrolling licence or links on Linux. About moves into the page (`shell/about.ts`); the tray and the app menu's `about` action show the main window and emit `chat://open-about`, as Settings does with `chat://open-settings`. One About for every platform. The account menu's foot line ("Cortex … · open source, GPL-3.0") becomes a button to it.

### D2. The licence is compiled in

`about_licence_text` returns `include_str!("../../LICENSE")`, so About shows the licence without a network and in a development build, which has no bundled resources. The page asks for it on first "Read the licence" only. Links to the source and to Lumo Desktop open in the browser when clicked; nothing is fetched otherwise.

### D3. The notices live in their own module

`shell/about-notices.ts` holds the strings and URLs; `about.ts` draws them. The unit tests run without a window, so the test reads the notices module (and the Portuguese translation of the credit).

### D4. Packaging

`bundle.resources` maps `../LICENSE` and `../NOTICE` to `LICENSE` and `NOTICE`, so every Tauri bundle carries them next to the app's resources (Linux: `/usr/lib/cortex/`). The Flatpak, built from the .deb, installs both from there into `/app/share/licenses/io.github.morgadoo.cortex-desktop/`. `bundle.copyright` names Proton AG and the Cortex Desktop contributors. A Rust test reads `tauri.conf.json` and the Flatpak manifest.

No `bundle.licenseFile`: on Windows and macOS it adds a licence page the user must accept, which GPL-3.0 does not ask for.

### D5. Copyright line without a year

Upstream gives no copyright year; the line says "Copyright © Proton AG and the Cortex Desktop contributors" rather than invent one.

## Layers

`about.rs` is in the app shell (`src-tauri/src/`, beside `tray.rs` and `settings/window.rs`); it uses `main_window` and `updater` only. The webview files are in `shell/`, using `core/call` and `ui/`. `scripts/check-layers.py` covers only `chat/` and is unaffected.

## Approval and sandboxing

Nothing runs commands, reads user files or lets a model act. The one new command returns a constant string.

## Platforms

Linux, macOS and Windows alike: the dialog is in the page, the tray path is shared, and the resources go into every bundle. The Flatpak step is Linux-only.

## Risks

- If Tauri placed Linux resources elsewhere than `/usr/lib/cortex/`, the Flatpak build would fail at the `install` line, loudly, rather than ship without the files.
