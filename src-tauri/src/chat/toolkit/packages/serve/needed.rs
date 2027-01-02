//! Which of the versions that a command was not shown it seems to need (design D17 of
//! `trusted-packages`): those that something asks for where none that was shown fits. This chooses
//! what a person is told of, and lets nothing in. The project's files and the command's output can
//! come from anyone: how much of them is read has a limit, and so has the time.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cortex_packages::lockfile::{LockfileKind, LARGEST};
use cortex_packages::ranges::{of_manifest, requirement, said, Ask, Range};
use cortex_packages::{Ecosystem, Version};

use super::super::find::{find, read, Is};
use super::super::question::{Question, Why};
use crate::support::folder::Folder;

/// For finding and reading the project's files, and again for comparing. Finding them and reading one
/// do not stop inside: their sizes have limits of their own.
const LONGEST: Duration = Duration::from_secs(1);
/// Different ranges of one package that are compared.
const MOST_RANGES: usize = 200;
/// The end of a command's output, where its tool says why it failed.
const OUTPUT: usize = 256 << 10;

/// A package of which a command was not shown every version.
pub(super) struct LeftOut {
    pub(super) newest: Question,
    /// What only a person can allow, and what was shown.
    pub(super) waiting: Vec<(String, Why)>,
    pub(super) shown: Vec<String>,
}

/// The ranges of one package, each with whether its tool said that it found nothing for it.
type Ranges = Vec<(String, bool)>;

impl LeftOut {
    /// The newest version for each range that takes one that waits and none that was shown. Of those
    /// of Python an early one that was shown does not count: pip may take it, and uv does not.
    pub(super) fn needed(&self, ranges: &Ranges, until: Instant) -> Vec<Question> {
        let of = self.newest.ecosystem;
        let read = |text: &String| Version::read(of, text);
        let shown: Vec<_> = self.shown.iter().map(read).collect();
        let waiting: Vec<_> = self.waiting.iter().map(|one| read(&one.0)).collect();
        let in_time = || Instant::now() < until;
        let takes = |range: &Range, version: &Option<Version>, or_early| {
            in_time() && version.as_ref().is_some_and(|v| range.takes(v, or_early))
        };
        let mut needed = Vec::new();
        for (range, is_said) in ranges {
            let mut question = self.newest.clone();
            match Range::read(of, range).filter(|_| !waiting.is_empty()) {
                Some(range) if shown.iter().any(|v| takes(&range, v, false)) => continue,
                Some(range) => {
                    let fits = self.waiting.iter().zip(&waiting);
                    let fits = fits.filter(|(_, v)| takes(&range, v, true));
                    let fits: Vec<_> = fits.map(|(one, _)| one).collect();
                    let newest = Version::newest(of, fits.iter().map(|(text, _)| text.as_str()));
                    let newest = newest.and_then(|n| fits.iter().find(|(text, _)| text == n));
                    let Some((version, why)) = newest else {
                        continue;
                    };
                    (question.version, question.why) = (Some(version.clone()), why.clone());
                }
                // Not understood, or its versions are not kept: only the tool's word counts.
                None if !is_said => continue,
                None => {}
            }
            // Past the time not all of them were compared.
            if in_time() && !needed.contains(&question) {
                needed.push(question);
            }
        }
        if needed.is_empty() && self.shown.is_empty() {
            needed.push(self.newest.clone());
        }
        needed
    }
}

/// What a command in `folder` seems to need of `left`, by what its tool says in `output`, its
/// project's files, and what the packages that it was shown want. Only what is in `left` is named.
pub(super) fn needed(
    left: &[Arc<LeftOut>],
    wanted: Vec<(Ecosystem, Ask)>,
    folder: &Path,
    output: &str,
) -> Vec<Question> {
    let ranges = left.iter().map(|left| (left.newest.key(), Ranges::new()));
    let mut ranges: HashMap<_, _> = ranges.collect();
    let mut add = |of: Ecosystem, (name, range): Ask, is_said| {
        let key = (of, of.normal(&name).unwrap_or_default());
        let (ranges, asked) = (ranges.get_mut(&key), (range, is_said));
        let has_room = |all: &&mut Ranges| all.len() < MOST_RANGES && !all.contains(&asked);
        if let Some(ranges) = ranges.filter(has_room) {
            ranges.push(asked);
        }
    };
    let output = &output[output.ceil_char_boundary(output.len().saturating_sub(OUTPUT))..];
    for of in [Ecosystem::Npm, Ecosystem::PyPi, Ecosystem::CratesIo] {
        let asks = said(of, output).into_iter();
        asks.for_each(|ask| add(of, ask, true));
    }
    of_project(folder, |of, ask| add(of, ask, false));
    wanted.into_iter().for_each(|(of, ask)| add(of, ask, false));
    let until = Instant::now() + LONGEST;
    let needed = |left: &Arc<LeftOut>| left.needed(&ranges[&left.newest.key()], until);
    left.iter().flat_map(needed).collect()
}

/// What the project's own files ask for. None is run, and no link is followed.
fn of_project(folder: &Path, mut add: impl FnMut(Ecosystem, Ask)) {
    let until = Instant::now() + LONGEST;
    let files = Folder::open(folder).map(|folder| (find(&folder).0, folder));
    let Ok((files, folder)) = files else { return };
    for file in files.iter().take_while(|_| Instant::now() < until) {
        let add = |ask| add(file.is.ecosystem(), ask);
        let bytes = || read(&folder, file).unwrap_or_default();
        if let Is::Manifest(kind) = file.is {
            of_manifest(kind, &bytes()).into_iter().for_each(add);
        } else if file.is == Is::Lockfile(LockfileKind::Requirements) {
            // One that is larger is not understood.
            let text = String::from_utf8(bytes()).unwrap_or_default();
            let text = if text.len() > LARGEST { "" } else { &text };
            text.lines().filter_map(requirement).for_each(add);
        }
    }
}
