//! The names a turn starts with: what is in the session's own folders, by the rules of a search.

use super::operations::is_build_folder;
use super::*;
use crate::support::folder::{Entry, Folder};
use crate::support::names::plain;

/// The most names of all the folders together: they go with every request of the turn.
const MOST_NAMES: usize = 60;
/// The most characters of them, for folders whose files have very long names.
const MOST_CHARS: usize = 4_000;
/// What is read of a folder before giving up on the rest: a turn does not wait for a large one.
const MOST_READ: usize = 2_000;

/// What is left of the limits.
struct Room {
    names: usize,
    chars: usize,
}

impl Room {
    /// Puts as many of `names` in `into` as fit; how many did not.
    fn take(&mut self, names: Vec<String>, into: &mut Vec<String>) -> usize {
        let mut left_out = 0;
        for name in names {
            let chars = name.chars().count();
            if left_out > 0 || self.names == 0 || chars > self.chars {
                left_out += 1;
                continue;
            }
            self.names -= 1;
            self.chars -= chars;
            into.push(name);
        }
        left_out
    }

    fn fits(&self, names: &[String]) -> bool {
        names.len() <= self.names
            && names.iter().map(|n| n.chars().count()).sum::<usize>() <= self.chars
    }
}

/// The most names given for a file that is not there.
const MOST_CLOSE: usize = 5;

impl FilesystemCore {
    /// What a call is told when nothing is at `path`, with the names in the same folder that are
    /// close to it. `None` when that folder is not one the call may read: then nothing is said of
    /// what it holds.
    pub(super) fn missing(&self, path: &Path, reach: &Reach) -> Option<ToolError> {
        // A link that leads nowhere is there: where it leads is refused as before.
        if path.symlink_metadata().is_ok() {
            return None;
        }
        let wanted = path.file_name()?.to_str()?;
        // The folder it would be in, or the nearest one around it that is there.
        let above = path.ancestors().skip(1).find(|above| above.exists())?;
        let parent = above.canonicalize().ok()?;
        let root = reach
            .roots
            .iter()
            .find(|root| parent.starts_with(&root.folder.path) && root.folder.check().is_ok())?;
        let protected = self.protected_paths();
        if Self::is_protected(&protected, &parent) {
            return None;
        }
        let folder = Folder::allowed(&root.folder).ok()?;
        let at = parent.strip_prefix(&root.folder.path).ok()?;
        let listed = |entry: &Entry| Self::listed(&folder, &protected, &reach.hidden, entry);
        let (entries, _) = read(&folder, at, &listed).ok()?;
        let same_folder = path.parent() == Some(above);
        let mut close: Vec<(usize, String)> = entries
            .iter()
            .filter(|_| same_folder)
            .map(name_of)
            .filter_map(|name| Some((distance(wanted, &name)?, name)))
            .collect();
        close.sort();
        close.truncate(MOST_CLOSE);
        let mut said = format!("there is no file or folder at {}", path.display());
        if !close.is_empty() {
            let names: Vec<String> = close.iter().map(|(_, name)| format!("`{name}`")).collect();
            said.push_str(&format!(
                ". Close to that name in the same folder: {}",
                names.join(", ")
            ));
        }
        Some(ToolError::InvalidInput(said))
    }

    /// Whether the list may name `entry`: what a search walks past is not in it, nor is a hidden
    /// name.
    fn listed(folder: &Folder, protected: &Protected, hidden: &Hidden, entry: &Entry) -> bool {
        let path = folder.path_of(&entry.relative);
        !name_of(entry).starts_with('.')
            && !Self::is_protected(protected, &path)
            && !is_build_folder(folder, entry)
            && !hidden.covers(&path)
    }

