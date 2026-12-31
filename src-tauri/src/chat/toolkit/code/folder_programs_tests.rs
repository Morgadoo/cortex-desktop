//! The app starts only programs that Git has of its own or the person's settings name, and says
//! what it left out, with nothing lost.

use super::testing::{out, sh, World};
use super::*;
use std::path::PathBuf;

/// The repository with a filter for `*.txt` that only its own settings name, which notes in
/// `ran` that it started. Its files are as committed.
fn with_a_filter(w: &World) -> PathBuf {
    std::fs::write(w.repo.join(".gitattributes"), "*.txt filter=own\n").unwrap();
    sh(&w.repo, &["add", "."]);
    sh(&w.repo, &["commit", "-qm", "attributes"]);
    let ran = w.base.path().join("ran");
    for part in ["clean", "smudge"] {
        let program = format!("echo {part} >> {}; cat", ran.display());
        sh(
            &w.repo,
            &["config", &format!("filter.own.{part}"), &program],
        );
    }
    ran
}

const LEFT_OUT: &str = "Cortex does not run the filter “own”";

#[test]
fn a_commit_says_which_filter_was_left_out() {
    let Some(w) = World::new(false) else { return };
    let ran = with_a_filter(&w);
    std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
    let dir = w.repo.to_str().unwrap();
    assert!(changes(dir).unwrap().diff.contains("+changed"));
    let before = out(&w.repo, &["rev-parse", "HEAD"]);
    let error = commit_at(dir, "message", "HEAD", &str::to_string).unwrap_err();
    assert!(String::from(error).contains(LEFT_OUT));
    assert_eq!(out(&w.repo, &["rev-parse", "HEAD"]), before);
    // Once the person has it, the commit is made. Here, as a test has no settings of a person:
    // without the filter.
    sh(&w.repo, &["config", "--remove-section", "filter.own"]);
    commit_at(dir, "message", "HEAD", &str::to_string).unwrap();
    assert!(!ran.exists());
}

#[test]
fn a_merge_that_needs_the_filter_moves_nothing() {
    let Some(w) = World::new(false) else { return };
    let ran = with_a_filter(&w);
    sh(
        &w.repo,
        &["config", "--rename-section", "filter.own", "filter.later"],
    );
    let task = w.task(&w.add(), "Better lines");
    let tree = Path::new(&task.worktree);
    std::fs::write(tree.join("new.md"), "new\n").unwrap();
    w.commit(tree, "a.txt", "changed\n", "lines");
    sh(
        &w.repo,
        &["config", "--rename-section", "filter.later", "filter.own"],
    );
    let before = out(&w.repo, &["rev-parse", "HEAD"]);
    let error = integration::merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap_err();
    assert!(String::from(error).contains(LEFT_OUT));
    assert_eq!(out(&w.repo, &["rev-parse", "HEAD"]), before);
    let text = std::fs::read_to_string(w.repo.join("a.txt")).unwrap();
    assert_eq!(text, "one\ntwo\nthree\n");
    assert!(!w.repo.join("new.md").exists() && !ran.exists());
    // With nothing left out, it goes ahead.
    sh(&w.repo, &["config", "--remove-section", "filter.own"]);
    integration::merge_locally(&w.config, &task.id, MergeMethod::Merge).unwrap();
    let text = std::fs::read_to_string(w.repo.join("a.txt")).unwrap();
    assert_eq!(text, "changed\n");
}

#[test]
fn what_asks_the_forge_starts_no_program_of_the_folder() {
    let Some(w) = World::new(false) else { return };
    let ran = with_a_filter(&w);
    std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
    // As `gh` does, it starts Git by itself.
    let gh = w.script(
        "gh",
        r#"git status --porcelain > /dev/null; git config filter.own.clean > ../asked
echo '{"number": 1, "title": "t", "url": "u", "state": "OPEN"}'"#,
    );
    let dir = w.repo.to_str().unwrap();
    // A script just written can be busy for a moment, as another test starts a program.
    let asked = (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(20));
        pull_requests::pr_status_with(dir, gh.to_str().unwrap(), "/nonexistent/glab").is_some()
    });
    assert!(asked);
    assert_eq!(
        std::fs::read_to_string(w.repo.with_file_name("asked")).unwrap(),
        "\n"
    );
    assert!(!ran.exists());
}

