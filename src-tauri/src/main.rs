#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    {
        // AppRun exports GTK_THEME even when APPIMAGE_GTK_THEME was only a shell
        // variable. The forced variant overrides every later GtkSettings change.
        let variant = appimage_variant(
            std::env::var_os("APPDIR").is_some(),
            std::env::var("GTK_THEME").ok().as_deref(),
        );
        if variant.is_some() {
            // Before GTK, startup helpers or any other threads can read the environment.
            std::env::remove_var("GTK_THEME");
        }
        cortex_lib::run(variant);
    }
    #[cfg(not(target_os = "linux"))]
    cortex_lib::run();
}

#[cfg(target_os = "linux")]
fn appimage_variant(appdir: bool, theme: Option<&str>) -> Option<bool> {
    match (appdir, theme) {
        (true, Some("Adwaita:dark")) => Some(true),
        (true, Some("Adwaita:light")) => Some(false),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
#[test]
fn only_release_the_two_appimage_variants() {
    assert_eq!(appimage_variant(true, Some("Adwaita:dark")), Some(true));
    assert_eq!(appimage_variant(true, Some("Adwaita:light")), Some(false));
    assert_eq!(appimage_variant(false, Some("Adwaita:dark")), None);
    assert_eq!(appimage_variant(true, Some("HighContrast")), None);
    assert_eq!(appimage_variant(true, None), None);
}
