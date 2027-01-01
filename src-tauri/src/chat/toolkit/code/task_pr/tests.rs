//! Task PRs against temporary repositories, a local bare remote and fake `gh` scripts.

use super::*;
use crate::chat::code::testing::{out, sh, World};
use crate::chat::code::{resting, TaskActivity};

fn pr(state: PrState, checks: &[CheckState]) -> TaskPr {
    let checks: Vec<Check> = checks
        .iter()
        .enumerate()
        .map(|(i, s)| Check {
            name: format!("c{i}"),
            state: *s,
            url: String::new(),
        })
        .collect();
    TaskPr {
        forge: Forge::Github,
        number: 1,
        url: String::new(),
        title: String::new(),
        state,
        ci: ci_of(&checks),
        checks,
        head: None,
        checked_at: Utc::now(),
    }
}

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

#[test]
fn ci_of_takes_the_checks_together() {
    use CheckState::*;
    assert_eq!(pr(PrState::Open, &[]).ci, CiState::None);
    assert_eq!(pr(PrState::Open, &[Passed, Skipped]).ci, CiState::Passing);
    assert_eq!(pr(PrState::Open, &[Passed, Pending]).ci, CiState::Running);
    assert_eq!(pr(PrState::Open, &[Running, Failed]).ci, CiState::Failing);
}

#[test]
fn polling_backs_off_resets_on_change_and_stops_when_terminal() {
    use CheckState::*;
    let running = pr(PrState::Open, &[Running]);
    // The first read, then the same answer again and again: 10, 20, 40… up to 5 minutes.
    let mut delay = next_poll(None, None, Some(&running));
    assert_eq!(delay, Some(POLL_MIN));
    let mut seen = Vec::new();
    for _ in 0..7 {
        delay = next_poll(delay, Some(&running), Some(&running));
        seen.push(delay.unwrap().as_secs());
    }
    assert_eq!(
        seen,
        [20, 40, 80, 160, 300, 300, 300],
        "running checks keep polling at most"
    );
    // Something changed: back to the shortest wait.
    let more = pr(PrState::Open, &[Running, Passed]);
    assert_eq!(
        next_poll(Some(secs(160)), Some(&running), Some(&more)),
        Some(POLL_MIN)
    );
    // Terminal: failing, passing, merged, closed.
    for done in [
        pr(PrState::Open, &[Failed]),
        pr(PrState::Open, &[Passed]),
        pr(PrState::Merged, &[Running]),
        pr(PrState::Closed, &[]),
    ] {
        assert_eq!(next_poll(Some(secs(20)), Some(&running), Some(&done)), None);
    }
    // No checks at all: give up once the wait is longest.
    let bare = pr(PrState::Open, &[]);
    assert_eq!(
        next_poll(Some(secs(160)), Some(&bare), Some(&bare)),
        Some(POLL_MAX)
    );
    assert_eq!(next_poll(Some(POLL_MAX), Some(&bare), Some(&bare)), None);
    // A read that failed backs off, and stops at the longest wait.
    assert_eq!(
        next_poll(Some(secs(20)), Some(&running), None),
        Some(secs(40))
    );
    assert_eq!(next_poll(Some(POLL_MAX), Some(&running), None), None);
}

#[test]
fn a_drafted_body_lists_a_submodule_as_one_file() {
    let Some(w) = World::new(false) else {
        return;
    };
    let task = w.task(&w.add(), "Newer library");
    let dir = Path::new(&task.worktree);
    // Not checked out here: Git has the commit it is at, and an empty folder.
    std::fs::create_dir(dir.join("lib")).unwrap();
    let entry = format!("160000,{},lib", "1".repeat(40));
    sh(dir, &["update-index", "--add", "--cacheinfo", &entry]);
    sh(dir, &["commit", "-qm", "Add lib"]);
    let body = || draft(&w.config, &task.id, &w.no_forges()).unwrap().body;
    assert!(body().contains("1 file changed, +1 −0\n- `lib` (submodule, +1 −0)"));
    w.commit(dir, "a.txt", "one\n", "Shorter");
    let body = body();
    for line in [
        "2 files changed",
        "- `a.txt` (+0 −2)",
        "- `lib` (submodule, ",
    ] {
        assert!(body.contains(line), "{line} in {body}");
    }
}

