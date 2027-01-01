//! Session-only consent. The window can choose a supported profile, never a secret
//! name, environment variable, endpoint or command. No key is cached in ChatState.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::process::{Child, Command};

use crate::chat::error::ChatError;
use crate::chat::{acp, agent_cli, local_models, providers, ChatState};

mod config;
mod consent;
#[cfg(target_os = "linux")]
mod image;
use consent::Grants;
pub(crate) use consent::{settings, Change, Reply};
#[cfg(target_os = "linux")]
pub(super) use image::Copy as ProgramCopy;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Login,
    Anthropic,
    Gemini,
    Openai,
    Local,
}

impl Choice {
    fn cloud(self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Anthropic => Some(("anthropic", "ANTHROPIC_API_KEY")),
            Self::Gemini => Some(("gcp.gemini", "GEMINI_API_KEY")),
            Self::Openai => Some(("openai", "CODEX_API_KEY")),
            Self::Local | Self::Login => None,
        }
    }
}

// Match the full model reference. A custom ACP command may shadow a discovered ID.
fn compatible(reference: &str) -> &'static [Choice] {
    use Choice::*;
    match reference {
        "agentcli/claude-code" => &[Anthropic, Local],
        "acp/claude-code" => &[Anthropic],
        "agentcli/gemini" | "acp/gemini" => &[Gemini],
        "agentcli/codex" => &[Openai],
        _ => &[],
    }
}

/// The agent's name for the person. The program and its ACP adapter share it, and the page tells
/// them apart in words. It is only shown: a grant stays bound to the reference.
fn shown_name(reference: &str) -> &str {
    let name = agent_cli::find(reference)
        .map(|c| c.name)
        .or_else(|| acp::known_name(reference))
        .unwrap_or(reference);
    name.strip_suffix(" (ACP)").unwrap_or(name)
}

fn known_program(dir: &Path, reference: &str) -> Option<PathBuf> {
    if let Some(cli) = agent_cli::find(reference) {
        return agent_cli::program(cli).ok();
    }
    let agent = acp::find(dir, reference).filter(|a| a.detected)?;
    acp::program(&agent).ok()
}

fn unavailable() -> ChatError {
    ChatError::Invalid("Agent provider unavailable. Check access in Code.".into())
}

#[derive(PartialEq, Eq)]
struct Identity {
    path: PathBuf,
    digest: [u8; 32],
    #[cfg(target_os = "linux")]
    source: image::Stamp,
}

fn canonical(program: &Path) -> Result<PathBuf, ChatError> {
    if !program.is_absolute() || !program.is_file() {
        return Err(unavailable());
    }
    let path = program.canonicalize().map_err(|_| unavailable())?;
    // The approval dialog must be able to display the exact canonical target.
    let display = path.to_str().ok_or_else(unavailable)?;
    if display
        .chars()
        .any(|c| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
    {
        return Err(unavailable());
    }
    // CreateProcess can append .exe to a bare name. Verify the actual target only.
    #[cfg(windows)]
    if !path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe") || ext.eq_ignore_ascii_case("cmd"))
    {
        return Err(unavailable());
    }
    Ok(path)
}

fn identity(program: &Path) -> Result<Identity, ChatError> {
    let path = canonical(program)?;
    #[cfg(target_os = "linux")]
    let (mut file, source) = image::open(&path).map_err(|_| unavailable())?;
    #[cfg(not(target_os = "linux"))]
    let mut file = std::fs::File::open(&path).map_err(|_| unavailable())?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|_| unavailable())?;
    #[cfg(target_os = "linux")]
    source.check(&file, &path).map_err(|_| unavailable())?;
    Ok(Identity {
        path,
        digest: hash.finalize().into(),
        #[cfg(target_os = "linux")]
        source,
    })
}

#[derive(PartialEq, Eq)]
struct Grant {
    choice: Choice,
    program: Identity,
    server: Option<Server>,
}

// llama-server generates a new random key for every start, including crash recovery.
// The fingerprint distinguishes restarts even if the model and port stay the same.
#[derive(PartialEq, Eq)]
struct Server {
    model: String,
    origin: String,
    fingerprint: [u8; 32],
}

impl Server {
    fn identify((model, url, key): (String, String, String)) -> Option<(Self, String)> {
        let key = credential(Some(key)).ok()?;
        let server = Self {
            model,
            origin: origin(&url)?,
            fingerprint: Sha256::digest(key.as_bytes()).into(),
        };
        Some((server, key))
    }

    fn current() -> Option<Self> {
        Self::identify(local_models::serving()?).map(|(server, _)| server)
    }

    fn key_for(&self, running: Option<(String, String, String)>) -> Result<String, ChatError> {
        running
            .and_then(Self::identify)
            .filter(|(current, _)| current == self)
            .map(|(_, key)| key)
            .ok_or_else(unavailable)
    }
}

