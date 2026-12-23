//! What the tests of this crate and of the app share.

use std::path::Path;

/// Writes the program `text` at `path`, ready to run.
///
/// Another process writes it, never this one: a program that another test starts at that moment
/// inherits every file this process has open, and Linux refuses to run a file that anybody still
/// has open for writing ("Text file busy").
#[cfg(unix)]
pub fn program(path: &Path, text: &str) {
    use std::io::Write as _;
    use std::process::{Command, Stdio};
    let mut writer = Command::new("/bin/sh")
        .args(["-c", "cat > \"$0\" && chmod 755 \"$0\""])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = writer.stdin.take().unwrap();
    stdin.write_all(text.as_bytes()).unwrap();
    drop(stdin);
    assert!(writer.wait().unwrap().success(), "{}", path.display());
}

#[cfg(not(unix))]
pub fn program(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}
