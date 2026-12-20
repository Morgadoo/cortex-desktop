//! Compare the assignment and sharing settings seen at confirmation under the chat writer lock.
use super::*;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ChatAssignment {
    pub id: String,
    from: Option<String>,
    to: Option<String>,
    mode: Option<ShareMode>,
    sharing: bool,
    confidential: bool,
}

pub fn assign(dir: &Path, change: ChatAssignment) -> Result<(), StoreError> {
    let path = conversation_path(dir, &change.id)?;
    let _writer = crate::file_lock::hold(&path);
    let mut chat = load_conversation(dir, &change.id)?;
    if chat.project_id != change.from
        || chat.share_with_project != change.sharing
        || chat.confidential != change.confidential
    {
        return Err(StoreError::Invalid("stale".into()));
    }
    if let Some(id) = &change.to {
        let project = load_projects(dir)
            .into_iter()
            .find(|p| &p.id == id)
            .ok_or_else(|| StoreError::Invalid("missing-project".into()))?;
        if Some(project.share_mode) != change.mode {
            return Err(StoreError::Invalid("stale".into()));
        }
    }
    chat.project_id = change.to;
    write_conversation(dir, &path, &chat)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assignment_preserves_opt_out_and_rejects_stale_undo() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut c = Conversation::new("chat".into(), None, None);
        c.share_with_project = false;
        c.unread = true;
        c.pinned = true;
        c.tags.push("tag".into());
        save_conversation(dir, &c).unwrap();
        let change = || ChatAssignment {
            id: c.id.clone(),
            from: None,
            to: Some("p".into()),
            mode: Some(ShareMode::Cards),
            sharing: false,
            confidential: false,
        };
        assert!(assign(dir, change()).is_err());
        assert_eq!(load_conversation(dir, "chat").unwrap().project_id, None);
        save_projects(
            dir,
            &[serde_json::from_str(r#"{"id":"p","name":"Garden","shareMode":"cards"}"#).unwrap()],
        )
        .unwrap();
        assign(dir, change()).unwrap();
        let undo = || ChatAssignment {
            from: Some("p".into()),
            to: None,
            mode: None,
            ..change()
        };
        let saved = load_conversation(dir, "chat").unwrap();
        assert!(saved.unread && saved.pinned && !saved.share_with_project);
        assert_eq!(saved.tags, c.tags);
        assign(dir, undo()).unwrap();
        assert!(assign(dir, undo()).is_err());
    }
}
