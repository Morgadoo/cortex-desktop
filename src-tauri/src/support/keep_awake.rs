//! Keeping the computer from sleeping while something works (R6.19: a scheduled run whose task
//! asks for it). A [`KeepAwake`] holds the system's sleep inhibitor until it is dropped.
//!
//! - Linux: logind's `Inhibit("sleep:idle", …, "block")` on the system bus, held as a file
//!   descriptor; when that is not reachable (a Flatpak without system-bus access), the desktop
//!   portal's `Inhibit` (suspend and idle), held by its request and closed on drop.
//! - macOS: a `caffeinate -i -s -w <our pid>` child, killed on drop (it also ends with the app).
//! - Windows: nothing. `SetThreadExecutionState` holds only for the calling thread, and the
//!   work moves between threads; doing it properly needs a dedicated thread, so it is left out.

/// A held sleep inhibitor; released when dropped.
pub struct KeepAwake {
    #[cfg(target_os = "linux")]
    _held: linux::Held,
    #[cfg(target_os = "macos")]
    child: std::process::Child,
}

impl std::fmt::Debug for KeepAwake {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeepAwake")
    }
}

impl KeepAwake {
    /// Asks the system not to sleep, saying `why`; `None` when it cannot (no bus, no portal, or
    /// a system this does not cover).
    pub fn acquire(why: &str) -> Option<Self> {
        #[cfg(target_os = "linux")]
        {
            let held = linux::acquire(why);
            if held.is_none() {
                log::warn!("could not keep the computer awake: no logind or portal inhibitor");
            }
            held.map(|h| Self { _held: h })
        }
        #[cfg(target_os = "macos")]
        {
            let _ = why;
            std::process::Command::new("caffeinate")
                .args(["-i", "-s", "-w", &std::process::id().to_string()])
                .spawn()
                .map_err(|e| log::warn!("could not keep the computer awake: {e}"))
                .ok()
                .map(|child| Self { child })
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            let _ = why;
            None
        }
    }
}

#[cfg(target_os = "macos")]
impl Drop for KeepAwake {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use dbus::arg::{OwnedFd, PropMap, Variant};
    use dbus::blocking::Connection;
    use dbus::Path;
    use std::time::Duration;

    const WAIT: Duration = Duration::from_secs(2);

    /// What keeps the inhibitor alive: logind's descriptor, or the portal's request (with the
    /// connection it belongs to; the portal drops it when the connection closes).
    pub(super) enum Held {
        Logind(#[allow(dead_code)] OwnedFd),
        Portal(Connection, Path<'static>),
    }

    pub(super) fn acquire(why: &str) -> Option<Held> {
        logind(why).or_else(|| portal(why))
    }

    fn logind(why: &str) -> Option<Held> {
        let conn = Connection::new_system().ok()?;
        let proxy = conn.with_proxy("org.freedesktop.login1", "/org/freedesktop/login1", WAIT);
        let (fd,): (OwnedFd,) = proxy
            .method_call(
                "org.freedesktop.login1.Manager",
                "Inhibit",
                ("sleep:idle", "Cortex", why, "block"),
            )
            .ok()?;
        Some(Held::Logind(fd))
    }

    fn portal(why: &str) -> Option<Held> {
        let conn = Connection::new_session().ok()?;
        let proxy = conn.with_proxy(
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            WAIT,
        );
        let mut options = PropMap::new();
        options.insert("reason".into(), Variant(Box::new(why.to_string())));
        // 4 = suspend, 8 = idle.
        let (handle,): (Path<'static>,) = proxy
            .method_call(
                "org.freedesktop.portal.Inhibit",
                "Inhibit",
                ("", 4u32 | 8u32, options),
            )
            .ok()?;
        Some(Held::Portal(conn, handle))
    }

    impl Drop for Held {
        fn drop(&mut self) {
            if let Held::Portal(conn, handle) = self {
                let proxy = conn.with_proxy("org.freedesktop.portal.Desktop", handle.clone(), WAIT);
                let _: Result<(), _> =
                    proxy.method_call("org.freedesktop.portal.Request", "Close", ());
            }
        }
    }
}
