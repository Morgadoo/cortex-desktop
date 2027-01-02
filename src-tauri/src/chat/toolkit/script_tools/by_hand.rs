//! Script tools the user writes by hand, in Settings → Developer → Your tools (R8.3: the user's
//! own tools joined script tools, so there is one kind of tool written in code).
//!
//! Saving from the card runs the same path as the assistant's `create_tool` (a candidate, tested
//! once with no access) and then promotes it: the card showed the user the script, the
//! description the model reads and the network hosts they typed, which is what a promotion card
//! shows, so saving is the approval. A tool whose test fails stays a candidate, never offered.

use super::*;
use crate::chat::error::ChatError;

/// A script tool as the card lists it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolView {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) parameters: Value,
    pub(crate) script: String,
    /// `candidate` or `active`; retired tools are not listed.
    pub(crate) status: &'static str,
    /// Written by the assistant in a chat, rather than on the card.
    pub(crate) from_chat: bool,
    /// The network hosts it asked for.
    pub(crate) hosts: Vec<String>,
    pub(crate) unchecked_test: bool,
    /// Approved before, and not offered until the person approves it again.
    pub(crate) waits: Option<Waiting>,
}

/// What the card shows of a tool that waits for approval.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Waiting {
    pub(crate) kind: Waits,
    /// Names the state shown, for [`approve_again`].
    pub(crate) seen: String,
    /// What it may still reach.
    pub(crate) access: Capabilities,
    /// When the last of it ends; none when some of it has no end.
    pub(crate) until: Option<DateTime<Utc>>,
}

/// Every script tool not retired, the assistant's and the user's.
pub(crate) fn views(config_dir: &Path) -> Vec<ToolView> {
    list(config_dir)
        .into_iter()
        .filter(|t| t.status != Status::Deprecated)
        .map(|t| ToolView {
            waits: waits(config_dir, &t).map(|kind| {
                let access = active_grants(&t, Utc::now());
                Waiting {
                    kind,
                    seen: digest(&t),
                    until: last_end(&t, &access),
                    access,
                }
            }),
            unchecked_test: !t.unchecked.is_empty(),
            status: t.status.as_str(),
            from_chat: t.provenance.is_some(),
            hosts: t.requested.http_hosts,
            name: t.name,
            description: t.description,
            parameters: t.parameters,
            script: t.script,
        })
        .collect()
}

/// What the card sends.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Written {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) parameters: Value,
    pub(crate) script: String,
    #[serde(default)]
    pub(crate) test_args: Option<Value>,
    #[serde(default)]
    pub(crate) hosts: Vec<String>,
    /// The person's yes to what [`Tested::Asks`] showed, word for word.
    pub(crate) replace: Option<String>,
}

/// What the tool gave, now on; or, off until the person answers, what it gives instead of an unchecked test.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Tested {
    On(String),
    Asks(String),
}

/// Saves a tool from the card, tests it, and turns it on when the test runs, unless there is
/// something to ask. `Err` says why it is not on (it may still be saved as a candidate).
pub(crate) async fn write(config_dir: &Path, tool: Written) -> Result<Tested, ChatError> {
    let name = tool.name.trim().to_string();
    let draft = json!({
        "name": name,
        "description": tool.description,
        "parameters": tool.parameters,
        "script": tool.script,
        "test_args": tool.test_args.unwrap_or_else(|| json!({})),
        "http_hosts": tool.hosts.iter().map(|h| h.trim()).filter(|h| !h.is_empty()).collect::<Vec<_>>(),
        // The user names their own tools; a similar one is theirs to keep or retire.
        "new_anyway": true,
    });
    // No conversation: written on the card, not in a chat.
    let report: Value = serde_json::from_str(&create(config_dir, "", &draft).await?)
        .map_err(ChatError::internal)?;
    if report["test"]["ok"] != json!(true) {
        return Err(ChatError::Invalid(format!(
            "The test failed, so the tool is saved but not turned on: {}",
            report["test"]["error"].as_str().unwrap_or("no result")
        )));
    }
    let mut saved = load(config_dir, &name)
        .ok_or_else(|| ChatError::Invalid("There is no tool by that name.".into()))?;
    let cause = failing_checks(&saved.script, &saved.checks).await;
    if !cause.is_empty() {
        let ui_text = crate::chat::ui_language::shown_text(config_dir);
        let advice = ui_text("The tool no longer gives the result of its test. Correct the script, or bring back an earlier one from Versions, and then choose “Test and save” again.");
        let said = crate::chat::code::said(&name, cause.join("\n").as_bytes(), Some(&advice));
        return Err(ChatError::Invalid(said));
    }
    let mut gives = Vec::new();
    for check in std::mem::take(&mut saved.unchecked) {
        let now = failing_checks(&saved.script, std::slice::from_ref(&check)).await;
        if now.is_empty() {
            saved.unchecked.push(check);
        }
        gives.extend(now);
    }
    if !gives.is_empty() {
        let gives = gives.join("\n");
        if tool.replace.as_ref() != Some(&gives) {
            return Ok(Tested::Asks(gives));
        }
        save(config_dir, &saved)?;
    }
    promote(config_dir, &name, None).await?;
    let output = report["test"]["output"].as_str().unwrap_or_default();
    Ok(Tested::On(output.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn miles(script: &str) -> Written {
        Written {
            name: "convert_units".into(),
            description: "Convert kilometres to miles.".into(),
            parameters: json!({ "type": "object", "properties": { "km": { "type": "number" } } }),
            script: script.into(),
            test_args: Some(json!({ "km": 1 })),
            hosts: vec![" ".into()],
            replace: None,
        }
    }

    #[tokio::test]
    async fn a_tool_written_on_the_card_is_offered_and_runs() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let tested = write(
            d,
            miles("function main(a) { return Math.round(a.km * 62.1371) / 100; }"),
        )
        .await
        .unwrap();
        assert_eq!(tested, Tested::On("0.62".into()));
        let offered = definitions(d);
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].name, "script__convert_units");
        // Compute-only, so read-only to the approval gate, as the assistant's tools are.
        assert!(offered[0].read_only);
        assert_eq!(
            call(d, "convert_units", &json!({ "km": 10 }), None)
                .await
                .unwrap(),
            "6.21"
        );
        let listed = views(d);
        assert_eq!(
            (listed[0].status, listed[0].from_chat, listed[0].hosts.len()),
            ("active", false, 0)
        );
        retire(d, "convert_units").unwrap();
        assert!(definitions(d).is_empty() && views(d).is_empty());
    }

    #[tokio::test]
    async fn a_tool_whose_test_fails_is_not_offered() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let err = write(
            d,
            miles("function main(a) { throw new Error('bad input'); }"),
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("not turned on"), "{err}");
        assert!(definitions(d).is_empty());
        assert_eq!(views(d)[0].status, "candidate");
    }

    #[test]
    fn old_custom_tools_are_not_offered() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("chat/tools/convert_units");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(
            old.join("tool.json"),
            r#"{"name":"convert_units","description":"x","parameters":{"type":"object"},"language":"python","code":"print(1)"}"#,
        )
        .unwrap();
        assert!(definitions(dir.path()).is_empty() && views(dir.path()).is_empty());
    }
}
