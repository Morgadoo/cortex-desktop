//! How many packages a project asks about that nothing brought (design D8 of `trusted-packages`):
//! a name that is sent to a registry can carry a message out.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use cortex_packages::ranges::Ask;
use cortex_packages::Ecosystem;
use tokio::time::Instant;

/// Names of a project in a day that nothing brought: eight of ten public projects stay within it
/// when they are begun without their lockfile.
pub(super) const MOST_NEW: usize = 140;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// Names of a command that do not exist. Then only what is stored is used.
pub(super) const MOST_MISSING: usize = 5;
/// Names kept that the packages of a project brought.
const MOST_BROUGHT: usize = 200_000;

/// A name in its registry's one form.
pub(super) type Name = (Ecosystem, String);

/// Those of one project, since the app started.
#[derive(Default)]
pub(super) struct Names {
    brought: HashSet<Name>,
    new: HashMap<Name, Instant>,
}

impl Names {
    /// What a package that was shown or served needs.
    pub(super) fn bring(&mut self, ecosystem: Ecosystem, asks: &HashSet<Ask>) {
        let room = MOST_BROUGHT.saturating_sub(self.brought.len());
        let names = asks.iter().filter_map(|(name, _)| ecosystem.normal(name));
        let names = names.take(room).map(|name| (ecosystem, name));
        self.brought.extend(names);
    }

    pub(super) fn is_brought(&self, name: &Name) -> bool {
        self.brought.contains(name)
    }

    /// Counts a name that is about to be sent; `false` when it may not be.
    pub(super) fn count(&mut self, name: Name, now: Instant) -> bool {
        self.new.retain(|_, at| now - *at < DAY);
        if self.is_brought(&name) || self.new.contains_key(&name) {
            return true;
        }
        let may = self.new.len() < MOST_NEW;
        if may {
            self.new.insert(name, now);
        }
        may
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_counts_for_a_day() {
        let (mut names, start) = (Names::default(), Instant::now());
        let name = |n: usize| (Ecosystem::Npm, format!("other{n}"));
        for n in 0..MOST_NEW {
            assert!(names.count(name(n), start));
        }
        assert!(names.count(name(0), start) && !names.count(name(MOST_NEW), start));
        assert!(names.count(name(MOST_NEW), start + DAY));
    }
}
