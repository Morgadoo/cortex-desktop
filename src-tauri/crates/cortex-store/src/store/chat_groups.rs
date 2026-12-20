//! Personal filing lives outside conversations, so prompt, export and knowledge paths never see it.
use super::*;
use crate::settings_file::SettingsFile;
use std::collections::BTreeMap;

const FILE: SettingsFile<ChatGroups> = SettingsFile::sealed("chat/groups.json");

#[derive(Serialize, Deserialize, Default)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub struct ChatGroups {
    groups: Vec<ChatGroup>,
    membership: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
struct ChatGroup {
    id: String,
    name: String,
    colour: GroupColour,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum GroupColour {
    Blue,
    Teal,
    Violet,
    Orange,
    Rose,
    Green,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[cfg_attr(feature = "typescript", derive(ts_rs::TS), ts(export))]
pub enum GroupEdit {
    Save {
        id: Option<String>,
        name: String,
        colour: GroupColour,
    },
    Delete {
        id: String,
        count: usize,
    },
    Move {
        chat: String,
        from: Option<String>,
        to: Option<String>,
    },
}

fn stale() -> StoreError {
    StoreError::Invalid("stale".into())
}

pub fn catalogue(dir: &Path, edit: Option<GroupEdit>) -> Result<ChatGroups, StoreError> {
    let _writer = crate::file_lock::hold(&FILE.path(dir));
    let mut data = FILE.try_load(dir)?;
    let before = data.membership.len();
    data.membership
        .retain(|id, _| conversation_path(dir, id).is_ok_and(|p| p.exists()));
    if edit.is_some() || before != data.membership.len() {
        if let Some(edit) = edit {
            data.apply(dir, edit)?;
        }
        FILE.save(dir, &data)?;
    }
    Ok(data)
}

impl ChatGroups {
    fn apply(&mut self, dir: &Path, edit: GroupEdit) -> Result<(), StoreError> {
        match edit {
            GroupEdit::Save { id, name, colour } => {
                let name = name.trim().to_owned();
                if name.is_empty()
                    || self.groups.iter().any(|g| {
                        Some(&g.id) != id.as_ref() && g.name.to_lowercase() == name.to_lowercase()
                    })
                {
                    return Err(StoreError::Invalid("group-name".into()));
                }
                if let Some(id) = id {
                    let group = self
                        .groups
                        .iter_mut()
                        .find(|g| g.id == id)
                        .ok_or_else(stale)?;
                    group.name = name;
                    group.colour = colour;
                } else {
                    self.groups.push(ChatGroup {
                        id: format!("{:032x}", rand::random::<u128>()),
                        name,
                        colour,
                    });
                }
            }
            GroupEdit::Delete { id, count } => {
                let i = self
                    .groups
                    .iter()
                    .position(|g| g.id == id)
                    .ok_or_else(stale)?;
                if self.membership.values().filter(|v| **v == id).count() != count {
                    return Err(stale());
                }
                self.groups.remove(i);
                self.membership.retain(|_, v| *v != id);
            }
            GroupEdit::Move { chat, from, to } => {
                if self.membership.get(&chat) != from.as_ref()
                    || !conversation_path(dir, &chat)?.is_file()
                {
                    return Err(stale());
                }
                if let Some(id) = to {
                    if !self.groups.iter().any(|g| g.id == id) {
                        return Err(stale());
                    }
                    self.membership.insert(chat, id);
                } else {
                    self.membership.remove(&chat);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chat_groups_survive_reload_without_touching_chat_data() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let mut c = Conversation::new("chat".into(), Some("p".into()), None);
        c.tags.push("tag".into());
        save_conversation(dir, &c).unwrap();
        let bytes = || std::fs::read(conversation_path(dir, "chat").unwrap()).unwrap();
        let original = bytes();
        let save = |name: &str| {
            catalogue(
                dir,
                Some(GroupEdit::Save {
                    id: None,
                    name: name.into(),
                    colour: GroupColour::Blue,
                }),
            )
        };
        let data = save("  Reading ").unwrap();
        let id = data.groups[0].id.clone();
        assert!(save("reading").is_err());
        assert!(save(" ").is_err());
        let assign = || {
            catalogue(
                dir,
                Some(GroupEdit::Move {
                    chat: c.id.clone(),
                    from: None,
                    to: Some(id.clone()),
                }),
            )
        };
        assign().unwrap();
        assert!(assign().is_err());
        let reload = catalogue(dir, None).unwrap();
        assert_eq!(reload.groups[0].name, "Reading");
        assert_eq!(reload.membership["chat"], id);
        catalogue(
            dir,
            Some(GroupEdit::Save {
                id: Some(id.clone()),
                name: "Later".into(),
                colour: GroupColour::Rose,
            }),
        )
        .unwrap();
        catalogue(
            dir,
            Some(GroupEdit::Delete {
                id: id.clone(),
                count: 1,
            }),
        )
        .unwrap();
        assert!(assign().is_err());
        assert!(catalogue(dir, None).unwrap().membership.is_empty());
        assert_eq!(bytes(), original);
        let next = save("Next").unwrap().groups.remove(0);
        catalogue(
            dir,
            Some(GroupEdit::Move {
                chat: c.id.clone(),
                from: None,
                to: Some(next.id),
            }),
        )
        .unwrap();
        delete_conversation(dir, "chat").unwrap();
        assert!(FILE.try_load(dir).unwrap().membership.is_empty());
    }
}
