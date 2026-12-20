//! Project vocabulary and deterministic checks over a private, rebuildable graph.
use super::{parse, Resolution, Vault};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, io, path::Path};

pub fn glossary(source: &str, query: &str) -> Vec<String> {
    let words = |s: &str| {
        s.split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|w| !w.is_empty())
            .map(str::to_lowercase)
            .collect::<Vec<_>>()
    };
    let query = words(query);
    let mut found = Vec::new();
    for line in source.lines().filter_map(|s| s.trim().strip_prefix("- ")) {
        let Some((names, definition)) = line.split_once(':') else {
            continue;
        };
        let (term, aliases) = names.split_once('|').unwrap_or((names, ""));
        if term.trim().is_empty() || definition.trim().is_empty() || line.len() > 1024 {
            continue;
        }
        if std::iter::once(term).chain(aliases.split(',')).any(|n| {
            let name = words(n);
            !name.is_empty() && query.windows(name.len()).any(|w| w == name)
        }) && !found.iter().any(|s| s == line)
        {
            found.push(line.to_owned());
            if found.len() == 16 {
                break;
            }
        }
    }
    found
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Rule {
    Required {
        on: String,
        property: String,
    },
    Allowed {
        on: String,
        property: String,
        values: Vec<String>,
    },
    Exactly {
        on: String,
        relation: String,
        count: u32,
    },
    AtMost {
        on: String,
        relation: String,
        count: u32,
    },
    Target {
        on: String,
        relation: String,
        target: String,
    },
    Extension {
        under: String,
        extension: String,
    },
    ForbiddenDependency {
        dependency: String,
    },
}
fn rule(text: &str) -> Option<Rule> {
    let note = parse(text);
    if text[note.frontmatter?.end..].trim().is_empty() {
        return None;
    }
    let props = serde_json::to_value(note.properties).ok()?;
    if props
        .as_object()?
        .values()
        .any(|v| v.as_str().is_some_and(|s| s.trim().is_empty()))
    {
        return None;
    }
    let r = serde_json::from_value(props).ok()?;
    match &r {
        Rule::Allowed { values, .. }
            if values.is_empty() || values.iter().any(|v| v.trim().is_empty()) =>
        {
            None
        }
        Rule::Extension { under, extension }
            if under.contains(['\\', ':'])
                || under
                    .trim_end_matches('/')
                    .split('/')
                    .any(|p| p.is_empty() || p.starts_with('.'))
                || !extension.chars().all(char::is_alphanumeric) =>
        {
            None
        }
        _ => Some(r),
    }
}
pub fn valid_rule(text: &str) -> bool {
    rule(text).is_some()
}

#[derive(Serialize, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Finding {
    pub rule: String,
    pub note: String,
    pub explanation: String,
}
impl Finding {
    fn new(rule: &str, note: &str, explanation: impl Into<String>) -> Self {
        Self {
            rule: rule.into(),
            note: note.into(),
            explanation: explanation.into(),
        }
    }
}

