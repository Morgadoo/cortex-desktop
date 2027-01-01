//! The person's switch of one connector, for the connector itself to ask.

use super::*;
use std::sync::OnceLock;

type Place = (Arc<RwLock<ConnectorState>>, String);

/// Whether a connector is on now. The registry asks it before a call; a connector that waits for
/// something first (the keychain, a session) asks it again before it starts or sends anything. One
/// that is in no registry is on.
#[derive(Clone, Default)]
pub struct Switch(Arc<OnceLock<Place>>);

impl Switch {
    pub(super) fn of(state: Arc<RwLock<ConnectorState>>, connector_id: String) -> Self {
        Switch(Arc::new(OnceLock::from((state, connector_id))))
    }

    /// Makes a connector's own switch the one of its registry.
    pub(super) fn join(&self, other: &Switch) {
        if let Some(place) = other.0.get() {
            let _ = self.0.set(place.clone());
        }
    }

    pub fn check(&self) -> Result<(), ToolError> {
        let off = |(state, id): &Place| {
            let state = state.read().expect("state lock poisoned");
            state.disabled_connectors.contains(id)
        };
        match self.0.get().is_some_and(off) {
            true => Err(ToolError::ConnectorDisabled),
            false => Ok(()),
        }
    }
}
