//! Puts a file in the place of another in one step.

use std::io::{self, Write as _};
use std::path::Path;

/// A unique sibling avoids overwriting a real file that happens to have the
/// temporary extension. Use the same atomic replacement for the mode marker.
pub(super) fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    replace_when(path, data, |_| Ok(()))
}

/// The same, unless `ready` fails for the new file (its path) just before it takes the place.
pub(super) fn replace_when(
    path: &Path,
    data: &[u8],
    ready: impl FnOnce(&Path) -> io::Result<()>,
) -> io::Result<()> {
    let tmp = path.with_file_name(format!(".rest-{:016x}.tmp", rand::random::<u64>()));
    let mut options = std::fs::File::options();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.write(true).create_new(true).open(&tmp)?;
    let result = file.write_all(data).and_then(|()| ready(&tmp));
    drop(file);
    result
        .and_then(|()| std::fs::rename(&tmp, path))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
}
