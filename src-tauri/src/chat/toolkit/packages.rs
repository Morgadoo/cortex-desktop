//! The code packages that each repository of Código uses, compared on this computer with the list
//! of reports (V1.8 `package-watch`, `openspec/changes/trusted-packages/design.md`).
//!
//! [`report`] reads the lockfiles where they are and connects to nothing. What it cannot read, or
//! cannot compare, it says: no report and "not known" are never the same.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use cortex_packages::list::{Doubt, Finding, List, ListInfo, NoList};
use cortex_packages::lockfile::{self, Gap, Members, Package, PackageOrigin, Unread};
use cortex_packages::manifest::Manifest;
use cortex_packages::Ecosystem;
use serde::Serialize;

use crate::chat::code::{list_repos, repo_project};
use crate::chat::store;
use crate::support::folder::Folder;

#[cfg(target_os = "linux")]
mod authority;
#[cfg(target_os = "linux")]
mod choice;
mod committed;
#[cfg(target_os = "linux")]
mod fetch;
mod find;
mod kept;
#[cfg(target_os = "linux")]
mod names;
#[cfg(target_os = "linux")]
mod question;
#[cfg(target_os = "linux")]
mod serve;
#[cfg(target_os = "linux")]
mod socket;
/// Commands are isolated on Linux only: elsewhere there is no store to give them.
#[cfg(not(target_os = "linux"))]
mod socket {
    use std::path::Path;

    pub(crate) enum Shop {}
    pub(crate) use {Shop as Way, Shop as Words};

    impl Shop {
        pub(crate) fn way(&self, _folder: &Path, _project: String) -> (Option<Self>, Self) {
            match *self {}
        }

        pub(crate) fn is_on(&self) -> bool {
            match *self {}
        }

        pub(crate) fn folder(&self) -> &Path {
            match *self {}
        }

        pub(crate) async fn told(&self, _failed: Option<String>) -> Vec<String> {
            match *self {}
        }
    }
}
#[cfg(all(test, target_os = "linux"))]
pub(crate) mod stand_in;
#[cfg(test)]
mod tests;
#[cfg(target_os = "linux")]
mod trial;

use find::{Found, Is};
pub(crate) use socket::{Shop, Way, Words};

/// The store that this app gives its isolated commands: none, until the rules of V1.10 are in. A
/// developer can try it in a debug build ([`trial`]).
pub(crate) fn shop() -> Option<Arc<Shop>> {
    #[cfg(target_os = "linux")]
    {
        // One for the whole app: its certificate is made when it starts.
        static SHOP: std::sync::OnceLock<Option<Arc<Shop>>> = std::sync::OnceLock::new();
        let helper = trial::helper()?;
        let start = || match start(helper) {
            Ok(shop) => Some(shop),
            Err(why) => {
                log::warn!("the package store was not started: {why}");
                None
            }
        };
        SHOP.get_or_init(start).clone()
    }
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(target_os = "linux")]
fn start(relay: std::path::PathBuf) -> Result<Arc<Shop>, crate::chat::error::ChatError> {
    use crate::chat::error::ChatError;
    let none = |what: &str| ChatError::Invalid(format!("there is no {what}"));
    let config_dir = crate::reporting::early_config_dir().ok_or_else(|| none("data folder"))?;
    let cache = dirs::cache_dir().ok_or_else(|| none("cache folder"))?;
    let cache = cache.join(crate::settings::APP_ID).join("packages");
    let list = newest_list(&config_dir, None).map_err(|_| none("list of reports"))?;
    let files = cortex_packages::files::Files::new(cache);
    Ok(Arc::new(Shop {
        store: serve::Store::new(files, list, Box::new(fetch::Registries::new()?)),
        authority: authority::Authority::new(Utc::now())?,
        relay,
        runtime: dirs::runtime_dir().ok_or_else(|| none("runtime folder"))?,
        unreached: Arc::default(),
        config_dir,
    }))
}

/// Different packages kept for one repository, and reports for all.
const MOST_PACKAGES: usize = 100_000;
/// Bytes that the lockfiles of all repositories may leave in memory, about.
const MOST_KEPT: usize = 256 << 20;
/// The bytes and the reports that there is still room for.
struct Room(usize, usize);

