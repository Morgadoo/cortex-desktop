//! Puts a file in the place of another in one step.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

/// A file beside the one whose place it can take; removed if it does not.
/// A unique sibling avoids overwriting a real file that happens to have the
/// temporary extension.
pub(super) struct Beside {
    pub(super) tmp: PathBuf,
    pub(super) path: PathBuf,
}

impl Beside {
    fn of(path: &Path) -> Self {
        let name = format!(".rest-{:016x}.tmp", rand::random::<u64>());
        Self {
            tmp: path.with_file_name(name),
            path: path.to_owned(),
        }
    }

    /// With `force`, the disk has it when this returns.
    pub(super) fn write(path: &Path, data: &[u8], force: bool) -> io::Result<Self> {
        let new = Self::of(path);
        let mut options = std::fs::File::options();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut file = options.write(true).create_new(true).open(&new.tmp)?;
        file.write_all(data)?;
        if force {
            file.sync_all()?;
        }
        Ok(new)
    }

    /// The file at `path` under a second name, to put it back.
    pub(super) fn keep(path: &Path) -> io::Result<Self> {
        let old = Self::of(path);
        std::fs::hard_link(path, &old.tmp).or_else(|_| std::fs::copy(path, &old.tmp).map(drop))?;
        Ok(old)
    }

    pub(super) fn take_place(&self) -> io::Result<()> {
        std::fs::rename(&self.tmp, &self.path)
    }
}

impl Drop for Beside {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.tmp);
    }
}

/// Use the same atomic replacement for the mode marker.
pub(super) fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    Beside::write(path, data, false)?.take_place()
}
