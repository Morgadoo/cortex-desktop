//! What a call is told of a file that is not there: the names in its folder that are close to it.

use super::*;
use crate::support::folder::{Entry, Folder};
use crate::support::names::plain;

/// What is read of a folder before giving up on the rest: a call does not wait for a large one.
const MOST_READ: usize = 2_000;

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
        let entries = folder.list(at, MOST_READ).ok()?;
        let same_folder = path.parent() == Some(above);
        let mut close: Vec<(usize, String)> = entries
            .iter()
            .filter(|entry| same_folder && listed(entry))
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

    /// Whether the answer may name `entry`: not when it is hidden or kept from the call.
    fn listed(folder: &Folder, protected: &Protected, hidden: &Hidden, entry: &Entry) -> bool {
        let path = folder.path_of(&entry.relative);
        !name_of(entry).starts_with('.')
            && !Self::is_protected(protected, &path)
            && !hidden.covers(&path)
    }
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

#[cfg(test)]
mod tests;