/// What is known of the packages of every repository.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct PackagesReport {
    pub list: ListState,
    /// In the order the repositories were added.
    pub repositories: Vec<RepositoryPackages>,
}

/// The list the packages were compared with.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ListState {
    /// `days`: whole days since its date.
    Ready { info: ListInfo, days: u32 },
    /// Nothing was compared.
    Missing { reason: NoList },
}

/// One repository of Código.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RepositoryPackages {
    pub repo_id: String,
    pub name: String,
    /// The project it belongs to, when it has one.
    pub project_id: Option<String>,
    pub standing: Standing,
    /// By language and name; each version once.
    pub packages: Vec<UsedPackage>,
    pub not_known: Vec<NotKnown>,
}

/// The one thing to say of a repository. What each package has is in `packages`, and with
/// `Reported` there can also be something not known.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Standing {
    /// Something is reported against a version it uses.
    Reported,
    /// Nothing is, among what is known, and not all is.
    NotKnown,
    /// All its packages were compared and nothing is reported. The list can still be old.
    NothingReported,
    /// It has no file of JavaScript, Python or Rust packages. Other languages are not looked for.
    NoPackages,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct UsedPackage {
    pub package: Package,
    /// The files that name it, from the repository's folder.
    pub files: Vec<String>,
    /// What is reported against it, the most serious first.
    pub findings: Vec<Finding>,
    /// Why it is not known whether something (else) is.
    pub doubts: Vec<Doubt>,
    /// The version that corrects every finding and has nothing reported itself.
    pub corrected_by: Option<String>,
}

/// Something of a repository that is not known.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct NotKnown {
    /// The file it is about, from the repository's folder; empty for the repository.
    pub file: String,
    pub why: WhyNotKnown,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum WhyNotKnown {
    /// The lockfile was not understood.
    Unread {
        reason: Unread,
    },
    /// The file was read and leaves something out.
    LeftOut {
        gap: Gap,
    },
    /// The file asks for packages and no lockfile has their versions.
    NoLockfile {
        ecosystem: Ecosystem,
    },
    /// A file of a tool whose files are not read.
    OtherTool {
        ecosystem: Ecosystem,
    },
    /// The file is a link, which is not followed.
    IsLink,
    CannotOpen,
    /// The repository's folder is not where it was, or a link took its place.
    FolderGone,
    /// It is larger, or deeper, than is looked at, or a folder in it cannot be read.
    NotAllSearched,
}

/// Reads the lockfiles of every repository and compares their packages with the newest list: the
/// one kept in the data folder, or `included`, which came with the app. It reads many files, so
/// it is not for the thread of the window.
pub(in crate::chat) fn report(
    config_dir: &Path,
    included: Option<&Path>,
    now: DateTime<Utc>,
) -> PackagesReport {
    let list = newest_list(config_dir, included);
    let projects = store::load_projects(config_dir);
    let mut room = Room(MOST_KEPT, MOST_PACKAGES);
    let repositories = list_repos(config_dir).into_iter().map(|repo| {
        let (packages, not_known) = look(Path::new(&repo.path), list.as_ref().ok(), &mut room);
        RepositoryPackages {
            standing: standing(list.is_ok(), &packages, &not_known),
            project_id: repo_project(&projects, &repo),
            repo_id: repo.id,
            name: repo.name,
            packages,
            not_known,
        }
    });
    PackagesReport {
        repositories: repositories.collect(),
        list: match &list {
            Ok(list) => ListState::Ready {
                info: list.info().clone(),
                // A clock that is behind makes the list new, not older than it is.
                days: u32::try_from((now - list.info().date).num_days()).unwrap_or(0),
            },
            Err(reason) => ListState::Missing { reason: *reason },
        },
    }
}

