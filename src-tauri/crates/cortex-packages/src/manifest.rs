//! The files where a project says what it asks for (`package.json`, `pyproject.toml`,
//! `Cargo.toml`). They hold no exact versions, so one that no lockfile goes with means that the
//! project's versions are not known.

use crate::lockfile::{Members, Unread};
use crate::name::Ecosystem;
use crate::tree::{self, Node};

/// The largest manifest read. The largest found in public projects has 1.1 MB.
pub const LARGEST: usize = 4 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManifestKind {
    Npm,
    Python,
    Cargo,
}

/// What matters of a manifest here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    /// Whether it asks for any package. One that cannot be read counts as asking.
    pub asks: bool,
    name: Option<String>,
    /// Whether it says that other folders belong to it (`workspaces` of `package.json`).
    has_members: bool,
    /// The limit that stopped the reading, if one did.
    pub over: Option<Unread>,
}

impl ManifestKind {
    /// Which one a file called `name` is.
    pub fn of(name: &str) -> Option<Self> {
        Some(match name {
            "package.json" => Self::Npm,
            "pyproject.toml" => Self::Python,
            "Cargo.toml" => Self::Cargo,
            _ => return None,
        })
    }

    pub fn ecosystem(self) -> Ecosystem {
        match self {
            Self::Npm => Ecosystem::Npm,
            Self::Python => Ecosystem::PyPi,
            Self::Cargo => Ecosystem::CratesIo,
        }
    }
}

impl Manifest {
    /// One that cannot be read: as far as is known, it asks for something.
    pub fn unread() -> Self {
        Self {
            asks: true,
            name: None,
            has_members: false,
            over: None,
        }
    }

    pub fn read(kind: ManifestKind, bytes: &[u8]) -> Self {
        let text = std::str::from_utf8(bytes).map_err(|_| Unread::Damaged);
        let file = text.and_then(|text| match kind {
            _ if text.len() > LARGEST => Err(Unread::TooLarge),
            ManifestKind::Npm => tree::json(text.trim_start_matches('\u{feff}')),
            ManifestKind::Python | ManifestKind::Cargo => tree::toml(text),
        });
        let file = match file {
            Ok(file) => file,
            Err(why) => {
                let over =
                    Some(why).filter(|why| matches!(why, Unread::TooLarge | Unread::TooMany));
                return Self {
                    over,
                    ..Self::unread()
                };
            }
        };
        let (asks, name) = match kind {
            ManifestKind::Npm => (npm(&file), None),
            ManifestKind::Python => (python(&file), None),
            ManifestKind::Cargo => (
                cargo(&file),
                file.get("package").and_then(|p| p.text("name")),
            ),
        };
        // Only one that a package can have is kept.
        let name = name.filter(|name| kind.ecosystem().normal(name).is_some());
        Self {
            asks,
            name: name.map(str::to_owned),
            has_members: file.get("workspaces").is_some(),
            over: None,
        }
    }

    /// Whether a lockfile has what it asks for. `folder` is where the manifest is, from the
    /// lockfile's folder and with `/`, empty for the same one; `beside` is the manifest that is
    /// with the lockfile. In doubt it has not: that is said, and a wrong yes would not be.
    pub fn is_in(&self, folder: &str, members: &Members, beside: Option<&Self>) -> bool {
        match members {
            _ if folder.is_empty() => true,
            Members::NotSaid => beside.is_some_and(|manifest| manifest.has_members),
            Members::Folders(folders) => folders.iter().any(|f| f == folder),
            Members::Names(names) => self.name.as_ref().is_some_and(|name| names.contains(name)),
        }
    }
}

fn holds_any(node: Option<&Node>) -> bool {
    match node {
        Some(Node::List(items)) => !items.is_empty(),
        Some(map) => map.entries().next().is_some(),
        None => false,
    }
}

fn npm(file: &Node) -> bool {
    ["dependencies", "devDependencies", "optionalDependencies"]
        .iter()
        .any(|key| holds_any(file.get(key)))
}

fn python(file: &Node) -> bool {
    let project = file.get("project");
    let of_project = ["dependencies", "optional-dependencies"];
    let poetry = file.get("tool").and_then(|tool| tool.get("poetry"));
    let of_poetry = ["dev-dependencies", "group"];
    // Poetry writes the version of Python among them.
    let mut asked = poetry.into_iter().flat_map(|p| p.names("dependencies"));
    holds_any(file.get("dependency-groups"))
        || of_project
            .iter()
            .any(|key| holds_any(project.and_then(|p| p.get(key))))
        || of_poetry
            .iter()
            .any(|key| holds_any(poetry.and_then(|p| p.get(key))))
        || asked.any(|name| name != "python")
}

fn cargo(file: &Node) -> bool {
    let keys = ["dependencies", "dev-dependencies", "build-dependencies"];
    let any = |node: &Node| keys.iter().any(|key| holds_any(node.get(key)));
    let targets = file.get("target").into_iter();
    any(file)
        || targets
            .flat_map(|t| t.entries())
            .any(|(_, target)| any(target))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(kind: ManifestKind, text: &str) -> bool {
        Manifest::read(kind, text.as_bytes()).asks
    }

    #[test]
    fn a_manifest_that_asks_for_nothing_needs_no_lockfile() {
        use ManifestKind::{Cargo, Npm, Python};
        for (kind, text) in [
            (Npm, r#"{"type": "module", "dependencies": {}}"#),
            (Python, "[tool.ruff]\nline-length = 100\n"),
            (Python, "[tool.poetry.dependencies]\npython = \"^3.12\"\n"),
            (Cargo, "[package]\nname = \"a\"\n[dependencies]\n"),
        ] {
            assert!(!asks(kind, text), "{text}");
        }
        for (kind, text) in [
            (Npm, r#"{"devDependencies": {"left": "1"}}"#),
            (Python, "[project]\ndependencies = [\"left\"]\n"),
            (Python, "[dependency-groups]\ndev = [\"left\"]\n"),
            (Python, "[tool.poetry.dependencies]\nleft = \"1\"\n"),
            (Cargo, "[target.'cfg(unix)'.dependencies]\nleft = \"1\"\n"),
            (Cargo, "[dependencies"),
            (Npm, ""),
        ] {
            assert!(asks(kind, text), "{text}");
        }
    }

    #[test]
    fn a_lockfile_above_counts_only_when_it_has_the_folder() {
        let manifest = Manifest::read(ManifestKind::Cargo, b"[package]\nname = \"cart\"\n");
        let folders = Members::Folders(vec!["packages/cart".into()]);
        let is_in = |folder, members: &Members| manifest.is_in(folder, members, None);
        assert!(is_in("packages/cart", &folders));
        assert!(!is_in("examples/demo", &folders));
        assert!(is_in("", &folders));
        assert!(is_in("a", &Members::Names(vec!["cart".into()])));
        assert!(!is_in("a", &Members::Names(vec!["shop".into()])));
        assert!(!is_in("a", &Members::NotSaid));
        let root = Manifest::read(ManifestKind::Npm, br#"{"workspaces": ["*"]}"#);
        assert!(manifest.is_in("a", &Members::NotSaid, Some(&root)));
        let long = format!("[package]\nname = \"{}\"\n", "a".repeat(300));
        assert_eq!(
            Manifest::read(ManifestKind::Cargo, long.as_bytes()).name,
            None
        );
        let unread = Manifest::read(ManifestKind::Cargo, b"[package");
        assert!(!unread.is_in("a", &Members::Names(vec!["cart".into()]), None));
    }
}
