//! The folders the person allowed, as an account's settings keep them: a list of paths for each
//! use, as every version of the app reads it, and for each path what is known of its place
//! ([`AllowedFolder`]).
//!
//! A path without a place was allowed by a version that kept only the path. It is resolved once,
//! when the settings are first read ([`AccountSettings::settle_folders`]).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::AccountSettings;
use crate::tools::allowed_folder::{follow, AllowedFolder, Mark, Refused};

/// What a folder was allowed for.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderUse {
    /// Every chat may read it (Settings → Privacy & permissions).
    EveryChat,
    /// Code chats may be started in it.
    Code,
}

/// The places of the folders in the two lists.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderPlaces {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    every_chat: Vec<AllowedFolder>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    code: Vec<AllowedFolder>,
}

impl FolderPlaces {
    pub fn is_empty(&self) -> bool {
        self.every_chat.is_empty() && self.code.is_empty()
    }
}

/// Whether a folder can be used, for the page.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum FolderState {
    On,
    /// Off until the person confirms it.
    Waiting,
    /// A link or another folder is in its place.
    Replaced,
    Missing,
}

/// A folder the person allowed, as Settings shows it: `path` is where it really is, and `chosen`
/// what the person chose, when that is another path. `ask`: they were not asked about it yet.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct FolderView {
    #[serde(rename = "use")]
    pub for_use: FolderUse,
    pub path: String,
    pub chosen: Option<String>,
    pub state: FolderState,
    pub ask: bool,
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// The path a place is listed by. One that waits keeps the path it was allowed as.
fn listed_as(place: &AllowedFolder) -> String {
    match (&place.chosen, place.waiting) {
        (Some(chosen), true) => text(chosen),
        _ => text(&place.path),
    }
}

/// The place of a folder that was allowed as `path` before places were kept: `None` while it is
/// not there. Where a link on the way could have been changed since, nothing says that it still
/// leads to the folder the person meant: it waits for them.
fn settled(path: &str) -> Option<AllowedFolder> {
    let chosen = PathBuf::from(path);
    let way = follow(&chosen).ok()?;
    Some(AllowedFolder {
        mark: Mark::of(&way.real),
        chosen: (way.real != chosen).then_some(chosen),
        path: way.real,
        waiting: way.changeable,
        asked: false,
    })
}

impl AccountSettings {
    fn lists(&mut self, for_use: FolderUse) -> (&mut Vec<String>, &mut Vec<AllowedFolder>) {
        match for_use {
            FolderUse::EveryChat => (
                &mut self.filesystem_allowed_roots,
                &mut self.folder_places.every_chat,
            ),
            FolderUse::Code => (&mut self.code_folders, &mut self.folder_places.code),
        }
    }

    /// Gives each folder that has none its place, and forgets the places of folders that are not
    /// listed. Whether anything changed.
    pub(super) fn settle_folders(&mut self) -> bool {
        let mut changed = false;
        for for_use in [FolderUse::EveryChat, FolderUse::Code] {
            let (list, places) = self.lists(for_use);
            let before = (list.clone(), places.clone());
            let mut kept: Vec<AllowedFolder> = Vec::new();
            for path in list.iter_mut() {
                let known = places.iter().find(|place| listed_as(place) == *path);
                let Some(place) = known.cloned().or_else(|| settled(path)) else {
                    continue;
                };
                *path = listed_as(&place);
                if !kept.iter().any(|other| other.path == place.path) {
                    kept.push(place);
                }
            }
            let mut seen = std::collections::HashSet::new();
            list.retain(|path| seen.insert(path.clone()));
            *places = kept;
            changed |= before != (list.clone(), places.clone());
        }
        changed
    }

    /// The folders allowed for `for_use`, the ones that are off included: who uses one checks it.
    pub fn folders(&self, for_use: FolderUse) -> Vec<AllowedFolder> {
        match for_use {
            FolderUse::EveryChat => &self.folder_places.every_chat,
            FolderUse::Code => &self.folder_places.code,
        }
        .clone()
    }