#[test]
fn a_drafted_body_lists_the_commits_and_files() {
    let Some(w) = World::new(false) else {
        return;
    };
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let dir = Path::new(&task.worktree);
    std::fs::write(dir.join("a.txt"), "one\n2\nthree\nfour\n").unwrap();
    w.commit(dir, "login.html", "<form>\n</form>\n", "Add the login form");
    w.commit(dir, "login.css", "form{}\n", "Style the login form");
    std::fs::write(dir.join("notes.txt"), "draft").unwrap();
    let d = draft(&w.config, &task.id, &w.no_forges()).unwrap();
    assert_eq!(d.title, "Add a login page");
    assert_eq!(
        (d.branch.as_str(), d.base.as_str()),
        (task.branch.as_str(), "main")
    );
    assert_eq!((d.commits, d.uncommitted), (2, 1));
    assert_eq!(d.route, PrRoute::Local, "no remote: no PR, a local merge");
    assert!(d.body.starts_with("Add a login page.\n"));
    let at = |s: &str| {
        d.body
            .find(s)
            .unwrap_or_else(|| panic!("{s} in {}", d.body))
    };
    assert!(
        at("Add the login form") < at("Style the login form"),
        "oldest first"
    );
    assert!(d.body.contains("3 files changed, +5 −1"), "{}", d.body);
    for line in [
        "- `a.txt` (+2 −1)",
        "- `login.html` (+2 −0)",
        "- `login.css` (+1 −0)",
    ] {
        assert!(d.body.contains(line), "{line} in {}", d.body);
    }
    assert!(d.body.contains(&format!("`{}`", task.branch)));
    assert!(
        !d.body.contains("notes.txt"),
        "uncommitted files are not in the PR"
    );
}

#[test]
fn routes_follow_the_remote_and_the_installed_clis() {
    let Some(w) = World::new(true) else {
        return;
    };
    let none = w.no_forges();
    assert_eq!(route(None, &none), PrRoute::Local);
    assert_eq!(
        route(Some("https://github.com/me/app.git"), &none),
        PrRoute::Browser
    );
    #[cfg(unix)]
    {
        let gh = w.script("gh", "exit 0");
        let only_gh = Forges {
            gh: gh.to_string_lossy().into_owned(),
            glab: none.glab.clone(),
            may: None,
        };
        assert_eq!(
            route(Some("https://github.com/me/app.git"), &only_gh),
            PrRoute::Forge
        );
        // A GitLab host needs glab.
        assert_eq!(
            route(Some("git@gitlab.com:me/app.git"), &only_gh),
            PrRoute::Browser
        );
        // Any other host (self-hosted, a path) tries both.
        assert_eq!(
            route(Some(w.remote.to_str().unwrap()), &only_gh),
            PrRoute::Forge
        );
    }
    let repo = w.add();
    let task = w.task(&repo, "Fix it");
    let d = draft(&w.config, &task.id, &none).unwrap();
    assert_eq!(d.route, PrRoute::Browser);
}

/// A fake `gh` next to its state: `pr.json` is what `pr view` prints, `merged.json` what it
/// prints after `pr merge`; every call is logged to `gh.log`.
#[cfg(unix)]
fn fake_gh(w: &World) -> Forges {
    let gh = w.script(
        "gh",
        r#"dir=$(dirname "$0")
printf '%s\n' "$*" >> "$dir/gh.log"
case "$1 $2" in
  "--version "*) echo "gh version 9" ;;
  "pr create") echo "Creating pull request"; echo "https://github.com/me/app/pull/12" ;;
  "pr view") cat "$dir/pr.json" ;;
  "pr merge") cp "$dir/merged.json" "$dir/pr.json" ;;
  "run view") i=1; while [ $i -le 100 ]; do echo "log line $i"; i=$((i+1)); done ;;
  *) exit 1 ;;
esac"#,
    );
    Forges {
        gh: gh.to_string_lossy().into_owned(),
        glab: "/nonexistent/glab".into(),
        may: None,
    }
}

#[cfg(unix)]
fn pr_json(state: &str, checks: &str, head: &str) -> String {
    format!(
        r#"{{"number":12,"title":"Add a login page","url":"https://github.com/me/app/pull/12","state":"{state}","isDraft":false,"reviewDecision":"","statusCheckRollup":[{checks}],"headRefOid":"{head}"}}"#
    )
}

