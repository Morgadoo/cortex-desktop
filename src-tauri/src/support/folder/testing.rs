//! Lets a test change a folder just before a path in it is opened: after the path was checked,
//! and before the file is used.

use std::cell::RefCell;
use std::path::Path;

type Change = Box<dyn FnMut(&Path)>;

thread_local! {
    static CHANGE: RefCell<Option<Change>> = const { RefCell::new(None) };
}

/// Until the guard goes, `change` runs with each path this thread is about to open.
pub(crate) fn before_opening(change: impl FnMut(&Path) + 'static) -> Changing {
    CHANGE.set(Some(Box::new(change)));
    Changing
}

pub(crate) struct Changing;

impl Drop for Changing {
    fn drop(&mut self) {
        CHANGE.set(None);
    }
}

pub(super) fn opening(path: &Path) {
    // Taken out meanwhile, so what the change opens does not run it again.
    if let Some(mut change) = CHANGE.take() {
        change(path);
        CHANGE.set(Some(change));
    }
}
