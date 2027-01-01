//! The envelope's types: the shape of `artifact.json`, field for field as in
//! `docs/schemas/artifact-envelope-v1.schema.json`.
//!
//! Every struct refuses fields it does not know, so a typo or a field of a newer schema is an
//! error instead of data silently lost on the next write. Optional fields are omitted when
//! absent and refused when `null`: the envelope has one way to say "unknown".

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::artifact_type::ArtifactType;
use crate::values::{
    AuthorId, Capability, ContentHash, ContentPath, ExportPath, ExtensionKey, GranteeId,
    LanguageTag, License, LocalId, MediaType, ModelId, OwnerId, Slug, SourcePath, Tag, Timestamp,
    UserId, Uuid7,
};

/// Reads a present optional field as `Some`, refusing `null` (serde's `Option` would take it).
fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// The value of `$schema`: a URN, so no editor or validator ever fetches anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "typescript",
    derive(ts_rs::TS),
    ts(type = "\"urn:cortex:schema:artifact-envelope:1\"")
)]
pub struct SchemaUrn;

impl SchemaUrn {
    pub const VALUE: &'static str = "urn:cortex:schema:artifact-envelope:1";
}

impl Serialize for SchemaUrn {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(Self::VALUE)
    }
}

impl<'de> Deserialize<'de> for SchemaUrn {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        if s == Self::VALUE {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom(format!(
                "$schema must be {}, not {s:?}",
                Self::VALUE
            )))
        }
    }
}

/// `schemaVersion`, which this crate reads only when it is 1.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(type = "1"))]
pub struct SchemaVersion;

impl SchemaVersion {
    pub const VALUE: u64 = 1;
}

impl Serialize for SchemaVersion {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(Self::VALUE)
    }
}

impl<'de> Deserialize<'de> for SchemaVersion {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let n = u64::deserialize(d)?;
        if n == Self::VALUE {
            Ok(Self)
        } else {
            Err(serde::de::Error::custom(format!(
                "schemaVersion {n} is not supported; this reader knows 1"
            )))
        }
    }
}

/// The text encoding of a text source; UTF-8 is the only one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS))]
pub enum Encoding {
    #[serde(rename = "utf-8")]
    Utf8,
}

/// The canonical content: the entry file, in an open format.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Source {
    pub path: SourcePath,
    /// A short name: `markdown`, `marp`, `csv`, `html`, `mermaid`, `skill-md`...
    pub format: Slug,
    pub media_type: MediaType,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub encoding: Option<Encoding>,
}

/// Another file of the current content. Its hash lives in the version tree, not here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Asset {
    pub path: ContentPath,
    pub media_type: MediaType,
}

/// A PROV agent: who acted, with which model, and for whom.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Actor {
    pub id: AuthorId,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub model: Option<ModelId>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub on_behalf_of: Option<UserId>,
}

impl Actor {
    /// The person using this computer, acting alone.
    pub fn local_user() -> Self {
        Self {
            id: AuthorId::local_user(),
            model: None,
            on_behalf_of: None,
        }
    }
}

/// One content version. `parents` are its `prov:wasRevisionOf`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Version {
    pub id: Uuid7,
    pub created: Timestamp,
    /// Hash of the version's tree (see `content::Tree`).
    pub content_hash: ContentHash,
    /// None for the first version, one for an edit, two for the merge of a conflict.
    pub parents: Vec<Uuid7>,
    pub author: Actor,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub message: Option<String>,
    /// A marker such as `production`: the version of an agent or workflow that runs.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub channel: Option<Slug>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Versioning {
    /// Cortex keeps versions and blobs.
    #[default]
    Store,
    /// The folder is in a git repository, which keeps the history.
    Git,
}

/// Where the artifact was born; ids are the app's own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Origin {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub chat_id: Option<LocalId>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub project_id: Option<LocalId>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub code_task_id: Option<LocalId>,
    /// The repository of the code task in `code_task_id`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub repo_id: Option<LocalId>,
    /// The agent run that made it (R6.8).
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub agent_run: Option<AgentRun>,
}

/// How an agent run was started.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RunTrigger {
    /// Its task's schedule.
    Schedule,
    /// The person's Run now.
    Manual,
    /// New files in a watched folder.
    Folder,
    /// New items in a feed.
    Feed,
    /// The local API.
    Api,
}

