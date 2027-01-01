//! Where a command that pushes sends the work, for its card and again after the yes (change
//! `push-card-says-where`).

use std::path::Path;

use cortex_kernel::approval::code_auto::{self as reader, Push};

use super::facts::{self, Call};
use super::Place;
use crate::chat::code;
use crate::chat::turn::scope::current::Current;

/// The addresses that `call` pushes to, without credentials; none of them where Cortex cannot
/// tell, and `None` for what does not push. Git is asked as for the app's own pushes: it starts
/// no program of the repository's, fetches nothing and uses no network.
pub(super) async fn to(call: &Call<'_>, now: &Current, place: Place) -> Option<Vec<String>> {
    let remote = match reader::pushes(&facts::as_connector(call.tool), call.input) {
        Push::Nowhere => return None,
        Push::To(remote) if place == Place::Host && !git_is_told() => remote,
        // Isolated, Git does not see the person's settings.
        _ => return Some(Vec::new()),
    };
    // A command left running starts in the chat's folder, whatever it says.
    let workdir = call.input["workdir"].as_str();
    let workdir = workdir.filter(|_| call.tool.connector_id.as_deref() == Some("bash"));
    let workdir = workdir.unwrap_or_default().to_string();
    let dir = facts::starts_in(now).map(|root| root.join(workdir));
    let read = tokio::task::spawn_blocking(move || addresses(&dir?.canonicalize().ok()?, remote));
    Some(read.await.ok().flatten().unwrap_or_default())
}

/// Whether the variables of the app, which the command does not get, or the secrets of the agent,
/// which the app's Git does not get, say where Git finds its settings.
fn git_is_told() -> bool {
    let places = ["CONFIG", "DIR", "WORK_TREE"];
    let own = std::env::vars_os().any(|(name, _)| {
        let name = name.to_string_lossy();
        name.starts_with("GIT_") && places.iter().any(|place| name.contains(place))
    });
    let homes = ["HOME", "USERPROFILE", "XDG_CONFIG_HOME", "PATH"];
    let secrets = crate::chat::vault::current();
    own || (secrets.iter()).any(|(name, _)| name.starts_with("GIT_") || homes.contains(&&**name))
}

fn addresses(dir: &Path, remote: Option<String>) -> Option<Vec<String>> {
    let name = remote.or_else(|| code::push_remote(dir).ok())?;
    if code::pushes_elsewhere(dir, &name) {
        return None;
    }
    let to = code::push_addresses(dir, &name, Some("HEAD"), &str::to_string).ok()?;
    to.iter().all(|at| is_plain(at)).then_some(to)
}

/// Whether an address says where it leads, with no program in it (`name::address`), nothing that
/// does not show and nothing that may be a password still.
fn is_plain(at: &str) -> bool {
    let at = at.strip_prefix('\t').unwrap_or(at);
    let letter = |c: char| c.is_ascii_alphanumeric() || "+-.".contains(c);
    let program = at
        .split_once("::")
        .is_some_and(|(name, _)| name.chars().all(letter));
    let named = at.contains('@') && !at.starts_with(['/', '.']);
    let unseen =
        at.contains(char::is_control) || cortex_tools::hidden_text::contains_hidden(&at.into());
    !program && !named && !unseen
}

/// The addresses as they are shown and kept: what follows a `?` and what looks like a key are
/// left out, and seen to be.
pub(super) fn said(to: &[String]) -> Vec<String> {
    let cut = |at: &String| match at.split_once('?') {
        Some((at, _)) => format!("{at}?…"),
        None => at.clone(),
    };
    let masked = |at: String| crate::chat::remote_approval::masked(&at);
    to.iter().map(cut).map(masked).collect()
}