fn newest_list(config_dir: &Path, included: Option<&Path>) -> Result<List, NoList> {
    let read = |bytes: std::io::Result<Option<Vec<u8>>>| match bytes {
        Ok(Some(bytes)) => List::read(&bytes),
        Ok(None) => Err(NoList::Missing),
        Err(e) => {
            log::warn!("a list of package reports was not read: {e}");
            Err(NoList::Damaged)
        }
    };
    let kept = read(kept::list(config_dir));
    let included = read(included.map(std::fs::read).transpose());
    match (kept, included) {
        (Ok(a), Ok(b)) if a.info().date < b.info().date => Ok(b),
        (Ok(list), _) | (_, Ok(list)) => Ok(list),
        (Err(NoList::Missing), Err(why)) | (Err(why), _) => Err(why),
    }
}

fn standing(compared: bool, packages: &[UsedPackage], not_known: &[NotKnown]) -> Standing {
    if packages.iter().any(|p| !p.findings.is_empty()) {
        Standing::Reported
    } else if !not_known.is_empty() || packages.iter().any(|p| !p.doubts.is_empty()) {
        Standing::NotKnown
    } else if packages.is_empty() {
        Standing::NoPackages
    } else if !compared {
        Standing::NotKnown
    } else {
        Standing::NothingReported
    }
}

/// A lockfile that was found: what is in it besides its folder, or nothing when it was not read.
struct Lock {
    ecosystem: Ecosystem,
    folder: String,
    members: Option<Members>,
}

/// The packages of the repository at `path`, compared with `list`, and what is not known of it.
fn look(path: &Path, list: Option<&List>, room: &mut Room) -> (Vec<UsedPackage>, Vec<NotKnown>) {
    let about = |file: &str, why| NotKnown {
        file: file.to_owned(),
        why,
    };
    let Ok(folder) = Folder::open(path) else {
        return (Vec::new(), vec![about("", WhyNotKnown::FolderGone)]);
    };
    let (files, mut whole) = find::find(&folder);
    let mut not_known = Vec::new();
    let mut used = Used::default();
    let mut locks = Vec::new();
    for file in &files {
        let Is::Lockfile(kind) = file.is else {
            continue;
        };
        let contents = open(&folder, file).and_then(|bytes| {
            let contents = lockfile::read(kind, &bytes);
            let contents = contents.map_err(|reason| WhyNotKnown::Unread { reason })?;
            let members = match &contents.members {
                Members::Folders(all) | Members::Names(all) => all.len(),
                Members::NotSaid => 0,
            };
            // Each package, and each thing left out, is kept with the name of the file.
            let named = contents.packages.len() + contents.gaps.len() + members;
            let kept = 2 * bytes.len() + named * (file.shown.len() + 400);
            let left = room.0.checked_sub(kept);
            room.0 = left.ok_or(WhyNotKnown::NotAllSearched)?;
            Ok(contents)
        });
        locks.push(Lock {
            ecosystem: kind.ecosystem(),
            folder: file.folder.clone(),
            members: contents.as_ref().ok().map(|c| c.members.clone()),
        });
        match contents {
            Err(why) => not_known.push(about(&file.shown, why)),
            Ok(contents) => {
                for mut package in contents.packages {
                    package.checksums = Vec::new();
                    whole &= used.add(package, &file.shown);
                }
                let gaps = contents.gaps.into_iter();
                let gaps = gaps.filter(|gap| !is_read_too(gap, file, &files));
                not_known.extend(gaps.map(|gap| about(&file.shown, WhyNotKnown::LeftOut { gap })));
            }
        }
    }
    not_known.extend(without_versions(&folder, &files, &locks));
    not_known.sort_by(|a, b| a.file.cmp(&b.file));
    let (different, packages) = (used.0.len(), used.compared(list, room));
    if !whole || packages.len() < different {
        not_known.push(about("", WhyNotKnown::NotAllSearched));
    }
    (packages, not_known)
}

fn open(folder: &Folder, file: &Found) -> Result<Vec<u8>, WhyNotKnown> {
    if file.is_link {
        return Err(WhyNotKnown::IsLink);
    }
    find::read(folder, file).map_err(|e| {
        log::warn!("a file of packages was not read: {}", e.kind());
        WhyNotKnown::CannotOpen
    })
}

