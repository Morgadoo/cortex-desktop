//! The programs a render is made of: where they are on this computer, and what of them the
//! sandbox must be shown besides the system's own folders.

use std::path::{Path, PathBuf};

use crate::chat::error::ChatError;

/// Folders every render sees read-only (`cortex_machines::task_shell`): a program in one needs
/// no mount.
const SYSTEM: [&str; 7] = [
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/opt",
    "/nix/store",
];
/// Homebrew's folder on Linux: its programs load libraries from all over it, and it holds nothing
/// but packages.
const LINUXBREW: &str = "/home/linuxbrew/.linuxbrew";

/// The program called `name` on the `PATH`.
pub(super) fn locate(config_dir: &Path, name: &str) -> Option<PathBuf> {
    // A test's own programs, in place of this computer's.
    #[cfg(test)]
    if let Some(bin) = Some(config_dir.join("test-bin")).filter(|d| d.is_dir()) {
        return Some(bin.join(name)).filter(|p| p.is_file());
    }
    let _ = config_dir;
    locate_on_path(name)
}

pub(super) fn locate_on_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .flat_map(|d| {
            [
                d.join(name),
                d.join(format!("{name}.exe")),
                d.join(format!("{name}.cmd")),
            ]
        })
        .find(|p| p.is_file())
}

/// Whether the sandbox already shows `path` (canonical).
fn in_system(path: &Path) -> bool {
    SYSTEM.iter().any(|dir| path.starts_with(dir))
}

/// What to show the sandbox so that the single program `file` (canonical) runs: nothing for the
/// system's, else the file.
pub(super) fn single(file: &Path) -> Option<PathBuf> {
    if in_system(file) {
        None
    } else if file.starts_with(LINUXBREW) {
        Some(LINUXBREW.into())
    } else {
        Some(file.to_path_buf())
    }
}