/// A submodule has settings of its own, and storing the folder around it uses none of them.
#[test]
fn storing_a_folder_leaves_its_submodules_alone() {
    let Some(w) = World::new(false) else { return };
    let root = w.base.path().canonicalize().unwrap();
    let (top, part) = (root.join("whole"), root.join("whole/part"));
    let main = w.repo.to_str().unwrap();
    w.commit(&w.repo, "b.txt", "b\n", "second");
    sh(&root, &["clone", "-q", main, "whole"]);
    let file = ["-c", "protocol.file.allow=always"];
    let add = [&file[..], &["submodule", "-q", "add", main, "part"]].concat();
    sh(&top, &add);
    sh(&top, &["commit", "-qm", "submodule"]);

    let ran = root.join("ran");
    let clean = format!("echo ran >> {}; cat", ran.display());
    sh(&part, &["config", "filter.own.clean", &clean]);
    let attributes = top.join(".git/modules/part/info/attributes");
    std::fs::create_dir_all(attributes.parent().unwrap()).unwrap();
    std::fs::write(attributes, "*.txt filter=own\n").unwrap();
    // As long as the one it replaces, so only reading it tells them apart.
    std::fs::write(part.join("a.txt"), "ONE\ntwo\nthree\n").unwrap();
    let edited = std::fs::File::options()
        .write(true)
        .open(part.join("a.txt"));
    let then = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    edited.unwrap().set_modified(then).unwrap();

    let last = out(&part, &["rev-parse", "HEAD"]);
    // Isolated or not.
    let whole = format!("[cortex]\n\tunconfined = {}\n", top.display());
    let person = root.join("gitconfig");
    cortex_machines::task_shell::PERSON.set(Some(person.clone()));
    for settings in ["", &whole] {
        std::fs::write(&person, settings).unwrap();
        sh(&part, &["update-ref", "HEAD", "HEAD^"]);
        let at = out(&part, &["rev-parse", "HEAD"]);
        assert_ne!(at, last);
        let tree = checkpoints::capture(&top).unwrap();
        let stored = out(&top, &["ls-tree", &tree, "part"]);
        assert_eq!(stored, format!("160000 commit {at}\tpart"));

        sh(&part, &["update-ref", "HEAD", &last]);
        std::fs::write(top.join("a.txt"), format!("{settings}changed\n")).unwrap();
        commit_at(top.to_str().unwrap(), "changed", "HEAD", &str::to_string).unwrap();
        assert!(!ran.exists());
    }
    // Git by itself does.
    sh(&top, &["add", "-A"]);
    assert!(ran.exists());
}

#[test]
fn a_task_refused_for_a_filter_leaves_no_branch() {
    let Some(w) = World::new(false) else { return };
    with_a_filter(&w);
    let repo = w.add();
    let error = create_task(
        &w.config,
        &w.worktrees,
        &w.approved,
        &repo.id,
        "Better lines",
    )
    .unwrap_err();
    assert!(String::from(error).contains(LEFT_OUT));
    assert_eq!(out(&w.repo, &["branch", "--list", "cortex/*"]), "");
}

#[cfg(unix)]
#[test]
fn a_merge_is_signed_when_the_settings_ask_for_it() {
    let Some(w) = World::new(false) else { return };
    let key = w.base.path().join("key");
    let made = std::process::Command::new("ssh-keygen")
        .args(["-q", "-t", "ed25519", "-N", "", "-f"])
        .arg(&key)
        .status();
    let Ok(true) = made.map(|s| s.success()) else {
        return;
    };
    let ran = w.base.path().join("ran");
    let other = w.script("sign", &format!("echo ran >> {}; exit 1", ran.display()));
    for (name, value) in [
        ("commit.gpgSign", "true"),
        ("gpg.format", "ssh"),
        ("user.signingKey", key.to_str().unwrap()),
        // Named by the repository only, so not started.
        ("gpg.ssh.program", other.to_str().unwrap()),
    ] {
        sh(&w.repo, &["config", name, value]);
    }
    let repo = w.add();
    for (title, method) in [("one", MergeMethod::Merge), ("two", MergeMethod::Squash)] {
        let task = w.task(&repo, title);
        let file = format!("{title}.md");
        std::fs::write(Path::new(&task.worktree).join(&file), "new\n").unwrap();
        commit_at(&task.worktree, "work", "HEAD", &str::to_string).unwrap();
        integration::merge_locally(&w.config, &task.id, method).unwrap();
        let commit = out(&w.repo, &["cat-file", "commit", "HEAD"]);
        assert!(commit.contains("gpgsig "), "{title}: {commit}");
    }
    assert!(!ran.exists());
}

