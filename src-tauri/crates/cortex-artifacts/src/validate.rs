//! Reading and checking a manifest: the limits of the JSON Schema that types do not carry
//! (lengths, counts, uniqueness, the two conditional rules) and the semantic checks the schema
//! cannot express (design D5).
//!
//! A manifest is usable only after `Envelope::from_json` (or `validate`) accepts it; the storage
//! engine must not list or open an artifact whose manifest fails here.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::artifact_type::ArtifactType;
use crate::envelope::{Envelope, Visibility};
use crate::values::{InvalidValue, Uuid7};

/// Why a manifest was refused.
#[derive(Debug, thiserror::Error)]
pub enum EnvelopeError {
    /// Not JSON, or JSON that does not fit the types (an unknown field or type, a bad id).
    #[error("not a valid v1 envelope: {0}")]
    Malformed(#[from] serde_json::Error),
    /// A manifest of another schema version: refused rather than misread.
    #[error("schemaVersion {found} is not supported; this reader knows version 1")]
    UnsupportedVersion { found: serde_json::Value },
    /// A field breaks a rule; `field` is its JSON path (`versions[1].parents[0]`).
    #[error("{field}: {problem}")]
    Invalid { field: String, problem: Problem },
}

/// What is wrong with a field.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("must have {min} to {max} characters")]
    Length { min: usize, max: usize },
    #[error("must have at least {min} entries")]
    TooFew { min: usize },
    #[error("must have at most {max} entries")]
    TooMany { max: usize },
    #[error("has the same entry twice")]
    Repeated,
    #[error("repeats the id of an earlier version")]
    DuplicateVersionId,
    #[error("names no entry of versions")]
    UnknownVersion,
    #[error("names a version that is not earlier in the list")]
    ParentNotEarlier,
    #[error("differs from {other} only in case, which collide on Windows and macOS")]
    CaseCollision { other: String },
    #[error("is earlier than createdAt")]
    BeforeCreated,
    #[error("is required when visibility is project")]
    RequiredForProject,
    #[error("a routine result requires its task id")]
    MissingTask,
    #[error("does not match the artifact's original agent and task")]
    WrongRoutine,
    #[error("is only allowed for type app")]
    OnlyForApps,
    #[error("{0}")]
    Value(#[from] InvalidValue),
}

fn fail(field: impl Into<String>, problem: Problem) -> Result<(), EnvelopeError> {
    Err(EnvelopeError::Invalid {
        field: field.into(),
        problem,
    })
}

fn length(field: &str, s: &str, min: usize, max: usize) -> Result<(), EnvelopeError> {
    // JSON Schema counts code points.
    let n = s.chars().count();
    if (min..=max).contains(&n) {
        Ok(())
    } else {
        fail(field, Problem::Length { min, max })
    }
}

fn opt_length(field: &str, s: Option<&String>, max: usize) -> Result<(), EnvelopeError> {
    s.map_or(Ok(()), |s| length(field, s, 0, max))
}

fn at_most<T>(field: &str, items: &[T], max: usize) -> Result<(), EnvelopeError> {
    if items.len() > max {
        return fail(field, Problem::TooMany { max });
    }
    Ok(())
}

fn unique<T: Eq + Hash>(field: &str, items: &[T]) -> Result<(), EnvelopeError> {
    let mut seen = HashSet::new();
    if items.iter().all(|i| seen.insert(i)) {
        Ok(())
    } else {
        fail(field, Problem::Repeated)
    }
}

impl Envelope {
    /// Reads a manifest and checks it completely.
    pub fn from_json(text: &str) -> Result<Self, EnvelopeError> {
        Self::from_value(serde_json::from_str(text)?)
    }

    /// Like `from_json`, from a parsed value.
    pub fn from_value(value: serde_json::Value) -> Result<Self, EnvelopeError> {
        // Looked at before the fields, so a newer manifest is reported as a newer version and
        // not as a list of unknown fields.
        if let Some(found) = value.get("schemaVersion") {
            if found.as_u64() != Some(1) {
                return Err(EnvelopeError::UnsupportedVersion {
                    found: found.clone(),
                });
            }
        }
        let envelope: Self = serde_json::from_value(value)?;
        envelope.validate()?;
        Ok(envelope)
    }

