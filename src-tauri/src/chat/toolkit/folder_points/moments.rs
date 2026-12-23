//! The moments between two steps of saving or of going back, at any of which the app may be ended:
//! a test ends it at each of them.

#[cfg(not(test))]
pub(super) fn moment() {}

/// Ends the program at the moment that `CORTEX_ENDS_AT` counts to, as a kill would: nothing is
/// written or put in order after it.
#[cfg(test)]
pub(super) fn moment() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    // Process-wide: a program that is to be ended runs one test and nothing else.
    static PASSED: AtomicUsize = AtomicUsize::new(0);
    let Some(last) = std::env::var_os("CORTEX_ENDS_AT") else {
        return;
    };
    let passed = PASSED.fetch_add(1, Ordering::SeqCst) + 1;
    if last.to_str().and_then(|last| last.parse().ok()) == Some(passed) {
        #[allow(unsafe_code)]
        // SAFETY: takes no pointer and does not return.
        unsafe {
            libc::_exit(77)
        }
    }
}