    /// Allows the folder at `place`, which the person just chose. It takes the place of one that
    /// is listed under the same path.
    pub fn allow_folder(&mut self, for_use: FolderUse, place: AllowedFolder) {
        let (list, places) = self.lists(for_use);
        let same = |other: &AllowedFolder| {
            other.path == place.path || (other.waiting && place.chosen == other.chosen)
        };
        let gone: Vec<String> = places.iter().filter(|p| same(p)).map(listed_as).collect();
        list.retain(|path| !gone.contains(path) && *path != text(&place.path));
        places.retain(|other| !same(other));
        list.push(listed_as(&place));
        places.push(place);
    }

    pub fn forget_folder(&mut self, for_use: FolderUse, path: &str) {
        let (list, places) = self.lists(for_use);
        let gone: Vec<String> = places
            .iter()
            .filter(|place| text(&place.path) == path)
            .map(listed_as)
            .chain([path.to_string()])
            .collect();
        list.retain(|path| !gone.contains(path));
        places.retain(|place| text(&place.path) != path);
    }

    /// The person's answer about a folder that waits, shown to them as `path`: that folder and no
    /// other is allowed, whatever the path it was allowed as leads to by now.
    pub fn confirm_folder(
        &mut self,
        for_use: FolderUse,
        path: &str,
        allow: bool,
    ) -> Result<(), String> {
        let (_, places) = self.lists(for_use);
        let place = places
            .iter_mut()
            .find(|place| place.waiting && text(&place.path) == path)
            .ok_or("This folder is not waiting for an answer.")?;
        if !allow {
            place.asked = true;
            return Ok(());
        }
        let confirmed = AllowedFolder {
            waiting: false,
            asked: false,
            ..place.clone()
        };
        confirmed.check().map_err(|why| format!("{path}: {why}"))?;
        self.allow_folder(for_use, confirmed);
        Ok(())
    }

    /// Every folder, for Settings.
    pub fn folder_views(&self) -> Vec<FolderView> {
        let view = |for_use, place: &AllowedFolder| FolderView {
            for_use,
            path: text(&place.path),
            chosen: place.chosen.as_deref().map(text),
            state: match place.check() {
                Ok(()) => FolderState::On,
                Err(Refused::Waiting) => FolderState::Waiting,
                Err(Refused::Replaced) => FolderState::Replaced,
                Err(Refused::Missing) => FolderState::Missing,
            },
            ask: place.waiting && !place.asked,
        };
        let mut views = Vec::new();
        for (for_use, list) in [
            (FolderUse::EveryChat, &self.filesystem_allowed_roots),
            (FolderUse::Code, &self.code_folders),
        ] {
            let places = self.folders(for_use);
            for path in list {
                match places.iter().find(|place| listed_as(place) == *path) {
                    Some(place) => views.push(view(for_use, place)),
                    // Allowed before places were kept, and not there since.
                    None => views.push(FolderView {
                        for_use,
                        path: path.clone(),
                        chosen: None,
                        state: FolderState::Missing,
                        ask: false,
                    }),
                }
            }
        }
        views
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    struct Disk {
        _dir: tempfile::TempDir,
        at: PathBuf,
    }

    impl Disk {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let at = dir.path().canonicalize().unwrap();
            for name in ["real", "other"] {
                std::fs::create_dir(at.join(name)).unwrap();
            }
            symlink(at.join("real"), at.join("link")).unwrap();
            Self { at, _dir: dir }
        }

        fn path(&self, name: &str) -> String {
            text(&self.at.join(name))
        }
    }

    fn before(every_chat: &[String], code: &[String]) -> AccountSettings {
        AccountSettings {
            filesystem_allowed_roots: every_chat.to_vec(),
            code_folders: code.to_vec(),
            ..AccountSettings::default()
        }
    }

    fn states(settings: &AccountSettings) -> Vec<(FolderUse, String, FolderState, bool)> {
        let views = settings.folder_views().into_iter();
        views.map(|v| (v.for_use, v.path, v.state, v.ask)).collect()
    }

