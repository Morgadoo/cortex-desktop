//! Best-effort compatibility checks, not a sandbox. The agent still controls routing.
//! Never read login stores, dotenv files or project-controlled configuration. Refuse
//! ambiguous overrides instead of attempting to reproduce each adapter's precedence.
use super::{Choice, Path};
use std::io::ErrorKind;

fn absent(dir: &Path, names: &[&str]) -> bool {
    names.iter().all(|name| {
        std::fs::symlink_metadata(dir.join(name)).is_err_and(|e| e.kind() == ErrorKind::NotFound)
    })
}

fn allows(choice: Choice, home: &Path, cwd: Option<&Path>) -> bool {
    let (login, settings): (&[&str], &[&str]) = match choice {
        Choice::Login => return false,
        Choice::Anthropic | Choice::Local => (
            &[".claude/.credentials.json"],
            &[".claude/settings.json", ".claude/settings.local.json"],
        ),
        Choice::Gemini => (
            &[".gemini/oauth_creds.json", ".gemini/google_accounts.json"],
            &[".gemini/settings.json", ".gemini/.env", ".env"],
        ),
        // Codex loads .env before its settings, so it can name another server.
        Choice::Openai => (
            &[".codex/auth.json"],
            &[".codex/config.toml", ".codex/.env"],
        ),
    };
    home.is_absolute()
        && absent(home, login)
        && absent(home, settings)
        && cwd.is_none_or(|dir| {
            dir.is_absolute()
                && dir
                    .ancestors()
                    .take_while(|d| *d != home)
                    .all(|d| absent(d, settings))
        })
}

pub(super) fn compatible(choice: Choice, cwd: Option<&Path>) -> bool {
    let Some(home) = dirs::home_dir() else {
        return false;
    };
    // On Windows a Unix-style wrapper may consult HOME instead of USERPROFILE.
    if std::env::var_os("HOME").is_some_and(|p| Path::new(&p) != home) {
        return false;
    }
    allows(choice, &home, cwd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_logins_or_project_overrides_block_only_the_affected_adapter() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let project = home.join("project");
        let cwd = project.join("child");
        std::fs::create_dir_all(&cwd).unwrap();
        for (choice, name) in [
            (Choice::Gemini, ".gemini/settings.json"),
            (Choice::Anthropic, ".claude/settings.local.json"),
            (Choice::Local, ".claude/settings.json"),
            (Choice::Openai, ".codex/config.toml"),
            (Choice::Openai, ".codex/.env"),
        ] {
            let path = project.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            assert!(allows(choice, &home, Some(&cwd)));
            std::fs::write(&path, "fixture").unwrap();
            assert!(allows(choice, &home, None));
            assert!(!allows(choice, &home, Some(&cwd)));
            std::fs::remove_file(path).unwrap();
        }
        std::fs::create_dir(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex/auth.json"), "fixture").unwrap();
        assert!(!allows(Choice::Openai, &home, None));
        assert!(allows(Choice::Local, &home, Some(&cwd)));
    }
}