#[cfg(unix)]
#[test]
fn a_pr_is_pushed_opened_polled_fixed_and_merged_through_gh() {
    let Some(w) = World::new(true) else {
        return;
    };
    let tools = fake_gh(&w);
    let gh_log = || std::fs::read_to_string(w.base.path().join("gh.log")).unwrap();
    let state = w.base.path().join("pr.json");
    let running = r#"{"name":"lint","status":"IN_PROGRESS","conclusion":"","detailsUrl":"https://github.com/me/app/actions/runs/5/job/99"}"#;
    std::fs::write(&state, pr_json("OPEN", running, "")).unwrap();
    let repo = w.add();
    let task = w.task(&repo, "Add a login page");
    let dir = Path::new(&task.worktree);
    w.commit(dir, "login.html", "<form>", "Add the login form");
    let tip = out(dir, &["rev-parse", "HEAD"]);

    let opened = open_pr(
        &w.config,
        &task.id,
        "Add a login page",
        "The body.\n\nMore.",
        w.to(),
        &tools,
    )
    .unwrap();
    // The branch reached the remote, and the PR is the task's.
    assert_eq!(
        out(
            &w.remote,
            &[
                "--git-dir=.",
                "rev-parse",
                &format!("refs/heads/{}", task.branch)
            ]
        ),
        tip
    );
    let pr = opened.task.pr.clone().expect("recorded");
    assert_eq!(
        (pr.number, pr.state, pr.ci),
        (12, PrState::Open, CiState::Running)
    );
    assert_eq!(
        opened.url.as_deref(),
        Some("https://github.com/me/app/pull/12")
    );
    assert!(gh_log().contains(&format!(
        "pr create --head {} --base main --title Add a login page --body The body.",
        task.branch
    )));
    assert_eq!(
        resting(&opened.task),
        TaskActivity::PrOpen {
            ci: CiState::Running
        }
    );
    // A second PR for the same task is refused.
    assert!(open_pr(&w.config, &task.id, "Again", "", w.to(), &tools).is_err());

    // The check fails: refreshing says so, and "Corrigir CI" carries its log's end.
    let failed = r#"{"name":"lint","status":"COMPLETED","conclusion":"FAILURE","detailsUrl":"https://github.com/me/app/actions/runs/5/job/99"}"#;
    std::fs::write(&state, pr_json("OPEN", failed, "")).unwrap();
    let task = refresh_pr(&w.config, &task.id, &tools).unwrap();
    assert_eq!(
        resting(&task),
        TaskActivity::PrOpen {
            ci: CiState::Failing
        }
    );
    let failures = ci_failures(&w.config, &task.id, &tools).unwrap();
    assert_eq!((failures.number, failures.checks.len()), (12, 1));
    let check = &failures.checks[0];
    assert_eq!(check.name, "lint");
    let tail = check.log.as_deref().unwrap();
    assert!(
        tail.ends_with("log line 100") && tail.starts_with("log line 21\n"),
        "the last 80 lines"
    );
    assert!(gh_log().contains("run view --job 99 --log-failed"));

    // Merged with squash: the PR's head is what the task records as merged.
    std::fs::write(dir.join("pending.txt"), "edit").unwrap();
    assert!(
        crate::chat::code::merge_task(&w.config, &task.id, MergeMethod::Squash, &tools, &tip)
            .is_err()
    );
    assert!(!gh_log().contains("pr merge"));
    std::fs::remove_file(dir.join("pending.txt")).unwrap();
    std::fs::write(
        w.base.path().join("merged.json"),
        pr_json("MERGED", failed, &tip),
    )
    .unwrap();
    let task = merge_pr(&w.config, &task.id, MergeMethod::Squash, &tools, "abc123").unwrap();
    assert!(gh_log().contains("pr merge 12 --squash --match-head-commit abc123"));
    let merged = task.merged.clone().unwrap();
    assert_eq!(
        (merged.via, merged.commit.as_str(), merged.into.as_str()),
        (MergeVia::Forge, tip.as_str(), "main")
    );
    assert_eq!(resting(&task), TaskActivity::Merged);
    assert!(
        merge_pr(&w.config, &task.id, MergeMethod::Squash, &tools, "abc123").is_err(),
        "no open PR left"
    );
}

