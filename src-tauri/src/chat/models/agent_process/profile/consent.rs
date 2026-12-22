//! Only the latest preview can be confirmed. Never take a path, model, endpoint or
//! digest from the caller. Hashing happens on the command's blocking worker.
use super::*;
use std::time::{Duration, Instant};
use uuid::Uuid;

pub(super) type Grants = Mutex<Session>;

#[derive(Default)]
pub(super) struct Session {
    pub(super) active: BTreeMap<String, Arc<Grant>>,
    pub(super) pending: Option<Pending>,
}

pub(super) struct Pending {
    selection: Uuid,
    issued: Instant,
    reference: String,
    grant: Grant,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub(crate) enum Change {
    Prepare { reference: String, choice: Choice },
    Confirm { selection: Uuid },
    Cancel { selection: Uuid },
    Revoke { reference: String },
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum Reply {
    Rows(Vec<Row>),
    Preview {
        selection: Uuid,
        reference: String,
        name: String,
        choice: Choice,
        path: PathBuf,
        model: Option<String>,
    },
}

#[derive(Serialize)]
pub(crate) struct Row {
    pub(super) reference: String,
    pub(super) name: String,
    pub(super) choice: Choice,
    pub(super) model: Option<String>,
    pub(super) options: Vec<Choice>,
}

fn available(file: &providers::ProvidersFile, choice: Choice, server: Option<&Server>) -> bool {
    let ready = match choice.cloud() {
        Some((vendor, _)) => enabled(file, vendor),
        None => choice == Choice::Local && !file.profiles.private && server.is_some(),
    };
    ready && config::compatible(choice, None)
}

fn candidate(dir: &Path, reference: &str, choice: Choice) -> Result<Grant, ChatError> {
    if !compatible(reference).contains(&choice) {
        return Err(unavailable());
    }
    let discovered = known_program(dir, reference).ok_or_else(unavailable)?;
    let program = identity(&discovered)?;
    // Discovery or a symlink can change while a large executable is being read.
    if known_program(dir, reference).as_ref() != Some(&discovered)
        || discovered.canonicalize().ok().as_ref() != Some(&program.path)
    {
        return Err(unavailable());
    }
    let server = (choice == Choice::Local).then(Server::current).flatten();
    if !available(&providers::load(dir), choice, server.as_ref()) {
        return Err(unavailable());
    }
    Ok(Grant {
        choice,
        program,
        server,
    })
}

impl Session {
    fn preview(&mut self, reference: String, grant: Grant) -> Result<Reply, ChatError> {
        if self.active.contains_key(&reference) {
            return Err(unavailable());
        }
        let selection = Uuid::new_v4();
        let reply = Reply::Preview {
            selection,
            reference: reference.clone(),
            name: shown_name(&reference).into(),
            choice: grant.choice,
            path: grant.program.path.clone(),
            model: grant.server.as_ref().map(|s| s.model.clone()),
        };
        self.pending = Some(Pending {
            selection,
            issued: Instant::now(),
            reference,
            grant,
        });
        Ok(reply)
    }

    fn selected(&self, selection: Uuid) -> Result<&Pending, ChatError> {
        self.pending
            .as_ref()
            .filter(|p| p.selection == selection && p.issued.elapsed() < Duration::from_secs(300))
            .ok_or_else(unavailable)
    }

    fn confirm(
        &mut self,
        selection: Uuid,
        current: Result<Grant, ChatError>,
    ) -> Result<(), ChatError> {
        self.selected(selection)?;
        let pending = self.pending.take().ok_or_else(unavailable)?;
        if current? != pending.grant || self.active.contains_key(&pending.reference) {
            return Err(unavailable());
        }
        self.active
            .insert(pending.reference, Arc::new(pending.grant));
        Ok(())
    }
}

/// Listing choices does not access the keychain, run any agent or start a model.
pub(crate) fn settings(
    state: &ChatState,
    dir: &Path,
    change: Option<Change>,
) -> Result<Reply, ChatError> {
    let grants = state.part::<Grants>();
    let session = || grants.lock().map_err(|_| unavailable());
    let edits = state.part::<ProviderEdits>();
    match change {
        Some(Change::Prepare { reference, choice }) => {
            let _guard = edits.0.try_lock().map_err(|_| unavailable())?;
            let grant = candidate(dir, &reference, choice)?;
            return session()?.preview(reference, grant);
        }
        Some(Change::Confirm { selection }) => {
            let _guard = edits.0.try_lock().map_err(|_| unavailable())?;
            let (reference, choice) = {
                let session = session()?;
                let p = session.selected(selection)?;
                (p.reference.clone(), p.grant.choice)
            };
            // Keep revocation and spawns responsive during the second hash. A revoke
            // or cancellation during that hash also invalidates the final check.
            let current = candidate(dir, &reference, choice);
            session()?.confirm(selection, current)?;
        }
        Some(Change::Cancel { selection }) => {
            let mut session = session()?;
            if session
                .pending
                .as_ref()
                .is_some_and(|p| p.selection == selection)
            {
                session.pending = None;
            }
        }
        Some(Change::Revoke { reference }) => {
            let mut session = session()?;
            session.pending = None;
            session.active.remove(&reference);
        }
        None => {}
    }
    let file = providers::load(dir);
    let server = Server::current();
    let mut rows = BTreeMap::new();
    for model in super::super::available(dir) {
        let reference = model.reference;
        if compatible(&reference).is_empty() || known_program(dir, &reference).is_none() {
            continue;
        }
        let options = compatible(&reference)
            .iter()
            .copied()
            .filter(|&choice| available(&file, choice, server.as_ref()))
            .collect();
        rows.insert(
            reference.clone(),
            Row {
                name: shown_name(&reference).into(),
                reference,
                choice: Choice::Login,
                model: None,
                options,
            },
        );
    }
    // Keep stale grants visible and revocable. Never silently fall back to sign-in.
    for (reference, grant) in &session()?.active {
        let row = rows.entry(reference.clone()).or_insert_with(|| Row {
            reference: reference.clone(),
            name: shown_name(reference).into(),
            choice: Choice::Login,
            model: None,
            options: vec![],
        });
        row.choice = grant.choice;
        row.model = grant.server.as_ref().map(|s| s.model.clone());
        if grant.choice == Choice::Local && grant.server != server {
            row.options.clear();
        }
    }
    // An agent's program and its adapter stay next to each other.
    let mut rows: Vec<Row> = rows.into_values().collect();
    rows.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Reply::Rows(rows))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REF: &str = "agentcli/claude-code";
    const INSTANCE: &str = "synthetic-server-token";

    fn local(model: &str, port: u16, key: &str) -> Grant {
        let endpoint = (
            model.into(),
            format!("http://127.0.0.1:{port}/v1"),
            key.into(),
        );
        Grant {
            choice: Choice::Local,
            program: Identity {
                path: PathBuf::from("fixture"),
                digest: [3; 32],
                #[cfg(target_os = "linux")]
                source: Default::default(),
            },
            server: Some(Server::identify(endpoint).unwrap().0),
        }
    }

    fn preview(session: &mut Session) -> Uuid {
        let reply = session
            .preview(REF.into(), local("model-a", 8123, INSTANCE))
            .unwrap();
        let json = serde_json::to_value(&reply).unwrap();
        assert_eq!(json["model"], "model-a");
        assert_eq!(json["path"], "fixture");
        assert_eq!(json["choice"], "local");
        assert_eq!(json["reference"], REF);
        assert_eq!(json["name"], "Claude Agent");
        assert_eq!(json.as_object().unwrap().len(), 6);
        assert!(!json.to_string().contains(INSTANCE));
        serde_json::from_value(json["selection"].clone()).unwrap()
    }

    #[test]
    fn every_agent_that_can_get_a_key_has_a_name() {
        for (reference, name) in [
            ("agentcli/claude-code", "Claude Agent"),
            ("acp/claude-code", "Claude Agent"),
            ("agentcli/codex", "Codex"),
            ("agentcli/gemini", "Gemini CLI"),
            ("acp/gemini", "Gemini CLI"),
        ] {
            assert!(!compatible(reference).is_empty());
            assert_eq!(shown_name(reference), name);
        }
    }

    #[test]
    fn expired_or_cross_session_previews_are_rejected() {
        let mut session = Session::default();
        let selection = preview(&mut session);
        assert!(Session::default().selected(selection).is_err());
        session.pending.as_mut().unwrap().issued -= Duration::from_secs(301);
        assert!(session
            .confirm(selection, Ok(local("model-a", 8123, INSTANCE)))
            .is_err());
        assert!(session.active.is_empty());
    }

    #[test]
    fn local_consent_is_bound_to_the_previewed_model_and_server_start() {
        let mut session = Session::default();
        for change in [
            Ok(local("model-b", 8123, INSTANCE)),
            Ok(local("model-a", 8124, INSTANCE)),
            Ok(local("model-a", 8123, "new-instance")),
            Err(unavailable()),
        ] {
            let selection = preview(&mut session);
            assert!(session.confirm(selection, change).is_err());
            assert!(session.active.is_empty());
            assert!(session.selected(selection).is_err());
        }
        let selection = preview(&mut session);
        session
            .confirm(selection, Ok(local("model-a", 8123, INSTANCE)))
            .unwrap();
        let server = session.active[REF].server.as_ref().unwrap();
        let running = |model: &str, key: &str| {
            Some((model.into(), "http://127.0.0.1:8123/v1".into(), key.into()))
        };
        assert!(server.key_for(running("model-a", INSTANCE)).is_ok());
        assert!(server.key_for(None).is_err());
        assert!(server.key_for(running("model-b", INSTANCE)).is_err());
        assert!(server.key_for(running("model-a", "new-instance")).is_err());
    }
}
