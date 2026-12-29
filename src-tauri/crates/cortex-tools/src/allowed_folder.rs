//! Where a folder that the person allowed really is, and whether it still is that folder.
//!
//! A folder is allowed at its real place: the links on the way are followed once, when the person
//! chooses it. From then on that place is what is opened, checked and mounted. When a link or
//! another folder is there instead, the folder is refused until the person chooses it again:
//! what they allowed is not what the name leads to any more.

use std::collections::VecDeque;
use std::fs::Metadata;
use std::io;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Links followed on one way, as the system limits them.
const MOST_LINKS: usize = 40;

/// A folder the person allowed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedFolder {
    /// Where it really is, without a link on the way.
    pub path: PathBuf,
    /// What the person chose or typed, when that is another path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chosen: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mark: Option<Mark>,
    /// Off until the person says that this is the folder they meant.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub waiting: bool,
    /// They were asked, and it stays off until they change it in Settings.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
}

/// What tells a folder from another one that gets its name later. The device is left out: Btrfs
/// and others number it anew at every start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    inode: u64,
    /// When it was made, in nanoseconds: a number alone is used again once its folder is gone.
    born: u64,
}

/// Why an allowed folder cannot be used now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("The folder is not there.")]
    Missing,
    #[error("This is no longer the folder that was allowed: a link or another folder is in its place. To use it, choose the folder again.")]
    Replaced,
    #[error("This folder is off until it is confirmed in Settings → Privacy & permissions.")]
    Waiting,
}

/// Where a path leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Way {
    /// Its real place.
    pub real: PathBuf,
    /// A link on the way could have been changed by a program of the person's: it is not one of
    /// the system's own, as `/home` is on some systems.
    pub changeable: bool,
}

/// Follows the links of `path`, which must be absolute.
pub fn follow(path: &Path) -> io::Result<Way> {
    #[cfg(unix)]
    {
        if !path.is_absolute() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let parts = |path: &Path| -> Vec<PathBuf> {
            path.components()
                .map(|c| PathBuf::from(c.as_os_str()))
                .collect()
        };
        let mut way = Way {
            real: PathBuf::from("/"),
            changeable: false,
        };
        let (mut left, mut links) = (VecDeque::from(parts(path)), 0);
        while let Some(part) = left.pop_front() {
            match part.components().next() {
                None | Some(Component::CurDir | Component::Prefix(_)) => {}
                Some(Component::RootDir) => way.real = PathBuf::from("/"),
                Some(Component::ParentDir) => {
                    way.real.pop();
                }
                Some(Component::Normal(name)) => {
                    let next = way.real.join(name);
                    let meta = next.symlink_metadata()?;
                    if !meta.file_type().is_symlink() {
                        way.real = next;
                        continue;
                    }
                    links += 1;
                    if links > MOST_LINKS {
                        return Err(io::Error::other("too many links"));
                    }
                    way.changeable |= !of_the_system(&meta, &way.real);
                    for part in parts(&std::fs::read_link(&next)?).into_iter().rev() {
                        left.push_front(part);
                    }
                }
            }
        }
        Ok(way)
    }
    #[cfg(not(unix))]
    Ok(Way {
        real: path.canonicalize()?,
        changeable: false,
    })
}

/// Whether only the system's administrator can change a link in the folder `parent`.
#[cfg(unix)]
fn of_the_system(link: &Metadata, parent: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    link.uid() != rustix::process::geteuid().as_raw()
        && rustix::fs::access(parent, rustix::fs::Access::WRITE_OK).is_err()
}

/// Kept for a folder's whole life by these file systems. Others give numbers as they go (a USB
/// stick's FAT, a network folder), and there only a link in the folder's place is noticed.
#[cfg(target_os = "linux")]
fn keeps_numbers(path: &Path) -> bool {
    const LASTING: &[u32] = &[
        0xef53,      // ext2, ext3, ext4
        0x9123_683e, // Btrfs
        0x5846_5342, // XFS
        0xf2f5_2010, // F2FS
        0x2fc1_2fc1, // ZFS
        0xca45_1a4e, // bcachefs
        0x0102_1994, // tmpfs
    ];
    rustix::fs::statfs(path).is_ok_and(|fs| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let kind = fs.f_type as u32;
        LASTING.contains(&kind)
    })
}

impl Mark {
    /// The mark of the folder at `path`, where folders keep one.
    pub fn of(path: &Path) -> Option<Self> {
        #[cfg(target_os = "linux")]
        if keeps_numbers(path) {
            return Self::from(&path.symlink_metadata().ok()?);
        }
        let _ = path;
        None
    }