impl Vault {
    fn graph(&self) -> rusqlite::Result<Connection> {
        let mut db = Connection::open(self.cache.with_extension("sqlite"))?;
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS nodes(path TEXT PRIMARY KEY, type TEXT, properties TEXT);
        CREATE TABLE IF NOT EXISTS edges(source TEXT, relation TEXT, destination TEXT, target TEXT);
        CREATE INDEX IF NOT EXISTS by_source ON edges(source,relation);
        DELETE FROM edges; DELETE FROM nodes;",
        )?;
        for (path, entry) in &self.entries {
            let Some(note) = &entry.note else { continue };
            tx.execute(
                "INSERT INTO nodes VALUES(?,?,?)",
                params![
                    path,
                    note.properties.get("type").and_then(Value::as_str),
                    serde_json::json!(note.properties).to_string()
                ],
            )?;
            let edge = |rel: &str, link: &super::Link| -> rusqlite::Result<()> {
                let target = match self.resolve(path, link) {
                    Resolution::Found(p) => Some(p),
                    _ => None,
                };
                tx.execute(
                    "INSERT INTO edges VALUES(?,?,?,?)",
                    params![path, rel, link.target, target],
                )?;
                Ok(())
            };
            for link in note.links.iter().filter(|l| l.wiki) {
                edge("link", link)?;
            }
            for (key, value) in &note.properties {
                for text in items(value)
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|s| s.contains("[["))
                {
                    for link in parse(text).links.iter().filter(|l| l.wiki) {
                        edge(key, link)?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(db)
    }

    pub fn check_rules(&self, repos: &[(String, std::path::PathBuf)]) -> io::Result<Vec<Finding>> {
        let db = self.graph().map_err(io::Error::other)?;
        let mut out = Vec::new();
        for (path, entry) in &self.entries {
            if !super::markdown(path) {
                continue;
            }
            if entry.note.is_none() {
                out.push(Finding::new(path, path, "Unreadable Markdown"));
                continue;
            }
            if !path.starts_with("Regras/") {
                continue;
            }
            let Some(r) = rule(&self.read(path)?.text) else {
                out.push(Finding::new(path, path, "Invalid rule or missing sentence"));
                continue;
            };
            let mut fail = |name: &str, reason: String| out.push(Finding::new(path, name, reason));
            let on = match &r {
                Rule::Required { on, .. }
                | Rule::Allowed { on, .. }
                | Rule::Exactly { on, .. }
                | Rule::AtMost { on, .. }
                | Rule::Target { on, .. } => on,
                _ => {
                    if repos.is_empty() {
                        fail(path, "No approved repository".into())
                    }
                    for (id, root) in repos {
                        if scan(root, root, &r, &mut |name, reason| {
                            fail(&format!("{id}/{name}"), reason)
                        })
                        .is_err()
                        {
                            fail(id, "Incomplete repository scan".into())
                        }
                    }
                    continue;
                }
            };
            let mut stmt = db
                .prepare("SELECT path,properties FROM nodes WHERE type=?")
                .map_err(io::Error::other)?;
            let mut rows = stmt.query([on]).map_err(io::Error::other)?;
            while let Some(row) = rows.next().map_err(io::Error::other)? {
                let name: String = row.get(0).map_err(io::Error::other)?;
                let props: Value =
                    serde_json::from_str(&row.get::<_, String>(1).map_err(io::Error::other)?)?;
                if let Some(reason) = r.violation(&db, &name, &props).map_err(io::Error::other)? {
                    fail(&name, reason)
                }
            }
        }
        out.sort();
        Ok(out)
    }
}
fn items(v: &Value) -> &[Value] {
    v.as_array()
        .map_or_else(|| std::slice::from_ref(v), Vec::as_slice)
}
impl Rule {
    fn violation(
        &self,
        db: &Connection,
        path: &str,
        p: &Value,
    ) -> rusqlite::Result<Option<String>> {
        Ok(match self {
            Self::Required { property, .. } => items(&p[property])
                .iter()
                .all(|v| {
                    v.is_null()
                        || v.as_str().is_some_and(|s| s.trim().is_empty())
                        || v.as_object().is_some_and(|m| m.is_empty())
                })
                .then(|| format!("Missing property: {property}")),
            Self::Allowed {
                property, values, ..
            } => p
                .get(property)
                .is_some_and(|v| items(v).iter().any(|s| !values.iter().any(|a| s == a)))
                .then(|| format!("{property}: expected one of {}", values.join(", "))),
            Self::Exactly {
                relation, count, ..
            }
            | Self::AtMost {
                relation, count, ..
            } => {
                let n: u32 = db.query_row(
                    "SELECT count(*) FROM edges WHERE source=? AND relation=?",
                    [path, relation],
                    |r| r.get(0),
                )?;
                let exact = matches!(self, Self::Exactly { .. });
                (n > *count || exact && n != *count).then(|| {
                    format!(
                        "{relation}: expected {} {count}, found {n}",
                        if exact { "exactly" } else { "at most" }
                    )
                })
            }
            Self::Target {
                relation, target, ..
            } => {
                let mut stmt=db.prepare("SELECT destination FROM edges LEFT JOIN nodes ON nodes.path=edges.target WHERE source=? AND relation=? AND nodes.type IS NOT ? ORDER BY destination")?;
                let bad = stmt
                    .query_map([path, relation, target], |r| r.get::<_, String>(0))?
                    .collect::<rusqlite::Result<Vec<_>>>()?;
                (!bad.is_empty()).then(|| {
                    format!(
                        "{relation}: expected {target}, wrong or unresolved: {}",
                        bad.join(", ")
                    )
                })
            }
            _ => None,
        })
    }
}

fn depends(table: &toml::Value, name: &str) -> bool {
    ["dependencies", "dev-dependencies", "build-dependencies"]
        .iter()
        .any(|k| {
            table
                .get(k)
                .and_then(toml::Value::as_table)
                .is_some_and(|deps| {
                    deps.iter().any(|(key, v)| {
                        v.get("package")
                            .and_then(toml::Value::as_str)
                            .unwrap_or(key)
                            == name
                    })
                })
        })
}
fn scan(
    root: &Path,
    dir: &Path,
    rule: &Rule,
    fail: &mut impl FnMut(&str, String),
) -> io::Result<()> {
    if !dir.symlink_metadata()?.is_dir() || dir.canonicalize()? != dir {
        return Err(super::invalid());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file = entry.file_name();
        let file = file.to_str().ok_or_else(super::invalid)?;
        if file.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_dir() {
            if !matches!(file, "target" | "node_modules") {
                scan(root, &path, rule, fail)?
            }
            continue;
        }
        if !kind.is_file() {
            continue;
        }
        let name = path
            .strip_prefix(root)
            .map_err(io::Error::other)?
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        match rule {
            Rule::Extension { under, extension }
                if name.starts_with(&format!("{}/", under.trim_end_matches('/')))
                    && path.extension().and_then(|e| e.to_str()) != Some(extension) =>
            {
                fail(&name, format!("Expected .{extension}"))
            }
            Rule::ForbiddenDependency { dependency } if file == "Cargo.toml" => {
                let Ok(doc) = toml::from_str::<toml::Value>(&fs::read_to_string(path)?) else {
                    fail(&name, "Invalid Cargo manifest".into());
                    continue;
                };
                if depends(&doc, dependency)
                    || doc.get("workspace").is_some_and(|w| depends(w, dependency))
                    || doc
                        .get("target")
                        .and_then(toml::Value::as_table)
                        .is_some_and(|t| t.values().any(|v| depends(v, dependency)))
                {
                    fail(&name, format!("Forbidden dependency: {dependency}"))
                }
            }
            _ => {}
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests;
