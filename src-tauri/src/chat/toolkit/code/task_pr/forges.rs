//! The forges' own programs (`gh`, `glab`): which ones to run, and one run of them.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use super::{Forge, POLL_MIN};
use crate::chat::egress::{Pass, Purpose};
use crate::chat::error::ChatError;

/// The forge CLIs to run; tests point them at scripts.
#[derive(Clone)]
pub(crate) struct Forges {
    pub gh: String,
    pub glab: String,
    /// Asked before each run of one, for what nobody asked for ([`Forges::by_itself`]).
    pub may: Option<(Pass, String)>,
}

impl Default for Forges {
    fn default() -> Self {
        Self {
            gh: "gh".into(),
            glab: "glab".into(),
            may: None,
        }
    }
}

impl Forges {
    /// For what the app reads by itself about `url`: nothing with Private on.
    pub(crate) fn by_itself(config_dir: &Path, url: &str) -> Self {
        let pass = Pass::new(config_dir, Purpose::Connector);
        Self {
            may: Some((pass, url.into())),
            ..Self::default()
        }
    }

    /// When to look again after waiting `wait`, while the gate lets nothing be read: that says nothing
    /// of the forge.
    pub(crate) fn paused(&self, wait: Duration) -> Option<Duration> {
        let (pass, url) = self.may.as_ref()?;
        pass.check(url).is_err().then(|| wait.max(POLL_MIN))
    }

    pub(super) fn program(&self, forge: Forge) -> &str {
        match forge {
            Forge::Github => &self.gh,
            Forge::Gitlab => &self.glab,
        }
    }

    pub(super) fn installed(&self, forge: Forge) -> bool {
        cli(self, forge, Path::new("."), &["--version"]).is_ok()
    }
}

/// Runs a forge CLI in `dir`, never waiting on a prompt; its output, or its error message.
pub(in crate::chat::toolkit::code) fn cli(
    forges: &Forges,
    forge: Forge,
    dir: &Path,
    args: &[&str],
) -> Result<String, ChatError> {
    if let Some((pass, url)) = &forges.may {
        pass.check(url)?;
    }
    let program = forges.program(forge);
    let mut command = super::super::pull_requests::forge(program, dir);
    command
        .args(args)
        .stdin(Stdio::null())
        .env("GH_PROMPT_DISABLED", "1")
        .env("GH_NO_UPDATE_NOTIFIER", "1")
        .env("GLAB_NO_PROMPT", "1")
        .env("NO_COLOR", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    // A program just written (a test's script, a CLI being updated) can be briefly busy.
    let mut tries = 0;
    let out = loop {
        match command.output() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => break other.map_err(|e| ChatError::Invalid(format!("{program}: {e}")))?,
        }
    };
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(ChatError::Invalid(if out.stderr.trim_ascii().is_empty() {
            format!("{program} failed.")
        } else {
            super::super::said(program, &out.stderr, None)
        }))
    }
}
