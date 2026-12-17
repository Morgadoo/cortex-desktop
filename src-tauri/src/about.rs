//! The About screen from outside the page (the tray and the app menu), and the licence text it
//! shows. GPL-3.0 §5(d) asks an interactive program to show its legal notices and how to read
//! the licence; the page draws them, and the licence comes from here so it reads offline.

use tauri::{AppHandle, Emitter, Manager};

use crate::{main_window, updater};

/// The GPL-3.0 text, as the repository's LICENSE, compiled in so the About screen works without
/// the bundled file (a development build has none).
const LICENSE: &str = include_str!("../../LICENSE");

/// Shows the main window and asks its page to open About.
pub fn show(app_handle: &AppHandle) -> Result<(), String> {
    if updater::is_required(app_handle) {
        return Ok(());
    }
    main_window::show(app_handle)?;
    app_handle
        .get_webview(main_window::LABEL)
        .ok_or_else(|| "Cortex window is not open".to_string())?
        .emit("chat://open-about", ())
        .map_err(|e| e.to_string())
}

/// The licence the app is under, for About's "Read the licence".
#[tauri::command]
pub fn about_licence_text() -> String {
    LICENSE.to_owned()
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

    fn read(path: &str) -> String {
        std::fs::read_to_string(Path::new(ROOT).join(path)).unwrap()
    }

    #[test]
    fn the_licence_is_the_gpl_version_3() {
        assert!(super::LICENSE.contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(super::LICENSE.contains("Version 3, 29 June 2007"));
    }

    #[test]
    fn the_notice_credits_lumo_desktop_and_says_where_the_source_is() {
        let notice = read("NOTICE");
        for needed in [
            "modified version of Lumo Desktop by Proton AG",
            "https://github.com/ProtonLumo/lumo-desktop",
            "2026-11-17",
            "git history",
            "https://github.com/Morgadoo/cortex-desktop",
            "ABSOLUTELY NO WARRANTY",
            "not affiliated",
        ] {
            assert!(notice.contains(needed), "NOTICE lacks {needed:?}");
        }
    }

    #[test]
    fn every_package_ships_the_licence_and_the_notice() {
        // The Tauri bundles (deb, rpm, AppImage, macOS, Windows) take both as resources.
        let config: serde_json::Value =
            serde_json::from_str(&read("src-tauri/tauri.conf.json")).unwrap();
        let resources = &config["bundle"]["resources"];
        assert_eq!(resources["../LICENSE"], "LICENSE");
        assert_eq!(resources["../NOTICE"], "NOTICE");
        // The Flatpak, built from the .deb, puts them where Flatpak keeps licences.
        let manifest = read("flatpak/io.github.morgadoo.cortex-desktop.yml");
        for file in ["LICENSE", "NOTICE"] {
            let line = format!(
                "install -Dm644 deb/usr/lib/cortex/{file} /app/share/licenses/io.github.morgadoo.cortex-desktop/{file}"
            );
            assert!(
                manifest.contains(&line),
                "the Flatpak does not install {file}"
            );
        }
    }
}
