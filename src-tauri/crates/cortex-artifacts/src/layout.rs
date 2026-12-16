//! Where an artifact's folder goes inside a store root (design D6 and D7): the path under
//! `artifacts/`, fixed when the artifact is created.
//!
//! A plain store names the folder after the title so a person browsing it without Cortex can
//! find things; a sealed store uses the id alone, because a title in a folder name would leak
//! what the encrypted files are about.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

use crate::values::{Timestamp, Uuid7};

/// Whether a store root's files are encrypted at rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoreKind {
    Plain,
    Sealed,
}

/// The longest title slug. With the year, the suffix and the deepest fixed sub-folder, paths
/// stay well under Windows' 260-character limit.
const SLUG_MAX: usize = 40;

/// Names Windows reserves for devices, whatever the extension.
const WINDOWS_RESERVED: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// The folder of an artifact, relative to `artifacts/`: `<year>/<slug>-<last 8 hex of id>` in a
/// plain store, `<year>/<id>` in a sealed one. It does not change when the title does, so git
/// and sync never see a move.
pub fn folder_path(kind: StoreKind, title: &str, id: &Uuid7, created: &Timestamp) -> String {
    let year = created.at().format("%Y");
    match kind {
        StoreKind::Sealed => format!("{year}/{id}"),
        StoreKind::Plain => {
            // The suffix is from the random end of the id: the start is a timestamp that ids
            // made in the same minute share.
            let slug = title_slug(title);
            if slug.is_empty() {
                format!("{year}/{}", id.last8())
            } else {
                format!("{year}/{slug}-{}", id.last8())
            }
        }
    }
}

/// `title` as lower-case ASCII words joined by hyphens, at most 40 characters, never a name
/// Windows reserves. Accents are dropped rather than the letters (`Conformidade é` →
/// `conformidade-e`), so Portuguese titles stay readable; this is why the app's
/// `support::names::slug`, which drops non-ASCII letters, is not used (and this leaf crate
/// cannot reach it).
pub fn title_slug(title: &str) -> String {
    let mut out = String::new();
    // NFD splits `ç` into `c` and a combining cedilla, which is then dropped.
    for c in title
        .nfd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
    {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    if out.len() > SLUG_MAX {
        // Only ASCII is left, so cutting at a byte index is safe. A cut inside a word drops
        // that word (`...-da-ia-obr` reads worse than `...-da-ia`), unless it is the only one.
        let mid_word = out.as_bytes()[SLUG_MAX] != b'-';
        out.truncate(SLUG_MAX);
        if mid_word {
            if let Some(last) = out.rfind('-') {
                out.truncate(last);
            }
        }
    }
    let out = out.trim_matches('-').to_string();
    if WINDOWS_RESERVED.contains(&out.as_str()) {
        // `con-x` is an ordinary name; the folder's id suffix would also do, but the slug is
        // public and may be used alone.
        format!("{out}-x")
    } else {
        out
    }
}

#[cfg(test)]
mod tests;