/// A branch that holds more than the task's base is somebody's work.
#[test]
fn only_a_branch_with_nothing_of_its_own_is_taken_back() {
    let Some(w) = World::new(false) else { return };
    let main = out(&w.repo, &["branch", "--show-current"]);
    sh(&w.repo, &["branch", "cortex/empty"]);
    sh(&w.repo, &["switch", "-qc", "cortex/kept"]);
    w.commit(&w.repo, "b.txt", "b\n", "work");
    sh(&w.repo, &["switch", "-q", &main]);
    for branch in ["cortex/empty", "cortex/kept", "cortex/absent"] {
        workspace::take_back_branch(&w.repo, branch, &main);
    }
    let left = ["branch", "--list", "--format=%(refname:short)", "cortex/*"];
    assert_eq!(out(&w.repo, &left), "cortex/kept");
}

#[test]
fn the_advice_about_a_filter_is_in_the_person_s_language() {
    let Some(w) = World::new(false) else { return };
    w.commit(
        &w.repo,
        ".gitattributes",
        "*.txt filter=own\n",
        "attributes",
    );
    let repo = w.add();
    let task = w.task(&repo, "Older task");
    let tree = Path::new(&task.worktree);
    for part in ["clean", "smudge"] {
        sh(&w.repo, &["config", &format!("filter.own.{part}"), "cat"]);
    }
    std::fs::write(tree.join("a.txt"), "again\n").unwrap();
    crate::chat::ui_language::remember_shown(&w.config, "pt");
    let theirs = "O Cortex não executa o filtro “own”";
    let point = checkpoints::make_point(&w.config, &task.conversations[0], None).unwrap_err();
    let point = String::from(point);
    assert!(point.contains(theirs), "{point}");
    let new = create_task(&w.config, &w.worktrees, &w.approved, &repo.id, "New one").unwrap_err();
    let new = String::from(new);
    assert!(new.contains(theirs), "{new}");
}

/// A project with a setting that brings more under `condition`: a filter and a program that signs,
/// which note in `ran` that they started. `isolated`: whether its files are read in a view.
fn with_a_condition(condition: &str, isolated: bool) -> Option<(World, std::path::PathBuf)> {
    let w = World::new(false)?;
    let root = w.base.path().canonicalize().unwrap();
    let ran = root.join("ran");
    let script = |name: &str, body: &str| {
        let path = root.join(name);
        cortex_machines::testing::program(&path, &format!("#!/bin/sh\n{body}\n"));
        path.display().to_string()
    };
    let program = script("program", &format!("echo ran >> '{}'; cat", ran.display()));
    let sign = script(
        "sign",
        "cat > /dev/null; echo '[GNUPG:] SIG_CREATED D 1 8 00 1 X' >&2\n\
         printf -- '-----BEGIN PGP SIGNATURE-----\\n\\nYQ==\\n-----END PGP SIGNATURE-----\\n'",
    );
    w.commit(&w.repo, ".gitattributes", "*.txt filter=own\n", "rules");
    let more = format!(
        "[commit]\n\tgpgSign = true\n[gpg]\n\tprogram = {program}\n[filter \"own\"]\n\t\
         clean = \"{program}; echo filtered\"\n\tsmudge = {program}\n\
         [core]\n\tsshCommand = {program}\n"
    );
    std::fs::write(w.repo.join(".git/more"), more).unwrap();
    let key = format!("includeIf.{condition}.path");
    sh(&w.repo, &["config", &key, "more"]);
    let whole = match isolated {
        true => String::new(),
        false => format!(
            "[cortex]\n\tunconfined = {}\n",
            w.repo.canonicalize().unwrap().display()
        ),
    };
    let person = root.join("gitconfig");
    std::fs::write(&person, format!("{whole}[gpg]\n\tprogram = {sign}\n")).unwrap();
    cortex_machines::task_shell::PERSON.set(Some(person));
    Some((w, ran))
}

/// A commit is made with an empty folder in place of the files, for which a condition can hold.
#[test]
fn a_commit_starts_no_program_of_a_condition() {
    for isolated in [true, false] {
        let Some((w, ran)) = with_a_condition("worktree:**/.tmp*", isolated) else {
            return;
        };
        std::fs::write(w.repo.join("a.txt"), "changed\n").unwrap();
        let dir = w.repo.to_str().unwrap();
        commit_at(dir, "changed", "HEAD", &str::to_string).unwrap();
        assert!(!ran.exists(), "isolated: {isolated}");
        // Signed as the settings of that folder ask, with the person's program.
        assert!(out(&w.repo, &["cat-file", "commit", "HEAD"]).contains("BEGIN PGP"));
        assert_eq!(out(&w.repo, &["show", "HEAD:a.txt"]), "changed");
        cortex_machines::task_shell::PERSON.set(None);
    }
}