/// The run of a Cortex agent that made an artifact (`prov:wasGeneratedBy`): which agent, which
/// run of which task, how it was started and when.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct AgentRun {
    pub agent_id: LocalId,
    /// The agent's name when it ran.
    pub agent_name: String,
    pub run_id: LocalId,
    /// The scheduled task that ran.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub task_id: Option<LocalId>,
    pub trigger: RunTrigger,
    pub started_at: Timestamp,
    pub ended_at: Timestamp,
}

/// Reasoning requested for a turn, ordered from least to most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Speed {
    #[default]
    Fast,
    Low,
    Think,
    Deep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum RunPlace {
    Computer,
    Machine,
    Worktree,
}

/// The request at dispatch, not the chat's first message or a later fallback.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Invocation {
    pub agent_run: AgentRun,
    pub chat_id: LocalId,
    pub model: String,
    pub effort: Speed,
    pub place: RunPlace,
}

/// Distinct runs may produce the same version without duplicating its content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct RunOutput {
    pub invocation: Invocation,
    pub version_id: Uuid7,
}

/// How an artifact derives from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Relation {
    /// Converted to another type or format.
    Transformed,
    Summarized,
    Translated,
    /// Quotes part of it (`prov:wasQuotedFrom`).
    Excerpted,
    /// A duplicate or a remix.
    Copied,
}

/// `prov:wasDerivedFrom` another artifact, at one version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Derivation {
    pub artifact_id: Uuid7,
    pub version_id: Uuid7,
    pub content_hash: ContentHash,
    pub relation: Relation,
    /// The converter or model that did it (`pandoc 3.6`, `model:sonnet-5.5`).
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub tool: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum SourceKind {
    File,
    Web,
    Connection,
    Library,
}

/// Outside material the artifact used (`prov:used`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct SourceRef {
    pub kind: SourceKind,
    /// `upload:<name>`, a URL, `connection:<id>/<item>`, `library:<id>/<file>`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// Hash of the copy kept in the blob store.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub hash: Option<ContentHash>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub retrieved_at: Option<Timestamp>,
    /// The `id` of the Hub's `source` artifact for this material.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub source_id: Option<Uuid7>,
}

/// Whether a model wrote the content; exported as IPTC `digitalSourceType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum AiGenerated {
    None,
    Assisted,
    Generated,
}

/// Who made the artifact, where, and from what (W3C PROV-aligned, design D4.1).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Provenance {
    pub created_by: Actor,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub origin: Option<Origin>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub run_outputs: Option<Vec<RunOutput>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub derived_from: Option<Vec<Derivation>>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub sources: Option<Vec<SourceRef>>,
    pub ai_generated: AiGenerated,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Visibility {
    /// Only the owner. What every new artifact gets unless someone chooses otherwise.
    #[default]
    Private,
    /// Members of `projectId`.
    Project,
    /// The organization, narrowed by `group:` permissions (a team is not a fourth value).
    Organization,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Access {
    View,
    Comment,
    Edit,
    Manage,
}

/// A grant on top of visibility; recorded everywhere, enforced only where a server checks it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Permission {
    pub who: GranteeId,
    pub can: Access,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum Classification {
    Public,
    /// What every new artifact gets unless someone chooses otherwise.
    #[default]
    Internal,
    Confidential,
    Restricted,
}

impl Classification {
    /// Whether only a model on this computer may read the content (report 09 §6.1 and §6.6):
    /// `confidential` and `restricted` never go to a cloud model. `restricted` adds limits on
    /// sharing and export, which belong to organisation policies, not to which model reads it.
    pub fn stays_here(self) -> bool {
        matches!(
            self,
            Classification::Confidential | Classification::Restricted
        )
    }
}

/// How long to keep an artifact. There is no version cap (decision C3): retention is a policy.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Retention {
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub policy: Option<Slug>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub until: Option<Timestamp>,
}

/// Hints for the viewer; never needed to read the content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Render {
    pub renderer: Slug,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub theme: Option<String>,
    /// Viewer-specific; ignored by viewers that do not know them.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional, type = "Record<string, unknown>"))]
    pub options: Option<serde_json::Map<String, serde_json::Value>>,
}