    /// The names in the session's own folders, not in the ones open to every chat. A folder that
    /// is refused, is not there or is a single file has none.
    pub(super) fn folder_names(&self, scope: &SessionScope) -> Vec<FolderNames> {
        let own = SessionScope {
            global_roots: false,
            ..scope.clone()
        };
        let reach = self.reach(&own);
        let protected = self.protected_paths();
        let mut found: Vec<FolderNames> = Vec::new();
        let mut all = Vec::new();
        for root in &scope.roots {
            let path = &root.folder.path;
            if found.iter().any(|f| f.folder == *path) {
                continue;
            }
            let Ok(folder) = Folder::allowed(&root.folder) else {
                continue;
            };
            let listed = |entry: &Entry| Self::listed(&folder, &protected, &reach.hidden, entry);
            let Ok((top, cut)) = read(&folder, Path::new(""), &listed) else {
                continue;
            };
            found.push(FolderNames {
                folder: path.clone(),
                origin: root.origin,
                names: Vec::new(),
                left_out: 0,
                more: cut,
            });
            all.push((folder, top));
        }

        // Each folder gets an equal part of the room, and what one leaves goes to the next.
        let mut room = Room {
            names: MOST_NAMES,
            chars: MOST_CHARS,
        };
        let mut whole = true;
        for (i, (_, top)) in all.iter().enumerate() {
            let waiting = all.len() - i;
            let mut part = Room {
                names: room.names.div_ceil(waiting),
                chars: room.chars.div_ceil(waiting),
            };
            let (names, chars) = (part.names, part.chars);
            let of = &mut found[i];
            of.left_out = part.take(top.iter().map(shown).collect(), &mut of.names);
            whole &= of.left_out == 0;
            room.names -= names - part.names;
            room.chars -= chars - part.chars;
        }

        // One level down, only where the top of every folder is there whole.
        for (i, (folder, top)) in all.iter().enumerate() {
            let listed = |entry: &Entry| Self::listed(folder, &protected, &reach.hidden, entry);
            let mut below = Vec::new();
            let mut fits = whole;
            for inside in top.iter().filter(|entry| entry.kind.is_dir()) {
                if !fits {
                    break;
                }
                let Ok((entries, cut)) = read(folder, &inside.relative, &listed) else {
                    continue;
                };
                found[i].more |= entries.iter().any(|entry| entry.kind.is_dir());
                below.extend(entries.iter().map(shown));
                fits = !cut && room.fits(&below);
            }
            if fits {
                room.take(below, &mut found[i].names);
            } else {
                found[i].more |= top.iter().any(|entry| entry.kind.is_dir());
            }
        }
        found
    }
}

/// What a folder holds, in order of name whatever the case, and whether there is more than was
/// read.
fn read(
    folder: &Folder,
    at: &Path,
    listed: &dyn Fn(&Entry) -> bool,
) -> std::io::Result<(Vec<Entry>, bool)> {
    let mut entries = folder.list(at, MOST_READ + 1)?;
    let cut = entries.len() > MOST_READ;
    entries.truncate(MOST_READ);
    entries.retain(|entry| listed(entry));
    entries.sort_by_cached_key(|entry| (name_of(entry).to_lowercase(), name_of(entry)));
    Ok((entries, cut))
}

/// How far `name` is from the `wanted` one, for a person who types it from memory: case, accents,
/// the kind of file and what separates the words do not count. `None` when it is another name.
fn distance(wanted: &str, name: &str) -> Option<usize> {
    let words = |name: &str| -> Vec<String> {
        let stem = Path::new(name).file_stem().unwrap_or_default();
        plain(&stem.to_string_lossy())
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(str::to_string)
            .collect()
    };
    let (wanted, name) = (words(wanted), words(name));
    let (a, b) = (wanted.concat(), name.concat());
    let apart = edits(&a, &b);
    let shorter = a.chars().count().min(b.chars().count());
    let has_part = shorter >= 3 && (a.contains(&b) || b.contains(&a));
    let shares_a_word = wanted
        .iter()
        .any(|word| word.chars().count() >= 4 && name.contains(word));
    (has_part || shares_a_word || apart <= shorter / 3).then_some(apart)
}

/// The letters to add, remove or change to make `a` of `b`.
fn edits(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, from) in a.chars().enumerate() {
        let mut above_left = row[0];
        row[0] = i + 1;
        for (j, to) in b.iter().enumerate() {
            let changed = above_left + usize::from(from != *to);
            above_left = row[j + 1];
            row[j + 1] = changed.min(above_left + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}

fn name_of(entry: &Entry) -> String {
    let name = entry.relative.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// From the folder, with `/` between the parts on every system and after a folder.
fn shown(entry: &Entry) -> String {
    let parts: Vec<_> = entry
        .relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/") + if entry.kind.is_dir() { "/" } else { "" }
}

#[cfg(test)]
mod tests;