/// A task has its own branch and Git folder, for which other settings can count.
#[test]
fn a_task_s_files_are_written_by_no_program_of_a_condition() {
    for condition in ["gitdir:**/worktrees/**", "onbranch:cortex/**"] {
        let Some((w, ran)) = with_a_condition(condition, false) else {
            return;
        };
        let repo = w.add();
        let task = create_task(&w.config, &w.worktrees, &w.approved, &repo.id, "Lines");
        assert!(!ran.exists(), "{condition}");
        let said = String::from(task.unwrap_err());
        assert!(said.contains(LEFT_OUT), "{condition}: {said}");
        assert_eq!(out(&w.repo, &["branch", "--list", "cortex/*"]), "");
        let left = out(&w.repo, &["worktree", "list", "--porcelain"]);
        assert_eq!(left.matches("worktree ").count(), 1, "{left}");
        cortex_machines::task_shell::PERSON.set(None);
    }
}

/// A commit is made with an empty folder in place of the files, and says who made it as Git does
/// in the folder itself.
#[test]
fn a_commit_has_the_name_that_counts_in_its_folder() {
    let Some(w) = World::new(false) else { return };
    let root = w.base.path().canonicalize().unwrap();
    let who = |name: &str| {
        let file = root.join(name);
        let text = format!("[user]\n\tname = {name}\n\temail = {name}@example.invalid\n");
        std::fs::write(&file, text).unwrap();
        file.display().to_string()
    };
    let (mine, other) = (who("mine"), who("other"));
    let top = w.repo.canonicalize().unwrap();
    for key in ["user.name", "user.email"] {
        let _ = std::process::Command::new("git")
            .args(["config", "--unset-all", key])
            .current_dir(&w.repo)
            .status();
    }
    let person = root.join("gitconfig");
    cortex_machines::task_shell::PERSON.set(Some(person.clone()));
    let commit = |text: &str| {
        std::fs::write(w.repo.join("a.txt"), text).unwrap();
        commit_at(w.repo.to_str().unwrap(), "changed", "HEAD", &str::to_string).unwrap();
        out(&w.repo, &["log", "-1", "--format=%an <%ae> %cn <%ce>"])
    };
    let expected = "mine <mine@example.invalid> mine <mine@example.invalid>";
    for condition in ["gitdir", "worktree"] {
        let at = top.display();
        let settings = match condition {
            "gitdir" => format!("[includeIf \"gitdir:{at}/\"]\n\tpath = {mine}\n"),
            _ => format!("[includeIf \"worktree:{at}\"]\n\tpath = {mine}\n"),
        };
        std::fs::write(&person, settings).unwrap();
        assert_eq!(commit(condition), expected, "{condition}");
    }
    // Nor does the project change it for that folder only.
    let key = "includeIf.worktree:**/.tmp??????.path";
    sh(&w.repo, &["config", key, &other]);
    assert_eq!(commit("again"), expected);
    cortex_machines::task_shell::PERSON.set(None);
}

/// The files of Git LFS cannot be written without it, and what stops it is named.
#[test]
fn a_task_refused_for_a_setting_says_which() {
    let Some(w) = World::new(false) else { return };
    w.commit(&w.repo, ".gitattributes", "*.txt filter=lfs\n", "rules");
    sh(
        &w.repo,
        &["config", "filter.lfs.smudge", "git-lfs smudge -- %f"],
    );
    sh(
        &w.repo,
        &["config", "filter.lfs.clean", "git-lfs clean -- %f"],
    );
    let key = "http.https://me:secret@h.invalid/.sslCert";
    sh(&w.repo, &["config", key, "x"]);
    let repo = w.add();
    let task = create_task(&w.config, &w.worktrees, &w.approved, &repo.id, "Lines");
    let said = String::from(task.unwrap_err());
    assert!(
        said.contains("http.<…>.sslcert, which can change"),
        "{said}"
    );
    assert!(
        said.contains("git config --global") && !said.contains("secret"),
        "{said}"
    );
    assert_eq!(out(&w.repo, &["branch", "--list", "cortex/*"]), "");
}
