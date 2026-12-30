//! `fs_move` and `fs_delete`: many files in one call, each on its own. One that cannot be moved or
//! deleted is named in the answer and keeps none of the others from it.

use super::*;

/// Files in one call.
const MOST: usize = 1_000;

/// Both tools, for a session that may change a folder.
pub(super) fn tools() -> [ToolDefinition; 2] {
    [
        ToolDefinition {
            name: "fs_move".into(),
            read_only: Some(false),
            open_world: None,
            policy: ToolPolicy::Ask,
            title: Some("Move Files".into()),
            description: "Rename or move files within a folder you may change, many in one \
                    call. Never replaces a file: a pair whose `to` exists is left as it is and \
                    named in the answer. Missing folders are made."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "moves": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "properties": {
                                "from": { "type": "string" },
                                "to": { "type": "string", "description": "The whole new path, name included" }
                            },
                            "required": ["from", "to"]
                        }
                    }
                },
                "required": ["moves"]
            }),
            ui: None,
        },
        ToolDefinition {
            name: "fs_delete".into(),
            read_only: Some(false),
            open_world: None,
            policy: ToolPolicy::Ask,
            title: Some("Delete Files".into()),
            description: "Delete files, not folders, in a folder you may change, many in one \
                    call."
                .into(),
            input_schema: json!({
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["paths"]
            }),
            ui: None,
        },
    ]
}

impl FilesystemCore {
    /// Gives files other names. Nothing is ever replaced.
    pub(super) async fn fs_move(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        let (mut ready, mut left) = (Vec::new(), Vec::new());
        for pair in list(&input, "moves")? {
            let (Some(from), Some(to)) = (pair["from"].as_str(), pair["to"].as_str()) else {
                return Err(ToolError::InvalidInput(
                    "each of `moves` needs `from` and `to`".into(),
                ));
            };
            match self.ends(from, to, reach) {
                Ok(ends) => ready.push((from, to, ends)),
                Err(e) => left.push(json!({ "from": from, "to": to, "why": e.to_string() })),
            }
        }
        let ends = |ready: &[(&str, &str, (Target, Target))]| -> Vec<_> {
            let pair = |(from, to): &(Target, Target)| (from.relative.clone(), to.relative.clone());
            ready.iter().map(|(_, _, ends)| pair(ends)).collect()
        };
        let told = ready.iter().map(|(_, _, (from, _))| from).zip(ends(&ready));
        Target::tell_all(told.collect(), reach, |saves, folder, moves| {
            saves.before_moves(folder, moves)
        })
        .await;
        let mut moved = 0;
        for (from, to, (source, target)) in &ready {
            match source.move_to(target, &reach.hidden) {
                Ok(()) => moved += 1,
                Err(e) => left.push(json!({ "from": from, "to": to, "why": e.to_string() })),
            }
        }
        let told = ready.iter().map(|(_, _, (from, _))| from).zip(ends(&ready));
        Target::tell_all(told.collect(), reach, |saves, folder, moves| {
            saves.after_moves(folder, moves)
        })
        .await;
        answer("moved", moved, "not_moved", left)
    }

    pub(super) async fn fs_delete(&self, input: Value, reach: &Reach) -> Result<Value, ToolError> {
        let (mut ready, mut left) = (Vec::new(), Vec::new());
        for path in list(&input, "paths")? {
            let Some(path) = path.as_str() else {
                return Err(ToolError::InvalidInput("`paths` are texts".into()));
            };
            let target = self.itself(path, false, reach).and_then(|target| {
                target.hold_file(&reach.hidden)?;
                Ok(target)
            });
            match target {
                Ok(target) => ready.push((path, target)),
                Err(e) => left.push(json!({ "path": path, "why": e.to_string() })),
            }
        }
        let files = || {
            let files = ready.iter();
            files
                .map(|(_, target)| (target, target.relative.clone()))
                .collect()
        };
        Target::tell_all(files(), reach, |saves, folder, files| {
            saves.before_changes(folder, files)
        })
        .await;
        let mut deleted = 0;
        for (path, target) in &ready {
            match target.remove(&reach.hidden) {
                Ok(()) => deleted += 1,
                Err(e) => left.push(json!({ "path": path, "why": e.to_string() })),
            }
        }
        Target::tell_all(files(), reach, |saves, folder, files| {
            saves.after_changes(folder, files)
        })
        .await;
        answer("deleted", deleted, "not_deleted", left)
    }

    fn ends(&self, from: &str, to: &str, reach: &Reach) -> Result<(Target, Target), ToolError> {
        let (from, to) = (
            self.itself(from, false, reach)?,
            self.itself(to, true, reach)?,
        );
        from.hold_file(&reach.hidden)?;
        if !from.shares_folder(&to) {
            return Err(ToolError::InvalidInput(
                "a file moves only within one of the allowed folders".into(),
            ));
        }
        Ok((from, to))
    }

    /// The file that `path` names in a folder that may be changed, and not one that a link of
    /// that name leads to.
    fn itself(&self, path: &str, missing: bool, reach: &Reach) -> Result<Target, ToolError> {
        let named = sanitize_user_path(path)?;
        let first = reach
            .roots
            .first()
            .map(|root| root.folder.path.join(&named));
        let link = first.is_some_and(|p| p.symlink_metadata().is_ok_and(|m| m.is_symlink()));
        if link {
            return Err(ToolError::InvalidInput("it is a link, not a file".into()));
        }
        self.resolve_within_roots(path, missing, reach, Access::Write)
    }
}

fn list<'a>(input: &'a Value, key: &str) -> Result<&'a [Value], ToolError> {
    let items = input[key].as_array().map(Vec::as_slice).unwrap_or_default();
    match items.len() {
        0 => Err(ToolError::InvalidInput(format!(
            "`{key}` needs a list of files"
        ))),
        1..=MOST => Ok(items),
        _ => Err(ToolError::InvalidInput(format!(
            "`{key}` takes at most {MOST} files in one call"
        ))),
    }
}

fn answer(done: &str, n: usize, not: &str, left: Vec<Value>) -> Result<Value, ToolError> {
    if n == 0 {
        let why = Value::from(left);
        return Err(ToolError::ExecutionFailed(format!(
            "nothing was {done}: {why}"
        )));
    }
    let mut answer = json!({ (done): n });
    if !left.is_empty() {
        answer[not] = left.into();
    }
    Ok(answer)
}