#[cfg(unix)]
#[test]
fn without_a_working_cli_the_branch_is_pushed_and_nothing_is_recorded() {
    let Some(w) = World::new(true) else {
        return;
    };
    let failing = w.script(
        "gh",
        r#"[ "$1" = "--version" ] && exit 0; echo "not signed in" >&2; exit 1"#,
    );
    let tools = Forges {
        gh: failing.to_string_lossy().into_owned(),
        glab: "/nonexistent/glab".into(),
        may: None,
    };
    let repo = w.add();
    let task = w.task(&repo, "Fix it");
    let dir = Path::new(&task.worktree);
    w.commit(dir, "f.txt", "f", "Fix");
    let opened = open_pr(&w.config, &task.id, "Fix it", "", w.to(), &tools).unwrap();
    assert!(opened.task.pr.is_none());
    assert_eq!(
        opened.note,
        Some(crate::chat::code::said(&tools.gh, b"not signed in", None))
    );
    assert!(!out(
        &w.remote,
        &[
            "--git-dir=.",
            "rev-parse",
            &format!("refs/heads/{}", task.branch)
        ]
    )
    .is_empty());
    assert_eq!(unpushed_of(&w.config, &task.id), 0);
    w.commit(dir, "g.txt", "g", "More");
    assert_eq!(unpushed_of(&w.config, &task.id), 1);
    push(&w.config, &task.id, w.to()).unwrap();
    assert_eq!(unpushed_of(&w.config, &task.id), 0);
}

#[test]
fn pr_numbers_job_ids_and_log_tails() {
    assert_eq!(number_in("https://github.com/me/app/pull/12"), Some(12));
    assert_eq!(
        number_in("https://gitlab.com/g/app/-/merge_requests/7/"),
        Some(7)
    );
    assert_eq!(number_in("https://github.com/me/app"), None);
    assert_eq!(
        job_id("https://github.com/me/app/actions/runs/5/job/99?pr=1"),
        Some("99")
    );
    assert_eq!(job_id("https://ci.example.com/build/3"), None);
    let long: String = (0..10).map(|_| "x".repeat(1000) + "\n").collect();
    assert_eq!(log_tail(&long).chars().count(), LOG_CHARS);
}

#[cfg(unix)]
#[test]
fn a_merge_request_goes_through_glab_when_gh_is_missing() {
    let Some(w) = World::new(true) else {
        return;
    };
    let glab = w.script(
        "glab",
        r#"dir=$(dirname "$0")
printf '%s\n' "$*" >> "$dir/glab.log"
case "$1 $2" in
  "--version "*) echo "glab 1" ;;
  "mr create") echo "https://gitlab.example.com/g/app/-/merge_requests/7" ;;
  "mr view") cat "$dir/mr.json" ;;
  "mr merge") sed 's/"opened"/"merged"/' "$dir/mr.json" > "$dir/mr2.json"; mv "$dir/mr2.json" "$dir/mr.json" ;;
  *) exit 1 ;;
esac"#,
    );
    let tools = Forges {
        gh: "/nonexistent/gh".into(),
        glab: glab.to_string_lossy().into_owned(),
        may: None,
    };
    std::fs::write(
        w.base.path().join("mr.json"),
        r#"{"iid":7,"title":"Fix it","web_url":"https://gitlab.example.com/g/app/-/merge_requests/7","state":"opened","head_pipeline":{"status":"running","web_url":"https://gl/p"},"sha":"abc"}"#,
    )
    .unwrap();
    let repo = w.add();
    let task = w.task(&repo, "Fix it");
    w.commit(Path::new(&task.worktree), "f.txt", "f", "Fix");
    let opened = open_pr(&w.config, &task.id, "Fix it", "Body", w.to(), &tools).unwrap();
    let pr = opened.task.pr.unwrap();
    assert_eq!(
        (pr.forge, pr.number, pr.ci),
        (Forge::Gitlab, 7, CiState::Running)
    );
    let task = merge_pr(&w.config, &task.id, MergeMethod::Squash, &tools, "abc123").unwrap();
    let log = std::fs::read_to_string(w.base.path().join("glab.log")).unwrap();
    assert!(log.contains("mr create --source-branch"), "{log}");
    assert!(
        log.contains("mr merge 7 --yes --squash --sha abc123"),
        "{log}"
    );
    assert_eq!(task.merged.unwrap().commit, "abc");
}