    #[cfg(unix)]
    fn from(meta: &Metadata) -> Option<Self> {
        use std::os::unix::fs::MetadataExt;
        let born = meta.created().ok()?;
        let born = born.duration_since(std::time::UNIX_EPOCH).ok()?;
        Some(Self {
            inode: meta.ino(),
            born: u64::try_from(born.as_nanos()).ok()?,
        })
    }

    /// One that no folder has.
    fn of_none() -> Self {
        Self { inode: 0, born: 0 }
    }

    /// Whether `meta` is of the folder this is the mark of.
    fn is_of(&self, meta: &Metadata) -> bool {
        #[cfg(unix)]
        return Self::from(meta).as_ref() == Some(self);
        #[cfg(not(unix))]
        {
            let _ = meta;
            *self != Self::of_none()
        }
    }
}

/// A real place that is taken as it is now, as the folders of a run without a window are.
impl From<PathBuf> for AllowedFolder {
    fn from(path: PathBuf) -> Self {
        Self {
            path,
            ..Self::default()
        }
    }
}

impl From<&Path> for AllowedFolder {
    fn from(path: &Path) -> Self {
        path.to_path_buf().into()
    }
}

impl AllowedFolder {
    /// The folder that `chosen` leads to now, for a person who chooses it.
    pub fn choose(chosen: &Path) -> io::Result<Self> {
        let real = follow(chosen)?.real;
        Ok(Self {
            mark: Mark::of(&real),
            chosen: (real != chosen).then(|| chosen.to_path_buf()),
            path: real,
            ..Self::default()
        })
    }

    /// The folder kept as `path` from before its real place was: `path` itself, past the system's
    /// own links. A link that a program can change is not followed, and [`Self::check`] then
    /// refuses the place.
    pub fn stored(path: &Path) -> Self {
        match follow(path) {
            Ok(way) if !way.changeable => way.real.into(),
            _ => path.into(),
        }
    }

    /// The folder at `path`, which is not to be used because of `why`: every use says so.
    pub fn refused(path: &Path, why: Refused) -> Self {
        Self {
            mark: Some(Mark::of_none()),
            waiting: why == Refused::Waiting,
            ..path.into()
        }
    }

    /// Whether the folder is there, and still the one the person allowed. For who then opens it by
    /// name; who can, holds it open and asks [`Self::is_it`].
    pub fn check(&self) -> Result<(), Refused> {
        if self.waiting {
            return Err(Refused::Waiting);
        }
        let mut at = PathBuf::new();
        for part in self.path.components() {
            at.push(part);
            if matches!(part, Component::Prefix(_)) {
                continue;
            }
            match at.symlink_metadata() {
                Ok(meta) if meta.file_type().is_symlink() => return Err(Refused::Replaced),
                Ok(meta) if at == self.path => return self.is_it(&meta),
                Ok(_) => {}
                Err(_) => return Err(Refused::Missing),
            }
        }
        Err(Refused::Missing)
    }

    /// Whether `meta`, of what was found at [`Self::path`], is of the folder the person allowed.
    pub fn is_it(&self, meta: &Metadata) -> Result<(), Refused> {
        if self.waiting {
            return Err(Refused::Waiting);
        }
        match self.mark.is_none_or(|mark| mark.is_of(meta)) {
            true => Ok(()),
            false => Err(Refused::Replaced),
        }
    }

    /// `path` as it is under this place, when it says so: by the place's own name, or by what the
    /// person chose, which led to it then.
    pub fn within(&self, path: &Path) -> Option<PathBuf> {
        let under = |base: &Path| Some(path.strip_prefix(base).ok()?.to_path_buf());
        let rest = under(&self.path).or_else(|| under(self.chosen.as_deref()?))?;
        Some(match rest.as_os_str().is_empty() {
            true => self.path.clone(),
            false => self.path.join(rest),
        })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn base() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().canonicalize().unwrap();
        (dir, base)
    }

