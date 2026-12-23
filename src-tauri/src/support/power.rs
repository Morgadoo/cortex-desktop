//! Whether the computer is saving power.

/// Whether "Power Saver" is on, as the desktop portal says; no when nobody says. Waits for the
/// answer up to half a second: not for an async thread.
pub(crate) fn saving() -> bool {
    #[cfg(target_os = "linux")]
    {
        portal().unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// The PowerProfileMonitor portal, which a Flatpak may ask too.
#[cfg(target_os = "linux")]
fn portal() -> Option<bool> {
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties as _;
    let session = dbus::blocking::Connection::new_session().ok()?;
    let portal = session.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        std::time::Duration::from_millis(500),
    );
    portal
        .get(
            "org.freedesktop.portal.PowerProfileMonitor",
            "power-saver-enabled",
        )
        .ok()
}