/// Whether the other file that `file` sends to is one of those read.
fn is_read_too(gap: &Gap, file: &Found, files: &[Found]) -> bool {
    let Gap::OtherFile { name } = gap else {
        return false;
    };
    let name = name.strip_prefix("./").unwrap_or(name);
    let shown = match file.folder.as_str() {
        "" => name.to_owned(),
        folder => format!("{folder}/{name}"),
    };
    files
        .iter()
        .any(|f| f.shown == shown && matches!(f.is, Is::Lockfile(_)))
}

/// The files that ask for packages whose versions no lockfile has.
fn without_versions(folder: &Folder, files: &[Found], locks: &[Lock]) -> Vec<NotKnown> {
    let mut manifests = BTreeMap::new();
    for file in files {
        if let Is::Manifest(kind) = file.is {
            let manifest = match open(folder, file) {
                Ok(bytes) => Manifest::read(kind, &bytes),
                Err(_) => Manifest::unread(),
            };
            manifests.insert((kind.ecosystem(), file.folder.as_str()), manifest);
        }
    }
    let mut found = Vec::new();
    for file in files {
        let ecosystem = file.is.ecosystem();
        let mut same = locks.iter().filter(|lock| lock.ecosystem == ecosystem);
        let why = match file.is {
            Is::Lockfile(_) => continue,
            Is::Other(_) if same.any(|lock| lock.folder == file.folder) => continue,
            Is::Other(_) => WhyNotKnown::OtherTool { ecosystem },
            Is::Manifest(_) => {
                let manifest = &manifests[&(ecosystem, file.folder.as_str())];
                let has = same.any(|lock| {
                    let Some(below) = below(&lock.folder, &file.folder) else {
                        return false;
                    };
                    let beside = manifests.get(&(ecosystem, lock.folder.as_str()));
                    // Of one that was not read, that is already said.
                    let members = lock.members.as_ref();
                    members.is_none_or(|members| manifest.is_in(below, members, beside))
                });
                match manifest.over {
                    Some(reason) => WhyNotKnown::Unread { reason },
                    None if has || !manifest.asks => continue,
                    None => WhyNotKnown::NoLockfile { ecosystem },
                }
            }
        };
        found.push(NotKnown {
            file: file.shown.clone(),
            why,
        });
    }
    found
}

/// `folder` as seen from `above`, when it is that one or in it.
fn below<'a>(above: &str, folder: &'a str) -> Option<&'a str> {
    match above {
        "" => Some(folder),
        above => {
            let rest = folder.strip_prefix(above)?;
            match rest {
                "" => Some(""),
                rest => rest.strip_prefix('/'),
            }
        }
    }
}

type Key = (Ecosystem, String, Option<String>, PackageOrigin);

/// The packages of all the lockfiles of a repository, each with the files that name it.
#[derive(Default)]
struct Used(BTreeMap<Key, (Package, Vec<String>)>);

impl Used {
    /// False when there is no more room.
    fn add(&mut self, package: Package, file: &str) -> bool {
        let name = package.ecosystem.normal(&package.name).unwrap_or_default();
        let key = (
            package.ecosystem,
            name,
            package.version.clone(),
            package.origin,
        );
        if let Some((known, files)) = self.0.get_mut(&key) {
            known.chosen = lockfile::chosen_in_either(known.chosen, package.chosen);
            files.push(file.to_owned());
        } else if self.0.len() < MOST_PACKAGES {
            self.0.insert(key, (package, vec![file.to_owned()]));
        } else {
            return false;
        }
        true
    }

    fn compared(self, list: Option<&List>, room: &mut Room) -> Vec<UsedPackage> {
        let mut reports = list.map(List::comparing);
        let compare = |(package, files): (Package, Vec<String>)| {
            let compared = reports.as_mut().map(|of| of(&package)).unwrap_or_default();
            let reports = compared.findings.len() + compared.doubts.len();
            room.1 = room.1.checked_sub(reports)?;
            Some(UsedPackage {
                package,
                files,
                findings: compared.findings,
                doubts: compared.doubts,
                corrected_by: compared.corrected_by,
            })
        };
        self.0.into_values().map_while(compare).collect()
    }
}
