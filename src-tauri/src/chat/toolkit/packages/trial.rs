//! How a developer tries the package store before it is given to everyone. A test compiles this file
//! by itself, as a release build is compiled, and sees that the variable then does nothing.

use std::path::PathBuf;

/// The helper to start the store with, from `CORTEX_PACKAGE_STORE`: only in a debug build.
pub fn helper() -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    return std::env::var_os("CORTEX_PACKAGE_STORE").map(PathBuf::from);
    #[cfg(not(debug_assertions))]
    None
}
