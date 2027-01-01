//! Read-only development tools for offline task commands. Never inherit the host PATH or home.
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// `with_store`: the command has a way to the package store.
pub fn development_tools(tree: &Path, with_store: bool) -> Vec<OsString> {
    let Some(home) = env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    // A home reached through a symlink (`/home` → `/var/home`) would fail `safe` everywhere.
    let home = home.canonicalize().unwrap_or(home);
    let path = env::var_os("PATH").unwrap_or_default();
    let rust = Rust {
        cargo: located("CARGO_HOME", &home, ".cargo"),
        rustup: located("RUSTUP_HOME", &home, ".rustup"),
    };
    let mut args = mounts(tree, &home, &rust, env::split_paths(&path));
    if with_store {
        args.extend(super::packages::over_own_tools());
    }
    args
}

/// Where rustup keeps Cargo and the toolchains: `CARGO_HOME` and `RUSTUP_HOME` when set to an
/// absolute path, as rustup itself reads them, else their places in the home.
struct Rust {
    cargo: PathBuf,
    rustup: PathBuf,
}

fn located(var: &str, home: &Path, default: &str) -> PathBuf {
    env::var_os(var)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|p| p.canonicalize().unwrap_or(p))
        .unwrap_or_else(|| home.join(default))
}

fn safe(path: &Path) -> bool {
    path.is_absolute() && path.canonicalize().is_ok_and(|p| p == path)
}

fn binaries(dir: &Path, dest: &Path, args: &mut Vec<OsString>) {
    if !safe(dir) {
        return;
    }
    let Ok(files) = dir.read_dir() else { return };
    for file in files.flatten() {
        let name = file.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let Ok(src) = file.path().canonicalize() else {
            continue;
        };
        if !src.starts_with(dir) || !src.is_file() || !safe(&src) {
            continue;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if !src
                .metadata()
                .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
            {
                continue;
            }
        }
        use std::io::Read;
        let mut magic = [0; 4];
        if std::fs::File::open(&src)
            .and_then(|mut f| f.read_exact(&mut magic))
            .is_err()
            || &magic != b"\x7fELF"
        {
            continue;
        }
        args.extend([
            "--ro-bind".into(),
            src.into_os_string(),
            dest.join(name).into_os_string(),
        ]);
    }
}