    /// The manifest as written to `artifact.json`.
    pub fn to_json(&self) -> String {
        // Serializing these types cannot fail: every map key is a string.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Every rule the types do not enforce by themselves. The first broken one is returned.
    pub fn validate(&self) -> Result<(), EnvelopeError> {
        self.check_limits()?;
        self.check_rules()?;
        self.check_versions()?;
        self.check_references()?;
        self.check_paths()?;
        if self.modified_at.at() < self.created_at.at() {
            return fail("modifiedAt", Problem::BeforeCreated);
        }
        Ok(())
    }

    /// Lengths, counts and uniqueness, as the schema states them.
    fn check_limits(&self) -> Result<(), EnvelopeError> {
        length("title", &self.title, 1, 300)?;
        opt_length("description", self.description.as_ref(), 4000)?;
        if let Some(tags) = &self.tags {
            at_most("tags", tags, 64)?;
            unique("tags", tags)?;
        }
        if let Some(assets) = &self.assets {
            at_most("assets", assets, 10_000)?;
        }
        if self.versions.is_empty() {
            return fail("versions", Problem::TooFew { min: 1 });
        }
        for (i, v) in self.versions.iter().enumerate() {
            let field = format!("versions[{i}].parents");
            at_most(&field, &v.parents, 2)?;
            unique(&field, &v.parents)?;
            opt_length(&format!("versions[{i}].message"), v.message.as_ref(), 1000)?;
        }
        let p = &self.provenance;
        if let Some(derived) = &p.derived_from {
            at_most("provenance.derivedFrom", derived, 256)?;
            for (i, d) in derived.iter().enumerate() {
                opt_length(
                    &format!("provenance.derivedFrom[{i}].tool"),
                    d.tool.as_ref(),
                    200,
                )?;
            }
        }
        if let Some(run) = p.origin.as_ref().and_then(|o| o.agent_run.as_ref()) {
            length(
                "provenance.origin.agentRun.agentName",
                &run.agent_name,
                1,
                200,
            )?;
        }
        for (i, output) in p.run_outputs.iter().flatten().enumerate() {
            let field = format!("provenance.runOutputs[{i}].invocation");
            let run = &output.invocation.agent_run;
            if run.task_id.is_none() {
                return fail(format!("{field}.agentRun.taskId"), Problem::MissingTask);
            }
            length(
                &format!("{field}.agentRun.agentName"),
                &run.agent_name,
                1,
                200,
            )?;
            length(&format!("{field}.model"), &output.invocation.model, 1, 512)?;
        }
        if let Some(sources) = &p.sources {
            at_most("provenance.sources", sources, 1024)?;
            for (i, s) in sources.iter().enumerate() {
                length(
                    &format!("provenance.sources[{i}].ref"),
                    &s.reference,
                    1,
                    2048,
                )?;
            }
        }
        if let Some(permissions) = &self.permissions {
            at_most("permissions", permissions, 256)?;
        }
        if let Some(render) = &self.render {
            opt_length("render.theme", render.theme.as_ref(), 200)?;
        }
        if let Some(exports) = &self.exports {
            at_most("exports", exports, 1000)?;
            for (i, e) in exports.iter().enumerate() {
                opt_length(&format!("exports[{i}].tool"), e.tool.as_ref(), 200)?;
            }
        }
        if let Some(caps) = &self.capabilities {
            unique("capabilities.requested", &caps.requested)?;
            unique("capabilities.granted", &caps.granted)?;
        }
        Ok(())
    }

    /// The schema's two conditional rules.
    fn check_rules(&self) -> Result<(), EnvelopeError> {
        if self.visibility == Visibility::Project && self.project_id.is_none() {
            return fail("projectId", Problem::RequiredForProject);
        }
        if self.capabilities.is_some() && self.artifact_type != ArtifactType::App {
            return fail("capabilities", Problem::OnlyForApps);
        }
        Ok(())
    }

    /// Ids are unique, `head` is one of them, and every parent comes earlier, so the history
    /// is a graph without cycles that can be read oldest first.
    fn check_versions(&self) -> Result<(), EnvelopeError> {
        let mut earlier: HashSet<&Uuid7> = HashSet::new();
        for (i, v) in self.versions.iter().enumerate() {
            for (j, parent) in v.parents.iter().enumerate() {
                if !earlier.contains(parent) {
                    return fail(
                        format!("versions[{i}].parents[{j}]"),
                        Problem::ParentNotEarlier,
                    );
                }
            }
            if !earlier.insert(&v.id) {
                return fail(format!("versions[{i}].id"), Problem::DuplicateVersionId);
            }
        }
        if !earlier.contains(&self.head) {
            return fail("head", Problem::UnknownVersion);
        }
        self.check_run_outputs(&earlier)
    }

    fn check_run_outputs(&self, versions: &HashSet<&Uuid7>) -> Result<(), EnvelopeError> {
        let origin = self.provenance.origin.as_ref();
        let mut runs = HashSet::new();
        for (i, output) in self.provenance.run_outputs.iter().flatten().enumerate() {
            let field = format!("provenance.runOutputs[{i}]");
            if !versions.contains(&output.version_id) {
                return fail(format!("{field}.versionId"), Problem::UnknownVersion);
            }
            let run = &output.invocation.agent_run;
            if !runs.insert(&run.run_id) {
                return fail(
                    format!("{field}.invocation.agentRun.runId"),
                    Problem::Repeated,
                );
            }
            let Some(first) = origin.and_then(|o| o.agent_run.as_ref()) else {
                return fail(field, Problem::WrongRoutine);
            };
            if first.agent_id != run.agent_id
                || first.task_id != run.task_id
                || (first.run_id == run.run_id
                    && (first != run
                        || origin.and_then(|o| o.chat_id.as_ref())
                            != Some(&output.invocation.chat_id)
                        || self.versions[0].id != output.version_id))
            {
                return fail(field, Problem::WrongRoutine);
            }
        }
        Ok(())
    }

    /// Exports and capability grants name versions that exist.
    fn check_references(&self) -> Result<(), EnvelopeError> {
        let known = |id: &Uuid7| self.versions.iter().any(|v| v.id == *id);
        for (i, e) in self.exports.iter().flatten().enumerate() {
            if !known(&e.from_version) {
                return fail(format!("exports[{i}].fromVersion"), Problem::UnknownVersion);
            }
        }
        if let Some(id) = self
            .capabilities
            .as_ref()
            .and_then(|c| c.granted_for_version.as_ref())
        {
            if !known(id) {
                return fail("capabilities.grantedForVersion", Problem::UnknownVersion);
            }
        }
        Ok(())
    }

    /// No two content files may differ only in case: on Windows and macOS they would be one
    /// file, and one would overwrite the other.
    fn check_paths(&self) -> Result<(), EnvelopeError> {
        let mut seen: HashMap<String, &str> = HashMap::new();
        seen.insert(
            self.source.path.as_str().to_lowercase(),
            self.source.path.as_str(),
        );
        for (i, a) in self.assets.iter().flatten().enumerate() {
            if let Some(other) = seen.insert(a.path.as_str().to_lowercase(), a.path.as_str()) {
                return fail(
                    format!("assets[{i}].path"),
                    Problem::CaseCollision {
                        other: other.to_string(),
                    },
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
