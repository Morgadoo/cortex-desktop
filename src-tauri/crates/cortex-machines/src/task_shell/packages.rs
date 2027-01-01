//! The way from an isolated command to the package store (design D2 and D3 of `trusted-packages`):
//! a socket made for that one command, the helper that passes the tools' connections to it, and the
//! certificate with which the store answers. The app puts the three in a folder; each is mounted by
//! itself, so nothing else of that folder is seen inside.

use std::ffi::OsString;
use std::path::Path;

pub const SOCKET: &str = "socket";
pub const RELAY: &str = "relay";
pub const CERTIFICATE: &str = "ca.pem";

/// Where they are inside.
const INSIDE: &str = "/run/cortex-packages";
/// With whether the command may write to it, which connecting to a socket needs.
const FILES: [(&str, bool); 3] = [(SOCKET, true), (RELAY, false), (CERTIFICATE, false)];

/// What makes npm, pip, uv and Cargo trust the store, only inside. The helper adds its own address.
pub fn variables() -> impl Iterator<Item = (String, String)> {
    [
        "NODE_EXTRA_CA_CERTS",
        "SSL_CERT_FILE",
        "PIP_CERT",
        "CARGO_HTTP_CAINFO",
    ]
    .into_iter()
    .map(|name| (name.to_owned(), format!("{INSIDE}/{CERTIFICATE}")))
}

/// For bubblewrap, after this computer's own programs: Cargo is then offline and reads the person's
/// own registry folder, which it may not write. With the store it uses the project's cache.
pub(super) fn over_own_tools() -> impl Iterator<Item = OsString> {
    let home = ["--setenv", "CARGO_HOME", "/cache/cargo"];
    let online = ["--setenv", "CARGO_NET_OFFLINE", "false"];
    home.into_iter().chain(online).map(OsString::from)
}

/// What goes before the command, for the helper to start it.
pub(super) fn before_the_command() -> [OsString; 2] {
    [RELAY, SOCKET].map(|file| format!("{INSIDE}/{file}").into())
}

/// For bubblewrap, from `folder`.
pub(super) fn mounts(folder: &Path) -> Vec<OsString> {
    let mount = |(file, writes): (&str, bool)| {
        let flag = if writes { "--bind" } else { "--ro-bind" };
        let inside = format!("{INSIDE}/{file}");
        [flag.into(), folder.join(file).into(), inside.into()]
    };
    FILES.into_iter().flat_map(mount).collect()
}

/// For Podman's `--volume`. `relabel`: the container is confined by SELinux.
pub(super) fn volumes(folder: &Path, relabel: bool) -> impl Iterator<Item = OsString> + '_ {
    FILES.into_iter().map(move |(file, writes)| {
        let mut spec = folder.join(file).into_os_string();
        let access = if writes { "rw" } else { "ro" };
        let label = if relabel { ",z" } else { "" };
        spec.push(format!(":{INSIDE}/{file}:{access}{label}"));
        spec
    })
}
