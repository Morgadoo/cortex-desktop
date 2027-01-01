//! Which version of a mini app a permission is for: the one its frame shows, which the page says
//! with every call, and not the current one. A permission covers the version it was given to and
//! the later ones, for as long as the app asks for the same thing.

use cortex_artifacts::{Capability, Envelope, Uuid7};

use crate::chat::error::ChatError;

/// The id of version `number` of an app, 1 for the first.
pub(super) fn running(envelope: &Envelope, number: usize) -> Result<Uuid7, ChatError> {
    number
        .checked_sub(1)
        .and_then(|i| envelope.versions.get(i))
        .map(|v| v.id)
        .ok_or_else(|| ChatError::Invalid(format!("This app has no version {number}.")))
}

/// Whether the person allowed `capability` for `version`, or for one before it.
pub(super) fn covers(envelope: &Envelope, capability: &Capability, version: &Uuid7) -> bool {
    let at = |id: &Uuid7| envelope.versions.iter().position(|v| v.id == *id);
    envelope.capabilities.as_ref().is_some_and(|c| {
        c.granted.contains(capability)
            && c.granted_for_version
                .as_ref()
                .and_then(at)
                .is_some_and(|start| at(version).is_some_and(|version| version >= start))
    })
}
