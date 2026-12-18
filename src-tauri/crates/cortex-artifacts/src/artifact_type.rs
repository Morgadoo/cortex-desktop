//! The closed v1 vocabulary of artifact types (design D3), in the three groups the schema
//! lists. `tests/schema.rs` checks this list against the schema's, value for value and in order.

use serde::{Deserialize, Serialize};

/// The group a type belongs to, as the schema lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TypeGroup {
    /// What a person creates and opens.
    User,
    /// What Cortex keeps to work.
    Internal,
    /// Records of the Hub.
    Hub,
}

/// The closed v1 vocabulary of types (design D3). A new type needs a new schema version; a
/// variant is a `subtype`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum ArtifactType {
    Document,
    Sheet,
    Slides,
    App,
    Image,
    Diagram,
    Code,
    Whiteboard,
    Data,
    Model3d,
    Page,
    Audio,
    Video,
    Notebook,
    Form,
    Skill,
    Tool,
    Agent,
    Workflow,
    Memory,
    KnowledgePage,
    Instruction,
    ProjectNotebook,
    Decision,
    /// A project's tasks, or the person's own (R4.9).
    TaskList,
    Template,
    Policy,
    Source,
    Recipe,
    Topic,
    Entity,
}

impl ArtifactType {
    /// Every type, in the schema's order.
    pub const ALL: [Self; 31] = [
        Self::Document,
        Self::Sheet,
        Self::Slides,
        Self::App,
        Self::Image,
        Self::Diagram,
        Self::Code,
        Self::Whiteboard,
        Self::Data,
        Self::Model3d,
        Self::Page,
        Self::Audio,
        Self::Video,
        Self::Notebook,
        Self::Form,
        Self::Skill,
        Self::Tool,
        Self::Agent,
        Self::Workflow,
        Self::Memory,
        Self::KnowledgePage,
        Self::Instruction,
        Self::ProjectNotebook,
        Self::Decision,
        Self::TaskList,
        Self::Template,
        Self::Policy,
        Self::Source,
        Self::Recipe,
        Self::Topic,
        Self::Entity,
    ];

    pub fn group(self) -> TypeGroup {
        match self {
            Self::Document
            | Self::Sheet
            | Self::Slides
            | Self::App
            | Self::Image
            | Self::Diagram
            | Self::Code
            | Self::Whiteboard
            | Self::Data
            | Self::Model3d
            | Self::Page
            | Self::Audio
            | Self::Video
            | Self::Notebook
            | Self::Form => TypeGroup::User,
            Self::Skill
            | Self::Tool
            | Self::Agent
            | Self::Workflow
            | Self::Memory
            | Self::KnowledgePage
            | Self::Instruction
            | Self::ProjectNotebook
            | Self::Decision
            | Self::TaskList
            | Self::Template
            | Self::Policy => TypeGroup::Internal,
            Self::Source | Self::Recipe | Self::Topic | Self::Entity => TypeGroup::Hub,
        }
    }

    /// The name written in the manifest (`knowledge-page`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Document => "document",
            Self::Sheet => "sheet",
            Self::Slides => "slides",
            Self::App => "app",
            Self::Image => "image",
            Self::Diagram => "diagram",
            Self::Code => "code",
            Self::Whiteboard => "whiteboard",
            Self::Data => "data",
            Self::Model3d => "model3d",
            Self::Page => "page",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Notebook => "notebook",
            Self::Form => "form",
            Self::Skill => "skill",
            Self::Tool => "tool",
            Self::Agent => "agent",
            Self::Workflow => "workflow",
            Self::Memory => "memory",
            Self::KnowledgePage => "knowledge-page",
            Self::Instruction => "instruction",
            Self::ProjectNotebook => "project-notebook",
            Self::Decision => "decision",
            Self::TaskList => "task-list",
            Self::Template => "template",
            Self::Policy => "policy",
            Self::Source => "source",
            Self::Recipe => "recipe",
            Self::Topic => "topic",
            Self::Entity => "entity",
        }
    }
}