#[derive(Default)]
struct ProviderEdits(Arc<tokio::sync::Mutex<()>>);

/// A replacement key needs fresh consent. Prevent new grants while the keychain and
/// provider settings are being updated, including when only one write succeeds.
pub(in crate::chat) async fn editing_provider(
    state: &ChatState,
    vendor: &str,
) -> Result<tokio::sync::OwnedMutexGuard<()>, ChatError> {
    let edits = state.part::<ProviderEdits>();
    let guard = edits.0.clone().lock_owned().await;
    let grants = state.part::<Grants>();
    let mut session = grants.lock().map_err(|_| unavailable())?;
    session.pending = None;
    session
        .active
        .retain(|_, grant| grant.choice.cloud().is_none_or(|(v, _)| v != vendor));
    Ok(guard)
}

fn enabled(file: &providers::ProvidersFile, vendor: &str) -> bool {
    !file.profiles.private
        && file
            .providers
            .get(vendor)
            .is_some_and(|p| p.enabled && p.has_key && p.base_url.is_none())
}

// Intentionally neither Debug nor Serialize. Only one credential lives for one turn.
pub(in crate::chat) struct Access {
    dir: PathBuf,
    grants: Arc<Grants>,
    reference: String,
    grant: Arc<Grant>,
    key: String,
    _hold: Option<local_models::gpu::Hold>,
}

fn origin(url: &str) -> Option<String> {
    let port = url
        .strip_prefix("http://127.0.0.1:")?
        .strip_suffix("/v1")?
        .parse::<u16>()
        .ok()?;
    let origin = format!("http://127.0.0.1:{port}");
    (port != 0 && url == format!("{origin}/v1")).then_some(origin)
}

fn credential(value: Option<String>) -> Result<String, ChatError> {
    value
        .filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_graphic()))
        .ok_or_else(unavailable)
}

/// Configure Claude's Messages client for the already running chat server. It adds
/// `/v1/messages` itself. Never supply a cloud key alongside a local token.
fn local_environment(cmd: &mut Command, model: &str, origin: &str, key: &str) {
    cmd.env("ANTHROPIC_BASE_URL", origin)
        .env("ANTHROPIC_MODEL", model)
        .env("ANTHROPIC_AUTH_TOKEN", key)
        .env("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1");
}

pub(in crate::chat) async fn resolve(
    state: &ChatState,
    dir: &Path,
    reference: &str,
    program: &Path,
    eligible: bool,
) -> Result<Option<Access>, ChatError> {
    resolve_with(state, dir, reference, program, eligible, providers::own_key).await
}

async fn resolve_with<F: std::future::Future<Output = Result<Option<String>, ChatError>>>(
    state: &ChatState,
    dir: &Path,
    reference: &str,
    program: &Path,
    eligible: bool,
    load: impl FnOnce(&'static str) -> F,
) -> Result<Option<Access>, ChatError> {
    let grants = state.part::<Grants>();
    let grant = grants
        .lock()
        .map_err(|_| unavailable())?
        .active
        .get(reference)
        .cloned();
    let Some(grant) = grant else { return Ok(None) };
    if !eligible
        || !compatible(reference).contains(&grant.choice)
        || known_program(dir, reference).as_deref() != Some(program)
        || !config::compatible(grant.choice, None)
    {
        return Err(unavailable());
    }
    let (key, hold) = if grant.choice == Choice::Local {
        if providers::load(dir).profiles.private {
            return Err(unavailable());
        }
        let server = grant.server.as_ref().ok_or_else(unavailable)?;
        let hold = local_models::turn_hold(Some(&server.model)).ok_or_else(unavailable)?;
        let key = server.key_for(local_models::serving())?;
        (key, Some(hold))
    } else {
        let (vendor, _) = grant.choice.cloud().ok_or_else(unavailable)?;
        if !enabled(&providers::load(dir), vendor) {
            return Err(unavailable());
        }
        let key = load(vendor).await.map_err(|_| unavailable())?;
        (credential(key)?, None)
    };
    Ok(Some(Access {
        dir: dir.into(),
        grants,
        reference: reference.into(),
        grant,
        key,
        _hold: hold,
    }))
}

pub(super) struct Verified<'a> {
    access: &'a Access,
    #[cfg(target_os = "linux")]
    image: image::Image,
    #[cfg(target_os = "linux")]
    discovered: PathBuf,
}

impl Verified<'_> {
    pub(super) fn command(&self) -> Command {
        let path = &self.access.grant.program.path;
        #[cfg(target_os = "linux")]
        {
            self.image.command(path)
        }
        #[cfg(not(target_os = "linux"))]
        Command::new(path)
    }

    pub(super) fn spawn(self, cmd: Command) -> Result<super::AgentChild, ChatError> {
        let child = self.access.spawn(&self, cmd)?;
        Ok(super::AgentChild {
            child,
            #[cfg(target_os = "linux")]
            _image: Some(self.image.copy),
        })
    }
}

