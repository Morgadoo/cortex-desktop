//! The moments between two steps of saving or of going back, at any of which the app may be ended:
//! a test ends it at each of them.

#[cfg(not(test))]
pub(super) fn moment() {}

#[cfg(test)]
pub(super) use super::moments_tests::moment;