/// A file derived from one version (DOCX, PDF...); it may be deleted and made again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Export {
    pub format: Slug,
    pub path: ExportPath,
    pub media_type: MediaType,
    /// The version it was made from; when it is not the head, the export is out of date.
    pub from_version: Uuid7,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub content_hash: Option<ContentHash>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub tool: Option<String>,
    pub created: Timestamp,
}

/// What an app asked for and what the person granted. Grants hold from one version on, for as
/// long as the app asks for the same (report 09 §11).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Capabilities {
    pub requested: Vec<Capability>,
    pub granted: Vec<Capability>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub granted_for_version: Option<Uuid7>,
}

/// The manifest of one artifact: `artifact.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct Envelope {
    #[serde(
        rename = "$schema",
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub schema: Option<SchemaUrn>,
    pub schema_version: SchemaVersion,
    pub id: Uuid7,
    #[serde(rename = "type")]
    pub artifact_type: ArtifactType,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub subtype: Option<Slug>,
    pub title: String,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub description: Option<String>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub language: Option<LanguageTag>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub tags: Option<Vec<Tag>>,
    pub source: Source,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub assets: Option<Vec<Asset>>,
    /// The current version: the one the person last chose.
    pub head: Uuid7,
    /// Append-only, oldest first, never capped.
    pub versions: Vec<Version>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub versioning: Option<Versioning>,
    pub provenance: Provenance,
    pub owner: OwnerId,
    /// The Projeto it belongs to now; required when `visibility` is `project`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub project_id: Option<LocalId>,
    pub visibility: Visibility,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub permissions: Option<Vec<Permission>>,
    pub classification: Classification,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub retention: Option<Retention>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub license: Option<License>,
    pub created_at: Timestamp,
    pub modified_at: Timestamp,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub render: Option<Render>,
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub exports: Option<Vec<Export>>,
    /// Only for `app`.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional))]
    pub capabilities: Option<Capabilities>,
    /// Fields Cortex does not interpret (`hub:`, `org:`), kept unchanged on every rewrite.
    #[serde(
        default,
        deserialize_with = "present",
        skip_serializing_if = "Option::is_none"
    )]
    #[cfg_attr(feature = "typescript", ts(optional, type = "Record<string, unknown>"))]
    pub extensions: Option<BTreeMap<ExtensionKey, serde_json::Value>>,
}

/// What a new artifact needs; everything else gets the defaults of `Envelope::new`.
#[derive(Clone, Debug)]
pub struct NewArtifact {
    pub artifact_type: ArtifactType,
    pub title: String,
    pub source: Source,
    /// Hash of the first version's tree.
    pub content_hash: ContentHash,
    pub created_by: Actor,
    pub ai_generated: AiGenerated,
    pub owner: OwnerId,
}

impl Envelope {
    /// A new artifact with one version. It is private and internal until someone chooses
    /// otherwise (canon §7): nothing a model makes in a chat is shared by default.
    pub fn new(new: NewArtifact) -> Self {
        let now = Timestamp::now();
        let version = Version {
            id: Uuid7::new(),
            created: now.clone(),
            content_hash: new.content_hash,
            parents: Vec::new(),
            author: new.created_by.clone(),
            message: None,
            channel: None,
        };
        Self {
            schema: Some(SchemaUrn),
            schema_version: SchemaVersion,
            id: Uuid7::new(),
            artifact_type: new.artifact_type,
            subtype: None,
            title: new.title,
            description: None,
            language: None,
            tags: None,
            source: new.source,
            assets: None,
            head: version.id,
            versions: vec![version],
            versioning: None,
            provenance: Provenance {
                created_by: new.created_by,
                origin: None,
                run_outputs: None,
                derived_from: None,
                sources: None,
                ai_generated: new.ai_generated,
            },
            owner: new.owner,
            project_id: None,
            visibility: Visibility::default(),
            permissions: None,
            classification: Classification::default(),
            retention: None,
            license: None,
            created_at: now.clone(),
            modified_at: now,
            render: None,
            exports: None,
            capabilities: None,
            extensions: None,
        }
    }

    /// The head's entry in `versions`.
    pub fn head_version(&self) -> Option<&Version> {
        self.version(&self.head)
    }

    pub fn version(&self, id: &Uuid7) -> Option<&Version> {
        self.versions.iter().find(|v| v.id == *id)
    }
}

#[cfg(test)]
mod tests;
