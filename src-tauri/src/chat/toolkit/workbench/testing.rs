//! A stand-in for Podman, so a test of a run in the workbench needs neither it nor the image.

use super::{Bench, Status};
use std::cell::RefCell;
use std::path::PathBuf;

thread_local! {
    static PODMAN: RefCell<Option<PathBuf>> = const { RefCell::new(None) };
}

pub(super) fn podman() -> Option<PathBuf> {
    PODMAN.with_borrow(Clone::clone)
}

/// Until the guard goes, this thread runs `program` for Podman.
pub(in crate::chat::toolkit) fn podman_is(program: PathBuf) -> Stand {
    PODMAN.set(Some(program));
    Stand
}

pub(in crate::chat::toolkit) struct Stand;

impl Drop for Stand {
    fn drop(&mut self) {
        PODMAN.set(None);
    }
}

/// The workbench, built.
pub(in crate::chat::toolkit) fn ready() -> Bench {
    let bench = Bench::default();
    bench.remember(&Status::Ready { gpu: false });
    bench
}
