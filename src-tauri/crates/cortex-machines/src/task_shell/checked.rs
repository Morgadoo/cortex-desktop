//! That what is mounted for an isolated command is what the app looked at. Bubblewrap and Podman
//! find a folder by its path, and something else can have that path by then: so the first thing
//! that runs inside compares what is there with what was checked, and the command starts only when
//! it is the same.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The mounted places to compare, and what is said instead of running the command.
#[derive(Debug, Clone, Copy, Default)]
pub struct Checked<'a> {
    pub places: &'a [Place],
    pub otherwise: &'a str,
}

/// A mounted path, and the numbers of the folder or file that it has to be. They are the same
/// inside, as a mount does not change them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub path: PathBuf,
    pub device: u64,
    pub inode: u64,
    /// The number under which bubblewrap finds it open. `None`: it is mounted by its path.
    pub open: Option<i32>,
}

/// `sh -c COMPARE <otherwise> [<path> <numbers>]… -- <command>`. `stat` is the system's or the
/// image's, and the shell reads nothing from the folder.
const COMPARE: &str = r#"while [ "$1" != -- ]; do
if [ "$(stat -c %d:%i "$1")" != "$2" ]; then
echo "$0" >&2
exit 126
fi
shift 2
done
shift
exec "$@""#;

impl Checked<'_> {
    /// Bubblewrap's arguments that mount `path` at its own place: what is held open, when the app
    /// gives it that, whatever has the name by then.
    pub(super) fn mount(&self, write: bool, path: &Path) -> [OsString; 3] {
        let place = self.places.iter().find(|place| place.path == path);
        let open = place.and_then(|place| place.open);
        let flag = match (write, open.is_some()) {
            (true, true) => "--bind-fd",
            (true, false) => "--bind",
            (false, true) => "--ro-bind-fd",
            (false, false) => "--ro-bind",
        };
        let source = open.map_or_else(|| path.into(), |number| number.to_string().into());
        [flag.into(), source, path.into()]
    }

    /// What goes before the command's own words; nothing when there is nothing to compare.
    pub(super) fn before_the_command(&self) -> Vec<OsString> {
        if self.places.is_empty() {
            return Vec::new();
        }
        let mut words = Vec::from(["sh", "-c", COMPARE, self.otherwise].map(OsString::from));
        for place in self.places {
            words.push(place.path.clone().into());
            words.push(format!("{}:{}", place.device, place.inode).into());
        }
        words.push("--".into());
        words
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::fs::MetadataExt;
    use std::path::Path;
    use std::process::Command;

    use super::super::tests::{real_tree, unavailable};
    use super::super::*;
    use super::Place;

    fn place(path: &Path, of: &Path) -> Place {
        let meta = of.symlink_metadata().unwrap();
        Place {
            path: path.into(),
            device: meta.dev(),
            inode: meta.ino(),
            open: None,
        }
    }

    /// Runs it with `start`, which gives the program and its arguments for a spec.
    fn compares(tree: &Path, start: &dyn Fn(&TaskShell<'_>) -> Command) {
        let git = tree.join(".git");
        let args = ["a b".to_string(), "$HOME".to_string()];
        for (place_of_tree, place_of_git, same) in [
            (place(tree, tree), place(&git, &git), true),
            (
                place(tree, tree.parent().unwrap()),
                place(&git, &git),
                false,
            ),
            (place(tree, tree), place(&git, tree), false),
        ] {
            let places = [place_of_tree, place_of_git];
            let spec = TaskShell {
                worktree: tree,
                made_here: true,
                workdir: tree,
                network: true,
                program: Program::Argv("echo", &args),
                timeout_secs: 60,
                packages: None,
                checked: Checked {
                    places: &places,
                    otherwise: "not the same folder",
                },
            };
            let out = start(&spec).output().unwrap();
            let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
            let (code, out, err) = (out.status.code(), said(&out.stdout), said(&out.stderr));
            match same {
                true => assert_eq!((code, out.as_str()), (Some(0), "a b $HOME"), "{err}"),
                false => {
                    let expected = (Some(126), "", "not the same folder");
                    assert_eq!((code, out.as_str(), err.as_str()), expected);
                }
            }
        }
    }

    #[test]
    fn bubblewrap_starts_the_command_only_in_the_folder_that_was_checked() {
        let bwrap = crate::detect::find_on_path("bwrap").filter(|bwrap| {
            let try_it = ["--ro-bind", "/", "/", "--unshare-all", "true"];
            let ran = Command::new(bwrap).args(try_it).status();
            ran.is_ok_and(|status| status.success())
        });
        let Some((bwrap, (_keep, tree))) = bwrap.zip(real_tree()) else {
            unavailable(std::env::var("CORTEX_REQUIRE_BWRAP").ok().as_deref());
            return;
        };
        let cache = tempfile::tempdir().unwrap();
        compares(&tree, &|spec| {
            let system = system_mounts(&host_entry);
            let git = tree.join(".git");
            let mut command = Command::new(&bwrap);
            command
                .args(bwrap_args(spec, Some(&git), cache.path(), system))
                .env_clear()
                .envs(environment(&tree));
            command
        });
    }

    #[test]
    fn podman_starts_the_command_only_in_the_folder_that_was_checked() {
        let Some((prefix, (_keep, tree))) = tests::podman_here().zip(real_tree()) else {
            return;
        };
        let env = tree.join(".env-file-for-test");
        std::fs::write(&env, "").unwrap();
        let cache = tempfile::tempdir_in(tree.parent().unwrap()).unwrap();
        compares(&tree, &|spec| {
            let name = format!("cortex-task-checked-{}", std::process::id());
            let git = tree.join(".git");
            let mut command = Command::new(&prefix[0]);
            command.args(&prefix[1..]).args(podman_args(
                spec,
                Some(&git),
                cache.path(),
                DEFAULT_IMAGE,
                &name,
                &env,
            ));
            command
        });
    }
}
