//! The rules for a project's sources (R4.6, report 10 §6.2: the project's `fontes`): the folders,
//! libraries and links a project draws on. They are a list for people (no chat reads them), so
//! the rules only keep the list sound: an absolute folder, a library that exists, a web address
//! that a browser opens safely, short targets and no repeats.

use std::path::Path;

use crate::chat::store::{ProjectSource, ProjectSourceKind};

/// Sources a project keeps at most.
pub const MAX_SOURCES: usize = 100;
/// Characters of a target or a name at most.
const MAX_CHARS: usize = 2_000;

/// Why a project's sources were refused: one sentence for the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BadSources(String);

impl std::fmt::Display for BadSources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<BadSources> for String {
    fn from(bad: BadSources) -> Self {
        bad.0
    }
}

/// Checks `sources` before a project is saved; the sentence says what is wrong.
pub(crate) fn check(config_dir: &Path, sources: &[ProjectSource]) -> Result<(), BadSources> {
    let bad = |sentence: &str| Err(BadSources(sentence.to_string()));
    if sources.len() > MAX_SOURCES {
        return Err(BadSources(format!(
            "A project keeps at most {MAX_SOURCES} sources."
        )));
    }
    let mut seen = std::collections::HashSet::new();
    for source in sources {
        let target = source.target.trim();
        if target.is_empty()
            || target.chars().count() > MAX_CHARS
            || source.name.chars().count() > MAX_CHARS
        {
            return bad("A source needs a target of at most 2000 characters.");
        }
        match source.kind {
            ProjectSourceKind::Link if !web_address(target) => {
                return bad("A source link must be an http or https address.")
            }
            ProjectSourceKind::Folder if !Path::new(target).is_absolute() => {
                return bad("A source folder must be a full path.")
            }
            ProjectSourceKind::Library
                if crate::chat::libraries::load(config_dir, target).is_err() =>
            {
                return bad("That library does not exist.")
            }
            _ => {}
        }
        if !seen.insert((source.kind, target.to_string())) {
            return bad("That source is already in the project.");
        }
    }
    Ok(())
}

/// An `http` or `https` address with a host.
fn web_address(text: &str) -> bool {
    url::Url::parse(text)
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(kind: ProjectSourceKind, target: &str) -> ProjectSource {
        ProjectSource {
            kind,
            target: target.into(),
            name: String::new(),
            added: chrono::Utc::now(),
        }
    }

    #[test]
    fn project_sources_are_checked() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let folder = if cfg!(windows) {
            "C:\\work"
        } else {
            "/home/ana/work"
        };
        let library = crate::chat::libraries::create(d, "Laws", "").unwrap();
        let good = [
            source(ProjectSourceKind::Link, "https://dre.pt/x"),
            source(ProjectSourceKind::Folder, folder),
            source(ProjectSourceKind::Library, &library.id),
        ];
        assert_eq!(check(d, &good), Ok(()));
        for bad in [
            source(ProjectSourceKind::Link, "javascript:alert(1)"),
            source(ProjectSourceKind::Link, "file:///etc/passwd"),
            source(ProjectSourceKind::Link, "dre.pt"),
            source(ProjectSourceKind::Folder, "work/drafts"),
            source(ProjectSourceKind::Library, "no-such-library"),
            source(ProjectSourceKind::Link, " "),
            source(
                ProjectSourceKind::Link,
                &format!("https://x.pt/{}", "a".repeat(MAX_CHARS)),
            ),
        ] {
            assert!(
                check(d, std::slice::from_ref(&bad)).is_err(),
                "{bad:?} accepted"
            );
        }
        let twice = [good[0].clone(), good[0].clone()];
        assert!(check(d, &twice).is_err(), "a repeat is refused");
        let many = vec![good[0].clone(); MAX_SOURCES + 1];
        assert!(check(d, &many).is_err());
    }
}
