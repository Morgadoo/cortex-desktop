//! Where library passages may go when Qdrant is the vector store. Qdrant receives each
//! passage's text and its vector, and a vector is personal data too: embeddings can be turned
//! back into text or translated to another model's space (vec2vec). So a Qdrant on this
//! computer gets every library, as before; a Qdrant anywhere else gets only libraries that are
//! not confidential (R5.10), and nothing at all while Privado is on, when searches stay on this
//! computer. Every copy to a Qdrant elsewhere is recorded in the activity log (R6.11), by count
//! and host, never by content.

use std::path::Path;

use serde::Serialize;

use super::EmbeddingSettings;
use crate::chat::libraries::{self, Library};

/// The search's note while Privado keeps a Qdrant elsewhere from being used.
pub(in crate::chat::grounding) const HELD_BACK: &str =
    "Private is on, so the libraries were searched on this computer instead of the Qdrant server.";

/// How the vector store is used, for one sync or one search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat::grounding) enum Reach {
    /// No Qdrant: the per-document cache on this computer.
    Here,
    /// Qdrant on this computer: every library.
    LocalQdrant,
    /// Qdrant elsewhere: the libraries that are not confidential.
    RemoteQdrant,
    /// Qdrant elsewhere while Privado is on: nothing is sent, searches run here.
    HeldBack,
}

impl Reach {
    /// The reach for `settings`, with Privado on or off.
    pub(in crate::chat::grounding) fn of(settings: &EmbeddingSettings, private: bool) -> Self {
        if !settings.uses_qdrant() {
            Reach::Here
        } else if on_this_computer(&settings.qdrant_url) {
            Reach::LocalQdrant
        } else if private {
            Reach::HeldBack
        } else {
            Reach::RemoteQdrant
        }
    }

    /// The reach now, with the app's Privado switch.
    pub(in crate::chat::grounding) fn now(config_dir: &Path, settings: &EmbeddingSettings) -> Self {
        Reach::of(settings, private(config_dir))
    }

    /// Whether Qdrant is asked at all.
    pub(in crate::chat::grounding) fn uses_qdrant(self) -> bool {
        matches!(self, Reach::LocalQdrant | Reach::RemoteQdrant)
    }

    /// Whether `library`'s passages (text and vectors) go to Qdrant.
    pub(in crate::chat::grounding) fn sends(self, library: &Library) -> bool {
        match self {
            Reach::LocalQdrant => true,
            Reach::RemoteQdrant => !library.classification.stays_here(),
            Reach::Here | Reach::HeldBack => false,
        }
    }
}

/// Whether the Qdrant at `url` is on this computer: a loopback address or `localhost`, the
/// test the Decisor's local tier uses (R5.11). A LAN address is not: it is another machine,
/// which the person may not control, and the request crosses the network.
pub fn on_this_computer(url: &str) -> bool {
    crate::chat::models::decisor::local::on_this_computer(url)
}

fn private(config_dir: &Path) -> bool {
    crate::chat::providers::load(config_dir).profiles.private
}

/// The host of `url`, the only part of the address the activity log keeps.
fn host(url: &str) -> String {
    url::Url::parse(url.trim())
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "?".into())
}

/// Records, before they leave, that `passages` passages of `libraries` libraries are copied to
/// the Qdrant at `url`, which is not on this computer.
pub(in crate::chat::grounding) fn record(
    config_dir: &Path,
    url: &str,
    libraries: usize,
    passages: usize,
) {
    use crate::chat::audit::{Entry, Kind, Outcome};
    crate::chat::audit::record(
        config_dir,
        Entry {
            arguments: host(url),
            detail: format!("{passages} passages (text and vectors) of {libraries} libraries"),
            messages: Some(passages.min(u32::MAX as usize) as u32),
            ..Entry::new(Kind::Egress, Outcome::Sent, "", "vector_store")
        },
    );
}

/// What switching to the Qdrant at `url` would copy, for the window to confirm once.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// The address is on this computer: nothing leaves it.
    pub local: bool,
    /// Privado is on: nothing would be sent while it stays on.
    pub private: bool,
    /// Libraries and passages that would be copied there.
    pub libraries: usize,
    pub passages: usize,
    /// Confidential libraries, which stay here.
    pub kept: usize,
}

/// What a Qdrant at `url` would receive.
pub fn preview(config_dir: &Path, url: &str) -> Preview {
    let mut out = Preview {
        local: on_this_computer(url),
        private: private(config_dir),
        libraries: 0,
        passages: 0,
        kept: 0,
    };
    for library in libraries::list(config_dir) {
        if !out.local && library.classification.stays_here() {
            out.kept += 1;
            continue;
        }
        let Ok(dir) = libraries::docs_dir(config_dir, &library.id) else {
            continue;
        };
        out.libraries += 1;
        out.passages += library
            .documents
            .iter()
            .filter_map(|d| {
                crate::chat::at_rest::read_to_string(dir.join(format!("{}.txt", d.id))).ok()
            })
            .map(|text| libraries::passages(&text).len())
            .sum::<usize>();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_and_localhost_are_on_this_computer() {
        for url in [
            "http://localhost:6333",
            "http://LOCALHOST:6333/",
            "http://127.0.0.1:6333",
            "http://127.8.9.1:6333",
            "http://[::1]:6333",
        ] {
            assert!(on_this_computer(url), "{url}");
        }
        for url in [
            // Another machine on the network: not this computer.
            "http://192.168.1.20:6333",
            "http://10.0.0.5:6333",
            "http://nas.local:6333",
            "https://abc-123.eu-central-1-0.aws.cloud.qdrant.io:6333",
            "http://localhost.example.com:6333",
            "http://[::ffff:c0a8:0114]:6333",
            "not a url",
            "",
        ] {
            assert!(!on_this_computer(url), "{url}");
        }
    }

    #[test]
    fn privado_and_confidential_decide_what_goes() {
        let settings = |url: &str| EmbeddingSettings {
            vector_store: "qdrant".into(),
            qdrant_url: url.into(),
            ..Default::default()
        };
        let cloud = settings("https://x.cloud.qdrant.io");
        let local = settings("http://localhost:6333");
        assert_eq!(Reach::of(&cloud, false), Reach::RemoteQdrant);
        assert_eq!(Reach::of(&cloud, true), Reach::HeldBack);
        assert_eq!(
            Reach::of(&local, true),
            Reach::LocalQdrant,
            "Privado allows here"
        );
        assert_eq!(Reach::of(&EmbeddingSettings::default(), false), Reach::Here);
        let mut library: Library = serde_json::from_value(serde_json::json!({ "id": "L", "name": "Contracts", "createdAt": "2026-01-01T00:00:00Z" })).unwrap();
        assert!(Reach::RemoteQdrant.sends(&library));
        library.classification = cortex_artifacts::Classification::Confidential;
        assert!(!Reach::RemoteQdrant.sends(&library));
        assert!(
            Reach::LocalQdrant.sends(&library),
            "a Qdrant here gets it all"
        );
        assert!(!Reach::HeldBack.sends(&library) && !Reach::HeldBack.uses_qdrant());
        assert_eq!(host("https://x.cloud.qdrant.io:6333/"), "x.cloud.qdrant.io");
    }
}