fn mounts(
    tree: &Path,
    home: &Path,
    rust: &Rust,
    path: impl Iterator<Item = PathBuf>,
) -> Vec<OsString> {
    let mut args = Vec::new();
    let mut bins = vec![tree.join("node_modules/.bin"), tree.join(".venv/bin")];
    let (cargo, rustup) = (&rust.cargo, &rust.rustup);
    binaries(&cargo.join("bin"), Path::new("/tools/cargo"), &mut args);
    bins.push("/tools/cargo".into());
    for dir in path {
        if dir == home.join(".local/bin") {
            binaries(&dir, Path::new("/tools/local"), &mut args);
            bins.push("/tools/local".into());
            continue;
        }
        // fnm puts a per-shell symlink on PATH; Volta puts a shim there.
        let dir = if dir == home.join(".volta/bin") {
            let versions = home.join(".volta/tools/image/node");
            let Some(bin) = versions
                .read_dir()
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .map(|v| v.path().join("bin"))
                .filter(|p| p.join("node").is_file())
                .max()
            else {
                continue;
            };
            bin
        } else {
            dir.canonicalize().unwrap_or(dir)
        };
        let Some(prefix) = dir.parent() else { continue };
        let node = [
            ".nvm/versions/node",
            ".volta/tools/image/node",
            ".local/share/fnm/node-versions",
            ".fnm/node-versions",
        ];
        if dir.ends_with("bin")
            && node.iter().any(|base| prefix.starts_with(home.join(base)))
            && safe(prefix)
            && dir.join("node").is_file()
        {
            for name in ["bin", "lib/node_modules", "include/node"] {
                let part = prefix.join(name);
                if safe(&part) {
                    args.extend([
                        "--ro-bind".into(),
                        part.clone().into_os_string(),
                        part.into_os_string(),
                    ]);
                }
            }
            bins.push(dir);
        }
    }
    for (from, to) in [
        (cargo.join("registry"), "/tmp/cargo/registry"),
        (rustup.join("toolchains"), "/tmp/rustup/toolchains"),
        (rustup.join("settings.toml"), "/tmp/rustup/settings.toml"),
    ] {
        if safe(&from) {
            args.extend(["--ro-bind".into(), from.into_os_string(), to.into()]);
        }
    }
    bins.extend(env::split_paths(
        "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin",
    ));
    if let Ok(value) = env::join_paths(bins) {
        args.extend(["--setenv".into(), "PATH".into(), value]);
    }
    for (key, value) in [
        ("CARGO_HOME", "/tmp/cargo"),
        ("RUSTUP_HOME", "/tmp/rustup"),
        ("CARGO_NET_OFFLINE", "true"),
        ("CARGO_BUILD_JOBS", "4"),
    ] {
        args.extend(["--setenv".into(), key.into(), value.into()]);
    }
    args
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::task_shell::{self, Program, TaskShell};
    use std::{fs, process::Command};

    #[test]
    fn home_binary_is_read_only_and_credentials_hidden() {
        if !Command::new("bwrap")
            .args(["--ro-bind", "/", "/", "--unshare-all", "true"])
            .status()
            .is_ok_and(|s| s.success())
        {
            task_shell::tests::unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
            return;
        }
        let tmp = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let home = tmp.path();
        let bin = home.join(".local/bin");
        let tree = home.join("tree");
        for dir in [
            &bin,
            &tree,
            &home.join(".ssh"),
            &home.join(".cargo"),
            &home.join("cache"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::copy("/usr/bin/true", bin.join("fake-tool")).unwrap();
        use std::os::unix::fs::PermissionsExt;
        fs::write(bin.join("script"), "#!/bin/sh\ntrue").unwrap();
        fs::set_permissions(bin.join("script"), fs::Permissions::from_mode(0o755)).unwrap();
        fs::create_dir_all(home.join(".cargo/git/db")).unwrap();
        for path in [
            ".ssh/key",
            ".npmrc",
            ".git-credentials",
            ".cargo/credentials.toml",
            ".cargo/git/db/config",
        ] {
            fs::write(home.join(path), "hidden").unwrap();
        }
        std::os::unix::fs::symlink("/usr/bin/true", bin.join("escape")).unwrap();
        let line = format!("set -e; fake-tool; test ! -w /tools/local/fake-tool; test ! -e /tools/local/escape; test ! -e /tmp/cargo/credentials.toml; test ! -e /tools/local/script; test ! -r /tmp/cargo/git/db/config; for f in .ssh/key .npmrc .git-credentials .cargo/credentials.toml; do test ! -r '{}/'\"$f\"; done", home.display());
        let spec = TaskShell {
            worktree: &tree,
            made_here: true,
            workdir: &tree,
            network: false,
            program: Program::Shell(&line),
            timeout_secs: 10,
            packages: None,
            checked: crate::task_shell::Checked::default(),
        };
        let mut args = task_shell::bwrap_args(
            &spec,
            None,
            &home.join("cache"),
            task_shell::system_mounts(&task_shell::host_entry),
        );
        let rust = Rust {
            cargo: home.join(".cargo"),
            rustup: home.join(".rustup"),
        };
        task_shell::add_mounts(&mut args, mounts(&tree, home, &rust, [bin].into_iter()));
        assert!(Command::new("bwrap")
            .env_clear()
            .args(args)
            .status()
            .unwrap()
            .success());
    }

    /// rustup installed elsewhere (`CARGO_HOME`, `RUSTUP_HOME`) is found as in the home.
    #[test]
    fn cargo_and_toolchains_outside_the_home_are_mounted() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let (home, tree) = (root.join("home"), root.join("tree"));
        let rust = Rust {
            cargo: root.join("opt/cargo"),
            rustup: root.join("opt/rustup"),
        };
        for dir in [
            &home,
            &tree,
            &rust.cargo.join("bin"),
            &rust.rustup.join("toolchains"),
        ] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::copy("/usr/bin/true", rust.cargo.join("bin/cargo")).unwrap();
        let args: Vec<String> = mounts(&tree, &home, &rust, std::iter::empty())
            .into_iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let bound = |from: &Path, to: &str| {
            args.windows(3)
                .any(|w| w[0] == "--ro-bind" && w[1] == from.to_string_lossy() && w[2] == to)
        };
        assert!(
            bound(&rust.cargo.join("bin/cargo"), "/tools/cargo/cargo"),
            "{args:?}"
        );
        assert!(
            bound(&rust.rustup.join("toolchains"), "/tmp/rustup/toolchains"),
            "{args:?}"
        );
    }
}
