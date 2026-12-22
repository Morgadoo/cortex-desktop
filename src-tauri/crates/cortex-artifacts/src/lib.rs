//! The artifact envelope v1: the manifest (`artifact.json`) every Cortex artifact has, whatever
//! its type, with its validation, content addressing and version history.
//!
//! The format is published as a JSON Schema at `docs/schemas/artifact-envelope-v1.schema.json`,
//! with examples in `docs/schemas/examples/`; the design is in
//! `openspec/changes/artifact-envelope-v1/design.md` (and, once archived, the
//! `artifacts/envelope` spec). This crate is the Rust side of that schema, and its tests prove
//! the two agree.
//!
//! It is a leaf: no other Cortex crate, no Tauri, no model SDK, and no disk I/O, so the storage
//! engine, the artifact registry and a future Hub server can all depend on it.

mod artifact_type;
mod content;
mod envelope;
mod history;
mod layout;
mod validate;
mod values;

pub use artifact_type::{ArtifactType, TypeGroup};
pub use content::{BlobKey, Tree, TreeFile};
pub use envelope::{
    Access, Actor, AgentRun, AiGenerated, Asset, Capabilities, Classification, Derivation,
    Encoding, Envelope, Export, Invocation, NewArtifact, Origin, Permission, Provenance, Relation,
    Render, Retention, RunOutput, RunPlace, RunTrigger, SchemaUrn, SchemaVersion, Source,
    SourceKind, SourceRef, Speed, Version, Versioning, Visibility,
};
pub use history::{Change, Saved};
pub use layout::{folder_path, title_slug, StoreKind};
pub use validate::{EnvelopeError, Problem};
pub use values::{
    AuthorId, Capability, ContentHash, ContentPath, ExportPath, ExtensionKey, GranteeId,
    InvalidValue, LanguageTag, License, LocalId, MediaType, ModelId, OwnerId, PrincipalKind, Slug,
    SourcePath, Tag, Timestamp, UserId, Uuid7,
};

/// The published examples, for the unit tests.
#[cfg(test)]
mod examples {
    use crate::Envelope;

    pub fn document() -> Envelope {
        Envelope::from_json(include_str!(
            "../../../../docs/schemas/examples/document.artifact.json"
        ))
        .expect("the document example is valid")
    }

    pub fn hub_source() -> Envelope {
        Envelope::from_json(include_str!(
            "../../../../docs/schemas/examples/hub-source.artifact.json"
        ))
        .expect("the source example is valid")
    }
}