/// The watcher's own Forges: a look at the PR that falls after Private was turned on is not made.
#[cfg(unix)]
#[test]
fn a_watched_pr_is_not_read_once_private_is_on() {
    let Some(w) = World::new(true) else {
        return;
    };
    let tools = fake_gh(&w);
    let log = || std::fs::read_to_string(w.base.path().join("gh.log")).unwrap();
    std::fs::write(w.base.path().join("pr.json"), pr_json("OPEN", "", "")).unwrap();
    let repo = w.add();
    let task = w.task(&repo, "Add a page");
    w.commit(Path::new(&task.worktree), "a.html", "<p>", "Add it");
    open_pr(&w.config, &task.id, "Add a page", "", w.to(), &tools).unwrap();
    let watching = Forges {
        may: Forges::by_itself(&w.config, "https://github.com/me/app/pull/12").may,
        ..tools
    };
    refresh_pr(&w.config, &task.id, &watching).unwrap();
    let before = log();
    crate::chat::egress::set_private(&w.config, true);
    let why = refresh_pr(&w.config, &task.id, &watching).unwrap_err();
    assert!(why.to_string().starts_with("[privado-blocked:connector]"));
    assert_eq!(log(), before);
    // It looks again after the same wait, also after the longest one.
    assert_eq!(watching.paused(Duration::ZERO), Some(POLL_MIN));
    assert_eq!(watching.paused(POLL_MAX), Some(POLL_MAX));
    crate::chat::egress::set_private(&w.config, false);
    assert_eq!(watching.paused(POLL_MAX), None);
    refresh_pr(&w.config, &task.id, &watching).unwrap();
}

/// The branch of a task on `origin`, which has a second address for pushes.
#[test]
fn a_push_goes_only_to_the_addresses_the_person_was_shown() {
    let Some(w) = World::new(true) else { return };
    let other = w.base.path().canonicalize().unwrap().join("other.git");
    sh(&w.repo, &["init", "-q", "--bare", other.to_str().unwrap()]);
    let task = w.task(&w.add(), "Fix it");
    let dir = Path::new(&task.worktree);
    w.commit(dir, "f.txt", "f", "Fix");
    let branch = format!("refs/heads/{}", task.branch);
    let has = |at: &Path| !out(at, &["--git-dir=.", "for-each-ref", &branch]).is_empty();
    let tools = w.no_forges();
    let ui_text = &str::to_string;
    // Git reads from one address and pushes to another.
    let instead = format!("url.{}.pushInsteadOf", other.display());
    sh(&w.repo, &["config", &instead, w.remote.to_str().unwrap()]);
    let asks = |said: ChatError, to: &[&Path]| {
        let to: Vec<_> = to.iter().map(|at| at.to_str().unwrap()).collect();
        assert_eq!(String::from(said), format!("[push-to]\n{}", to.join("\n")));
        assert!(!has(&other) && !has(&w.remote));
    };
    let ask = |to| push_agreed(&w.config, &task.id, to, false).unwrap_err();
    asks(ask(None), &[&other]);
    asks(ask(Some(w.to())), &[&other]);
    asks(push(&w.config, &task.id, w.to()).unwrap_err(), &[&other]);
    let opened = open_pr(&w.config, &task.id, "Fix it", "", w.to(), &tools);
    asks(opened.unwrap_err(), &[&other]);
    for to in [None, Some(w.to())] {
        let opened = super::super::open_pull_request(&task.worktree, "Fix it", to, ui_text);
        asks(opened.unwrap_err(), &[&other]);
    }
    // All of them, in the order that Git takes.
    sh(&w.repo, &["config", "--unset", &instead]);
    for at in [&w.remote, &other] {
        let at = at.to_str().unwrap();
        sh(
            &w.repo,
            &["remote", "set-url", "--add", "--push", "origin", at],
        );
    }
    asks(ask(Some(w.to())), &[&w.remote, &other]);
    let both = vec![w.to().remove(0), other.to_str().unwrap().into()];
    push(&w.config, &task.id, both).unwrap();
    assert!(has(&other) && has(&w.remote));
}

#[test]
fn an_address_is_shown_without_its_password() {
    let Some(w) = World::new(true) else { return };
    let task = w.task(&w.add(), "Fix it");
    let url = "https://me:secret@h.invalid/x.git";
    sh(&w.repo, &["remote", "set-url", "--push", "origin", url]);
    let said = push_agreed(&w.config, &task.id, None, false).unwrap_err();
    assert_eq!(String::from(said), "[push-to]\nhttps://h.invalid/x.git");
}

/// Git takes a group of remotes with that name before the remote itself.
#[test]
fn a_group_in_place_of_the_remote_is_refused() {
    let Some(w) = World::new(true) else { return };
    let task = w.task(&w.add(), "Fix it");
    w.commit(Path::new(&task.worktree), "f.txt", "f", "Fix");
    let other = w.base.path().join("other.git");
    sh(&w.repo, &["init", "-q", "--bare", other.to_str().unwrap()]);
    sh(
        &w.repo,
        &["remote", "add", "other", other.to_str().unwrap()],
    );
    sh(&w.repo, &["config", "remotes.origin", "other"]);
    let said = push(&w.config, &task.id, w.to()).unwrap_err();
    assert!(String::from(said).contains("remotes.origin"));
    assert_eq!(out(&other, &["--git-dir=.", "for-each-ref"]), "");
}