    #[test]
    fn a_folder_from_before_is_resolved_once() {
        use FolderState::{Missing, On, Waiting};
        use FolderUse::{Code, EveryChat};
        let disk = Disk::new();
        let (real, link, gone) = (disk.path("real"), disk.path("link"), disk.path("gone"));
        let mut settings = before(&[link.clone(), gone.clone()], std::slice::from_ref(&real));
        assert!(settings.settle_folders());
        // No link on the way to one: it goes on. The other waits, with its real place shown.
        let expected = [
            (EveryChat, real.clone(), Waiting, true),
            (EveryChat, gone.clone(), Missing, false),
            (Code, real.clone(), On, false),
        ];
        assert_eq!(states(&settings), expected);
        assert_eq!(settings.folder_views()[0].chosen, Some(link.clone()));
        // What an older version of the app reads is as it was.
        assert_eq!(settings.filesystem_allowed_roots, [link.clone(), gone]);
        assert!(!settings.settle_folders());
        // It is not looked at again: the link can lead anywhere by now.
        std::fs::remove_file(&link).unwrap();
        symlink(disk.path("other"), &link).unwrap();
        let read = serde_json::to_string(&settings).unwrap();
        let mut settings: AccountSettings = serde_json::from_str(&read).unwrap();
        assert!(!settings.settle_folders());
        assert_eq!(states(&settings), expected);
        // The person's yes is for the folder they were shown.
        settings.confirm_folder(EveryChat, &real, true).unwrap();
        assert_eq!(states(&settings)[1], (EveryChat, real.clone(), On, false));
        assert!(settings.filesystem_allowed_roots.contains(&real));
        assert!(!settings.filesystem_allowed_roots.contains(&link));
        assert!(!settings.settle_folders());
        assert!(settings.confirm_folder(EveryChat, &real, true).is_err());
    }

    #[test]
    fn a_folder_the_person_leaves_off_is_asked_about_once() {
        let disk = Disk::new();
        let mut settings = before(&[], &[disk.path("link")]);
        settings.settle_folders();
        let real = disk.path("real");
        settings
            .confirm_folder(FolderUse::Code, &real, false)
            .unwrap();
        let off = [(FolderUse::Code, real.clone(), FolderState::Waiting, false)];
        assert_eq!(states(&settings), off);
        assert!(!settings.settle_folders());
        // Settings can still turn it on, unless something else is there by now.
        std::fs::rename(&real, disk.path("kept")).unwrap();
        symlink(disk.path("other"), &real).unwrap();
        assert!(settings
            .confirm_folder(FolderUse::Code, &real, true)
            .is_err());
        assert_eq!(states(&settings), off);
        std::fs::remove_file(&real).unwrap();
        std::fs::rename(disk.path("kept"), &real).unwrap();
        settings
            .confirm_folder(FolderUse::Code, &real, true)
            .unwrap();
        assert_eq!(states(&settings)[0].2, FolderState::On);
        settings.forget_folder(FolderUse::Code, &real);
        assert_eq!(settings, before(&[], &[]));
    }

    #[test]
    fn a_folder_chosen_again_takes_its_place_back() {
        let disk = Disk::new();
        let (real, link) = (disk.path("real"), disk.path("link"));
        let mut settings = before(&[], &[]);
        let choose = |path: &str| AllowedFolder::choose(Path::new(path)).unwrap();
        settings.allow_folder(FolderUse::Code, choose(&link));
        assert_eq!(settings.code_folders, std::slice::from_ref(&real));
        assert_eq!(settings.folder_views()[0].chosen, Some(link));
        std::fs::rename(&real, disk.path("kept")).unwrap();
        symlink(disk.path("other"), &real).unwrap();
        assert_eq!(states(&settings)[0].2, FolderState::Replaced);
        std::fs::remove_file(&real).unwrap();
        std::fs::create_dir(&real).unwrap();
        settings.allow_folder(FolderUse::Code, choose(&real));
        assert_eq!(settings.code_folders, std::slice::from_ref(&real));
        assert_eq!(states(&settings)[0].2, FolderState::On);
        // One folder inside another is a folder of its own.
        std::fs::create_dir(disk.at.join("real/inside")).unwrap();
        settings.allow_folder(FolderUse::Code, choose(&disk.path("real/inside")));
        assert_eq!(states(&settings).len(), 2);
        settings.forget_folder(FolderUse::Code, &real);
        assert_eq!(settings.code_folders, [disk.path("real/inside")]);
    }
}