/// Node.js itself. The `node` on the `PATH` can be a version manager's launcher, which the
/// sandbox does not have, so it is asked which program it starts; from the root folder, where no
/// project's settings choose another.
pub(super) async fn node(config_dir: &Path) -> Result<PathBuf, ChatError> {
    let missing = || {
        ChatError::Invalid(
            "HyperFrames needs Node.js 22 or later (it brings npm): install it from nodejs.org, \
             then ask again."
                .into(),
        )
    };
    let found = locate(config_dir, "node").ok_or_else(missing)?;
    let asked = tokio::process::Command::new(&found)
        .args(["-p", "process.execPath"])
        .current_dir(if cfg!(windows) { "." } else { "/" })
        .stdin(std::process::Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(std::time::Duration::from_secs(20), asked)
        .await
        .map_err(|_| ChatError::Invalid("Node.js did not answer.".into()))?
        .map_err(|e| ChatError::Invalid(format!("Node.js could not start: {e}")))?;
    let program = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    if !out.status.success() || !program.is_file() {
        return Err(missing());
    }
    program.canonicalize().map_err(ChatError::internal)
}

/// ManimGX: the program, and the folders of its Python environment. `uv tool install` (and pipx)
/// gives it one of its own, so nothing else of the home folder has to be shown.
pub(super) fn manimgx(config_dir: &Path) -> Result<(PathBuf, Vec<PathBuf>), ChatError> {
    let found = locate(config_dir, "manimgx").ok_or_else(|| {
        ChatError::Invalid(
            "ManimGX is not installed: run `uv tool install manimgx` (Python 3.13+), then ask \
             again."
                .into(),
        )
    })?;
    let program = found.canonicalize().map_err(ChatError::internal)?;
    let folders = python_environment(&program)?;
    Ok((program, folders))
}

/// The folders `program`, a script of a Python environment, runs from: the environment, and the
/// Python it was made with, under each name its links use.
fn python_environment(program: &Path) -> Result<Vec<PathBuf>, ChatError> {
    if let Some(alone) = single(program) {
        let environment = program
            .parent()
            .and_then(Path::parent)
            .filter(|e| e.join("pyvenv.cfg").is_file());
        let Some(environment) = environment else {
            return if is_script(program) {
                Err(ChatError::Invalid(
                    "ManimGX must be in a Python environment of its own to run in the sandbox: \
                     install it with `uv tool install manimgx`, then ask again."
                        .into(),
                ))
            } else {
                Ok(vec![alone])
            };
        };
        let mut folders = vec![environment.to_path_buf()];
        folders.extend(base_pythons(environment));
        for folder in &folders {
            if too_broad(folder) {
                return Err(ChatError::Invalid(format!(
                    "ManimGX's Python is in {}, a folder with more than Python in it, so the \
                     sandbox cannot be given it. Install ManimGX with `uv tool install manimgx`.",
                    folder.display()
                )));
            }
        }
        return Ok(folders);
    }
    Ok(Vec::new())
}

/// Whether `program` starts with an interpreter line that names a Python.
fn is_script(program: &Path) -> bool {
    use std::io::Read;
    let mut start = [0u8; 256];
    let read = std::fs::File::open(program)
        .and_then(|mut f| f.read(&mut start))
        .unwrap_or(0);
    let first = String::from_utf8_lossy(&start[..read]);
    first.starts_with("#!") && first.lines().next().is_some_and(|l| l.contains("python"))
}

/// The Python installations behind an environment, outside the system's folders: the one its
/// `pyvenv.cfg` names and the one its `python` links to, as named and as they are on the disk.
fn base_pythons(environment: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let config = std::fs::read_to_string(environment.join("pyvenv.cfg")).unwrap_or_default();
    let home = config.lines().find_map(|l| {
        let (key, value) = l.split_once('=')?;
        (key.trim() == "home").then(|| PathBuf::from(value.trim()))
    });
    found.extend(
        home.as_deref()
            .and_then(Path::parent)
            .map(Path::to_path_buf),
    );
    let python = environment.join("bin").join("python");
    let installation = |p: PathBuf| Some(p.parent()?.parent()?.to_path_buf());
    found.extend(
        std::fs::read_link(&python)
            .ok()
            .filter(|p| p.is_absolute())
            .and_then(installation),
    );
    found.extend(python.canonicalize().ok().and_then(installation));
    let mut folders: Vec<PathBuf> = Vec::new();
    for folder in found {
        let on_disk = folder.canonicalize().unwrap_or_else(|_| folder.clone());
        for f in [folder, on_disk] {
            if !in_system(&f) && f.is_dir() && !folders.contains(&f) {
                folders.push(f);
            }
        }
    }
    folders
}

/// Whether showing `folder` would show the user's own files too: the home folder, one above it,
/// or `~/.local`, where other programs keep their data.
fn too_broad(folder: &Path) -> bool {
    let on_disk = folder.canonicalize().unwrap_or_else(|_| folder.into());
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return on_disk.parent().is_none();
    };
    let home = home.canonicalize().unwrap_or(home);
    home.starts_with(&on_disk) || on_disk == home.join(".local")
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// An environment as `uv tool install` makes it, with its Python elsewhere: both are shown,
    /// and nothing around them.
    #[test]
    fn a_python_environment_is_shown_with_the_python_behind_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let environment = root.join("tools/manimgx");
        let python = root.join("python/cpython-3.14.6");
        for d in [environment.join("bin"), python.join("bin")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(python.join("bin/python3.14"), "").unwrap();
        std::os::unix::fs::symlink(&python, root.join("python/cpython-3.14")).unwrap();
        std::os::unix::fs::symlink(
            root.join("python/cpython-3.14/bin/python3.14"),
            environment.join("bin/python"),
        )
        .unwrap();
        std::fs::write(
            environment.join("pyvenv.cfg"),
            format!("home = {}/bin\nuv = 0.11\n", python.display()),
        )
        .unwrap();
        let script = environment.join("bin/manimgx");
        std::fs::write(&script, "#!/x/python\n").unwrap();
        let mut folders = python_environment(&script).unwrap();
        folders.sort();
        assert_eq!(
            folders,
            [root.join("python/cpython-3.14"), python, environment]
        );
    }

    /// Installed among other programs (`pip install --user`), it would need the whole folder.
    #[test]
    fn a_python_program_without_its_own_environment_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let script = root.join("manimgx");
        std::fs::write(&script, "#!/usr/bin/python3\n").unwrap();
        let refused = python_environment(&script).unwrap_err().to_string();
        assert!(refused.contains("uv tool install"), "{refused}");
        // A program that is not a Python script is shown alone.
        std::fs::write(&script, "\u{7f}ELF").unwrap();
        assert_eq!(python_environment(&script).unwrap(), vec![script.clone()]);
    }

    #[test]
    fn the_home_folder_is_never_shown() {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap());
        assert!(too_broad(&home));
        assert!(too_broad(Path::new("/")));
        assert!(!too_broad(&home.join(".local/share/uv/tools/manimgx")));
        assert_eq!(single(Path::new("/usr/bin/node")), None);
        let own = home.join(".nvm/versions/node/v22/bin/node");
        assert_eq!(single(&own), Some(own.clone()));
    }
}