impl Access {
    /// CLI and ACP can share an executable. Recheck the driver, including the adapter's
    /// fixed arguments, before preparing the approved executable for launch.
    pub(super) async fn verified_program(
        &self,
        program: &Path,
        driver: &super::Driver<'_>,
        args: &[String],
    ) -> Result<Verified<'_>, ChatError> {
        let matches = match driver {
            super::Driver::Cli(cli) => agent_cli::find(&self.reference)
                .is_some_and(|known| known.id == cli.id && known.output == cli.output),
            super::Driver::Acp => {
                acp::find(&self.dir, &self.reference).is_some_and(|a| a.detected && a.args == args)
            }
        };
        if !matches || args.iter().any(|arg| arg.contains(&self.key)) {
            return Err(unavailable());
        }
        // A bundled CLI can be hundreds of MB. Keep hashing off the async executor.
        let path = program.to_owned();
        let grant = self.grant.clone();
        #[cfg(target_os = "linux")]
        let verification = tokio::task::spawn_blocking(move || {
            if canonical(&path)? != grant.program.path {
                return Err(unavailable());
            }
            image::Image::capture(&grant.program).map_err(|_| unavailable())
        });
        #[cfg(not(target_os = "linux"))]
        let verification = tokio::task::spawn_blocking(move || identity(&path));
        let verified = verification.await.map_err(|_| unavailable())??;
        #[cfg(not(target_os = "linux"))]
        if verified != grant.program {
            return Err(unavailable());
        }
        if known_program(&self.dir, &self.reference).as_deref() != Some(program) {
            return Err(unavailable());
        }
        Ok(Verified {
            access: self,
            #[cfg(target_os = "linux")]
            image: verified,
            #[cfg(target_os = "linux")]
            discovered: program.to_owned(),
        })
    }

    fn spawn(&self, _verified: &Verified<'_>, mut cmd: Command) -> Result<Child, ChatError> {
        if !config::compatible(self.grant.choice, cmd.as_std().get_current_dir()) {
            return Err(unavailable());
        }
        if let Some(local) = &self.grant.server {
            if providers::load(&self.dir).profiles.private
                || Server::current().as_ref() != Some(local)
            {
                return Err(unavailable());
            }
            local_environment(&mut cmd, &local.model, &local.origin, &self.key);
        } else {
            let (vendor, name) = self.grant.choice.cloud().ok_or_else(unavailable)?;
            if !enabled(&providers::load(&self.dir), vendor) {
                return Err(unavailable());
            }
            cmd.env(name, &self.key);
        }
        // Serialize revocation with every spawn, including a failed resume's second try.
        let grants = self.grants.lock().map_err(|_| unavailable())?;
        if !grants
            .active
            .get(&self.reference)
            .is_some_and(|g| Arc::ptr_eq(g, &self.grant))
        {
            return Err(unavailable());
        }
        #[cfg(target_os = "linux")]
        {
            if canonical(&_verified.discovered)? != self.grant.program.path {
                return Err(unavailable());
            }
            _verified
                .image
                .check(&self.grant.program, &cmd)
                .map_err(|_| unavailable())?;
            image::Image::start(&mut cmd).map_err(|_| unavailable())
        }
        #[cfg(not(target_os = "linux"))]
        {
            if cmd.as_std().get_program() != self.grant.program.path.as_os_str() {
                return Err(unavailable());
            }
            cmd.spawn().map_err(|_| unavailable())
        }
    }

    pub(in crate::chat::models) fn check(&self, text: &str) -> Result<(), ChatError> {
        if text.contains(&self.key) {
            Err(unavailable())
        } else {
            Ok(())
        }
    }

    pub(in crate::chat::models) fn check_json(
        &self,
        value: &serde_json::Value,
    ) -> Result<(), ChatError> {
        use serde_json::Value;
        match value {
            Value::String(s) => self.check(s),
            Value::Array(a) => a.iter().try_for_each(|v| self.check_json(v)),
            Value::Object(o) => o.iter().try_for_each(|(k, v)| {
                self.check(k)?;
                self.check_json(v)
            }),
            _ => Ok(()),
        }
    }

    /// Delay just a possible prefix of the key across adjacent protocol chunks.
    pub(in crate::chat::models) fn filter(
        &self,
        pending: &mut String,
        text: &str,
    ) -> Result<String, ChatError> {
        pending.push_str(text);
        self.check(pending)?;
        let keep = (1..=pending.len().min(self.key.len() - 1))
            .rev()
            .find(|&n| pending.ends_with(&self.key[..n]))
            .unwrap_or(0);
        Ok(pending.drain(..pending.len() - keep).collect())
    }
}

#[cfg(test)]
mod tests;