    fn folder(base: &Path, name: &str) -> PathBuf {
        let path = base.join(name);
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn a_way_is_followed_to_its_end() {
        let (_dir, base) = base();
        let real = folder(&base, "disk/notes");
        symlink("disk", base.join("shelf")).unwrap();
        symlink("shelf/../shelf/notes", base.join("notes")).unwrap();
        let link = base.join("notes");
        let way = follow(&link).unwrap();
        assert_eq!(way.real, real);
        assert_eq!(way.real, link.canonicalize().unwrap());
        assert!(way.changeable, "the person's programs can change these");
        assert_eq!(
            follow(&real).unwrap(),
            Way {
                real: real.clone(),
                changeable: false
            }
        );
        symlink(base.join("round"), base.join("round")).unwrap();
        assert!(follow(&base.join("round")).is_err());
        assert!(follow(&base.join("nothing")).is_err());
        assert!(follow(Path::new("notes")).is_err());
    }

    /// `/bin` is a link on systems with one folder for programs.
    #[test]
    fn the_systems_own_links_are_no_change() {
        use std::os::unix::fs::MetadataExt as _;
        let link = Path::new("/bin");
        let me = rustix::process::geteuid();
        // In a sandbox, as a task of Cortex has, the link is made by the person's own bubblewrap.
        let mine = || link.symlink_metadata().unwrap().uid() == me.as_raw();
        if !link.is_symlink() || me.is_root() || mine() {
            return;
        }
        let way = follow(link).unwrap();
        assert_eq!(
            (way.real.as_path(), way.changeable),
            (Path::new("/usr/bin"), false)
        );
        assert_eq!(AllowedFolder::stored(link).path, Path::new("/usr/bin"));
        assert_eq!(AllowedFolder::stored(link).check(), Ok(()));
    }

    #[test]
    fn a_place_is_refused_once_something_else_is_there() {
        let (_dir, base) = base();
        let (notes, other) = (folder(&base, "work/notes"), folder(&base, "other"));
        symlink(&notes, base.join("mine")).unwrap();
        let place = AllowedFolder::choose(&base.join("mine")).unwrap();
        assert_eq!(place.path, notes);
        assert_eq!(place.chosen, Some(base.join("mine")));
        assert_eq!(place.check(), Ok(()));
        // What the person chose is not looked at again.
        std::fs::remove_file(base.join("mine")).unwrap();
        symlink(&other, base.join("mine")).unwrap();
        assert_eq!(place.check(), Ok(()));
        // A link in its place, and one on the way to it.
        for (from, to) in [("work/notes", "other"), ("work", "elsewhere")] {
            let (from, kept) = (base.join(from), base.join("kept"));
            folder(&base, "elsewhere/notes");
            std::fs::rename(&from, &kept).unwrap();
            assert_eq!(place.check(), Err(Refused::Missing));
            symlink(base.join(to), &from).unwrap();
            assert_eq!(place.check(), Err(Refused::Replaced));
            std::fs::remove_file(&from).unwrap();
            std::fs::rename(&kept, &from).unwrap();
            assert_eq!(place.check(), Ok(()), "the same folder is back");
        }
        // Another folder, where the file system tells them apart.
        if place.mark.is_some() {
            std::fs::rename(&notes, base.join("kept")).unwrap();
            std::fs::create_dir(&notes).unwrap();
            assert_eq!(place.check(), Err(Refused::Replaced));
        }
    }

    #[test]
    fn a_place_kept_from_before_does_not_follow_a_link_of_the_persons() {
        let (_dir, base) = base();
        let notes = folder(&base, "notes");
        assert_eq!(AllowedFolder::stored(&notes).check(), Ok(()));
        symlink(&notes, base.join("link")).unwrap();
        let stored = AllowedFolder::stored(&base.join("link"));
        assert_eq!(stored.path, base.join("link"));
        assert_eq!(stored.check(), Err(Refused::Replaced));
    }

    #[test]
    fn a_place_is_known_by_both_its_names() {
        let place = AllowedFolder {
            path: "/disk/notes".into(),
            chosen: Some("/home/ana/notes".into()),
            ..AllowedFolder::default()
        };
        for (named, is) in [
            ("/disk/notes", Some("/disk/notes")),
            ("/home/ana/notes/2026", Some("/disk/notes/2026")),
            ("/home/ana/notes-old", None),
        ] {
            assert_eq!(place.within(Path::new(named)), is.map(PathBuf::from));
        }
    }

    #[test]
    fn one_that_waits_is_off_and_old_settings_are_read() {
        let (_dir, base) = base();
        let place = AllowedFolder {
            waiting: true,
            ..base.as_path().into()
        };
        assert_eq!(place.check(), Err(Refused::Waiting));
        for why in [Refused::Waiting, Refused::Replaced] {
            assert_eq!(AllowedFolder::refused(&base, why).check(), Err(why));
        }
        let read: AllowedFolder = serde_json::from_str(r#"{"path":"/x"}"#).unwrap();
        assert_eq!(read, Path::new("/x").into());
        assert_eq!(serde_json::to_string(&read).unwrap(), r#"{"path":"/x"}"#);
    }
}