/// A question that Git cannot answer is not a repository with nowhere to push to.
#[test]
fn an_address_that_cannot_be_read_is_an_error() {
    let Some(w) = World::new(false) else { return };
    let none = agreed(&w.repo, Some(Vec::new()), None, &str::to_string);
    assert_eq!(none.unwrap(), Vec::<String>::new());
    std::fs::write(w.repo.join(".git/config"), "[broken\n").unwrap();
    let said = agreed(&w.repo, Some(Vec::new()), None, &str::to_string);
    let said = String::from(said.unwrap_err());
    assert!(!said.contains("[push-to]"), "{said}");
}

/// A chat's pull request asks with the same question, before it makes a branch.
#[test]
fn a_chat_s_pull_request_changes_nothing_before_the_person_agreed() {
    let Some(w) = World::new(true) else { return };
    let dir = w.repo.to_str().unwrap();
    let before = out(&w.repo, &["for-each-ref"]);
    for to in [None, Some(vec!["elsewhere".to_string()])] {
        let asked = super::super::open_pull_request(dir, "Fix it", to, &str::to_string);
        assert!(String::from(asked.unwrap_err()).starts_with("[push-to]"));
        assert_eq!(out(&w.repo, &["for-each-ref"]), before);
        assert_eq!(out(&w.repo, &["symbolic-ref", "HEAD"]), "refs/heads/main");
    }
}

/// White space at the end is part of an address, so the question has it.
#[test]
fn an_address_keeps_the_white_space_at_its_end() {
    let Some(w) = World::new(true) else { return };
    for end in [" ", "\t", "\r"] {
        let at = format!("/srv/a{end}");
        sh(&w.repo, &["config", "remote.origin.url", &at]);
        let asked = agreed(&w.repo, None, None, &str::to_string).unwrap_err();
        assert_eq!(String::from(asked), format!("[push-to]\n{at}"));
    }
}

/// In a clone without every file (`--filter`), Git gets the others from the server when it needs
/// them. Nothing asks for them before the person agreed to a push.
#[test]
fn nothing_is_fetched_before_the_person_agreed_to_a_push() {
    let Some(w) = World::new(true) else { return };
    let root = w.base.path().canonicalize().unwrap();
    let from = format!("file://{}", w.remote.display());
    for allow in ["uploadpack.allowFilter", "uploadpack.allowAnySHA1InWant"] {
        sh(&w.remote, &["--git-dir=.", "config", allow, "true"]);
    }
    w.commit(&w.repo, "a.txt", "two\n", "second");
    sh(&w.repo, &["push", "-q", "origin", "main"]);
    std::fs::remove_dir_all(&w.repo).unwrap();
    let here = w.repo.to_str().unwrap();
    sh(&root, &["clone", "-q", "--filter=blob:none", &from, here]);
    sh(&w.repo, &["config", "user.name", "Ana"]);
    sh(&w.repo, &["config", "user.email", "ana@example.com"]);
    let task = w.task(&w.add(), "Fix it");
    let dir = Path::new(&task.worktree);
    w.commit(dir, "a.txt", "three\n", "Fix");
    let missing = || {
        let all = ["rev-list", "--objects", "--all", "--missing=print"];
        let all = out(dir, &all);
        all.lines().filter(|line| line.starts_with('?')).count()
    };
    let asks = |lacks: usize| {
        assert_eq!(missing(), lacks);
        draft(&w.config, &task.id, &w.no_forges()).unwrap();
        assert_eq!(missing(), lacks, "for the draft");
        let said = push_agreed(&w.config, &task.id, None, false).unwrap_err();
        assert_eq!(missing(), lacks, "for the question");
        String::from(said)
    };
    assert_eq!(asks(1), format!("[push-to]\n{from}"));
    // Somebody else goes on with the branch: only the last of their files comes with a pull.
    sh(dir, &["push", "-q", "origin", &task.branch]);
    let other = root.join("other");
    let there = other.to_str().unwrap();
    sh(&root, &["clone", "-q", "-b", &task.branch, &from, there]);
    w.commit(&other, "b.txt", "old\n", "Theirs");
    w.commit(&other, "b.txt", "new\n", "Theirs again");
    sh(&other, &["push", "-q"]);
    sh(dir, &["pull", "-q", "--ff-only", "origin", &task.branch]);
    asks(2);
}
