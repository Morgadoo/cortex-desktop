//! Isolated commands with a way to the package store, for real under bubblewrap and Podman, and
//! without one. The registry is only here: nothing leaves this computer.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use serde_json::json;
use tokio::time::sleep;

use super::isolation::{prepare, Backends, Places, Request, Told};
use super::stop_tests::{endless, left, only, podman_here, soon, tag};
use super::tests::task_scope;
use super::*;
use crate::chat::packages::stand_in::{relay, StandIn};
use crate::chat::packages::Shop;
use crate::chat::sandbox::bubblewrap;

mod tools_tests;

/// The start of what is told when there is no way.
const UNREACHED: &str = "Packages cannot be fetched";
const FILE: &str = "https://registry.npmjs.org/left/-/left-1.0.0.tgz";

/// Under the user's cache, so that the host's Podman sees the same paths from a toolbox.
fn dir() -> tempfile::TempDir {
    let cache = PathBuf::from(std::env::var("HOME").unwrap()).join(".cache");
    std::fs::create_dir_all(&cache).unwrap();
    tempfile::Builder::new()
        .prefix("cxp-")
        .tempdir_in(cache)
        .unwrap()
}

/// An app with one chat whose folder is a task's.
struct App {
    base: tempfile::TempDir,
    tree: tempfile::TempDir,
    connector: BashConnector,
}

fn app(shop: impl FnOnce(&Path) -> Option<Arc<Shop>>) -> App {
    let (base, tree) = (dir(), dir());
    let places = Places {
        config_dir: base.path().join("config"),
        cache_dir: base.path().join("cache"),
        packages: shop(base.path()),
    };
    let connector = BashConnector {
        places: Some(places),
        ..BashConnector::new(false, Vec::new())
    };
    App {
        base,
        tree,
        connector,
    }
}

impl App {
    async fn run(&self, backends: &Backends, line: &str) -> Value {
        let scope = task_scope(self.tree.path(), Network::Off);
        let input = json!({ "command": line, "timeout": 60_000 });
        let ran = self
            .connector
            .run_task_command_with(input, &scope, backends);
        ran.await.unwrap()
    }

    fn runtime(&self) -> Vec<PathBuf> {
        let entries = std::fs::read_dir(self.base.path().join("r")).unwrap();
        entries.map(|entry| entry.unwrap().path()).collect()
    }
}

fn registry() -> StandIn {
    let registry = StandIn::default();
    registry.npm(
        "left",
        &[("1.0.0", b"what was published"), ("1.1.0", b"bad")],
    );
    registry
}

/// The backends that are here, by name.
fn backends() -> Vec<(&'static str, Backends)> {
    crate::chat::sandbox::here_for_test();
    let bwrap = bubblewrap().map(|bwrap| ("bubblewrap", only(bwrap.clone())));
    let podman = podman_here().map(|podman| ("container", podman));
    bwrap.into_iter().chain(podman).collect()
}

fn notice(out: &Value) -> &str {
    out["notice"].as_str().unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_fetches_by_its_own_way_and_reaches_nothing_else() {
    let Some(relay) = relay() else { return };
    for (name, backends) in backends() {
        let registry = registry();
        let app = app(|base| Some(registry.shop(base, relay.clone())));
        let line = format!(
            "curl -sSf {FILE}; echo; curl -sS {}; echo; \
             curl -sS https://example.com/ && echo OUT; \
             curl -sS --noproxy '*' {FILE} && echo OUT; ls /run/cortex-packages; \
             echo x > /run/cortex-packages/relay && echo OUT; \
             echo x > /run/cortex-packages/ca.pem && echo OUT; git status --short; exit 3",
            FILE.replace("1.0.0", "1.1.0")
        );
        let out = app.run(&backends, &line).await;
        assert_eq!(out["isolation"], name, "{out}");
        assert_eq!(out["exit_code"], 3, "{out}");
        let stdout = out["stdout"].as_str().unwrap();
        assert!(stdout.starts_with("what was published\n"), "{out}");
        assert!(stdout.contains("reported as malicious"), "{out}");
        assert!(stdout.contains("ca.pem\nrelay\nsocket\n"), "{out}");
        assert!(!stdout.contains("OUT"), "{out}");
        let said = notice(&out);
        assert!(
            said.contains("\"left 1.1.0\"") && !said.contains(UNREACHED),
            "{out}"
        );
        // Nothing of it is in the project's folder or anywhere else.
        let made: Vec<_> = std::fs::read_dir(app.tree.path()).unwrap().collect();
        assert!(made.is_empty(), "{made:?}");
        assert_eq!(app.runtime(), [""; 0].map(PathBuf::from));
        assert_eq!(registry.asked().len(), 2);
        // And nobody listens for a command that has ended.
        assert!(soon(|| sockets(app.base.path()).is_empty()).await, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_command_has_a_way_too() {
    let Some(relay) = relay() else { return };
    if !crate::chat::sandbox::here_for_test() {
        return;
    }
    let app = app(|base| Some(registry().shop(base, relay)));
    let places = app.connector.places.as_ref().unwrap();
    let scope = task_scope(app.tree.path(), Network::Off);
    let line = format!(
        "curl -sSf {FILE} > got; curl -sSf {}",
        FILE.replace("1.0.0", "1.1.0")
    );
    let shop = places.packages.as_deref();
    let (config, cache) = (&places.config_dir, &places.cache_dir);
    let isolated = in_task_sandbox(&scope, config, cache, &line, &[], shop).unwrap();
    let Some(isolated) = isolated else { return };
    let terminals = Arc::new(crate::chat::terminal::Terminals::default());
    let id = terminals.start_isolated("chat", &line, isolated).unwrap();
    let view = || terminals.get(&id).unwrap();
    let running = crate::chat::terminal::CommandStatus::Running;
    assert!(soon(|| view().status != running).await);
    let got = std::fs::read(app.tree.path().join("got")).unwrap();
    assert_eq!(got, b"what was published");
    assert!(
        view().output.contains("\"left 1.1.0\""),
        "{}",
        view().output
    );
    assert_eq!(app.runtime(), [""; 0].map(PathBuf::from));
}

/// What is told of a version that waits follows what the command printed, and nothing is told when it
/// ended well.
#[tokio::test(flavor = "multi_thread")]
async fn what_a_command_printed_says_which_version_it_needs_only_when_it_failed() {
    let Some(relay) = relay() else { return };
    let about = "https://registry.npmjs.org/left";
    let said = "No matching version found for left@~1.2.";
    for (name, backends) in backends() {
        let registry = registry();
        let aged = [("1.0.0", 400), ("1.2.0", 1), ("2.0.0", 1)];
        let aged = aged.map(|(version, days)| (version, &b"x"[..], Some(days)));
        registry.announce_aged("left", &aged);
        let app = app(|base| Some(registry.shop(base, relay.clone())));
        for code in [0, 3] {
            let line = format!("curl -sSf {about} -o got && echo '{said}'; exit {code}");
            let out = app.run(&backends, &line).await;
            assert_eq!(out["exit_code"], code, "{name}: {out}");
            let mut told = vec![notice(&out).to_owned()];
            if name == "bubblewrap" {
                let scope = task_scope(app.tree.path(), Network::Off);
                let places = app.connector.places.as_ref().unwrap();
                let (config, cache) = (&places.config_dir, &places.cache_dir);
                let shop = places.packages.as_deref();
                let isolated = in_task_sandbox(&scope, config, cache, &line, &[], shop);
                let terminals = Arc::new(crate::chat::terminal::Terminals::default());
                let isolated = isolated.unwrap().unwrap();
                let id = terminals.start_isolated("chat", &line, isolated).unwrap();
                let view = || terminals.get(&id).unwrap();
                let running = crate::chat::terminal::CommandStatus::Running;
                assert!(soon(|| view().status != running).await);
                told.push(view().output);
            }
            for told in told {
                let names = told.contains("\"left 1.2.0\"") && told.contains("none that fits");
                assert_eq!(names, code != 0, "{name}, {code}: {told}");
                assert!(!told.contains("left 2.0.0"), "{name}, {code}: {told}");
                let is_said = told.contains("were not shown these versions");
                assert_eq!(is_said, code != 0, "{name}, {code}: {told}");
            }
        }
    }
}

/// Privado, and a chat with confidential content: `run` and a background command have a way, and
/// nothing is fetched by it.
#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_fetched_for_a_command_when_its_chat_stays_here() {
    use crate::chat::egress::{only_while, set_private};
    let Some(relay) = relay() else { return };
    for (private, why) in [(true, "Private is on"), (false, "confidential content")] {
        for (name, backends) in backends() {
            let registry = registry();
            let app = app(|base| Some(registry.shop(base, relay.clone())));
            set_private(&app.base.path().join("config"), private);
            let line = format!("curl -sS {FILE}; exit 3");
            let out = only_while(move || private, app.run(&backends, &line)).await;
            assert_eq!(out["isolation"], name, "{out}");
            assert!(notice(&out).contains(why), "{out}");
            assert_eq!(registry.asked(), [""; 0], "{name}");
            if name != "bubblewrap" {
                continue;
            }
            let scope = task_scope(app.tree.path(), Network::Off);
            let places = app.connector.places.clone().unwrap();
            let started = only_while(move || private, async move {
                let at = (&*places.config_dir, &*places.cache_dir);
                in_task_sandbox_apart(&scope, at, &line, Vec::new(), places.packages).await
            });
            let Some(isolated) = started.await.unwrap() else {
                continue;
            };
            let terminals = Arc::new(crate::chat::terminal::Terminals::default());
            let id = terminals.start_isolated("chat", "curl", isolated).unwrap();
            let view = || terminals.get(&id).unwrap();
            let running = crate::chat::terminal::CommandStatus::Running;
            assert!(soon(|| view().status != running).await);
            assert!(view().output.contains(why), "{}", view().output);
            assert_eq!(registry.asked(), [""; 0], "{name}");
        }
    }
}

/// One sentence, and not for each command: when there is no folder for the way, and when what is
/// inside cannot connect, for which this helper stands.
#[tokio::test(flavor = "multi_thread")]
async fn without_a_way_the_command_runs_and_that_is_said_once() {
    for (name, backends) in backends() {
        for gone in [true, false] {
            let app = app(|base| {
                let helper = base.join("helper");
                let text = "#!/bin/sh\nshift\nexec \"$@\"\n";
                cortex_machines::testing::program(&helper, text);
                let shop = registry().shop(base, helper);
                if gone {
                    std::fs::remove_dir(base.join("r")).unwrap();
                }
                Some(shop)
            });
            let first = app.run(&backends, "echo ran").await;
            assert_eq!(first["stdout"], "ran\n", "{name}: {first}");
            assert_eq!(notice(&first).matches(UNREACHED).count(), 1, "{first}");
            if name == "bubblewrap" {
                let scope = task_scope(app.tree.path(), Network::Off);
                let places = app.connector.places.as_ref().unwrap();
                let (config, cache) = (&places.config_dir, &places.cache_dir);
                let shop = places.packages.as_deref();
                let isolated = in_task_sandbox(&scope, config, cache, "true", &[], shop);
                assert_eq!(
                    isolated
                        .unwrap()
                        .unwrap()
                        .words
                        .unwrap()
                        .told(Some(String::new()))
                        .await,
                    [""; 0]
                );
            }
            let second = app.run(&backends, "echo ran").await;
            assert_eq!(second["stdout"], "ran\n");
            assert!(!notice(&second).contains(UNREACHED), "{second}");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn of_two_commands_neither_can_use_the_way_of_the_other() {
    let Some(relay) = relay() else { return };
    for (name, backends) in backends() {
        // One app, two chats: the same store and the same runtime folder.
        let one = app(|base| Some(registry().shop(base, relay.clone())));
        let two = app(|_| one.connector.places.as_ref().unwrap().packages.clone());
        let runtime = one.base.path().join("r");
        // Each stays until the other is there, and looks for it by every name it could have.
        let line = |mine: &str, other: &str| {
            format!(
                "cd {}; curl -sSf {FILE} > got; stat -Lc %i /run/cortex-packages/socket > {mine}; \
                 ls {} 2>&1; ls -d /run/user/*/cortex* 2>&1; cat /proc/net/unix | grep cortex; \
                 find / -xdev -type s 2>/dev/null; \
                 for i in $(seq 100); do test -e done && break; sleep 0.1; done; \
                 curl -sS {} -o /dev/null; echo {other}",
                one.tree.path().display(),
                runtime.display(),
                FILE.replace("1.0.0", if mine == "a" { "1.1.0" } else { "1.0.0" }),
            )
        };
        let (a, b) = (line("a", "b"), line("b", "a"));
        let b = b.replace(
            one.tree.path().to_str().unwrap(),
            two.tree.path().to_str().unwrap(),
        );
        let ready = async {
            let there = |app: &App, file: &str| {
                let text = std::fs::read_to_string(app.tree.path().join(file));
                text.is_ok_and(|text| text.ends_with('\n'))
            };
            assert!(
                soon(|| there(&one, "a") && there(&two, "b")).await,
                "{name}"
            );
            // Both run now, and not even the app finds a name.
            assert_eq!(one.runtime(), [""; 0].map(PathBuf::from));
            for app in [&one, &two] {
                std::fs::write(app.tree.path().join("done"), "").unwrap();
            }
        };
        let (first, second, ()) =
            tokio::join!(one.run(&backends, &a), two.run(&backends, &b), ready);
        let inode = |app: &App, file: &str| std::fs::read(app.tree.path().join(file)).unwrap();
        assert_ne!(inode(&one, "a"), inode(&two, "b"), "{name}");
        // After it connected, a command can read the old name of its own socket and no other.
        let names = [&first, &second].map(|out| {
            let words = out["stdout"].as_str().unwrap().split_whitespace();
            let seen = words.filter(|word| word.contains("cortex-packages-"));
            seen.map(str::to_owned)
                .collect::<std::collections::BTreeSet<_>>()
        });
        assert!(
            names.iter().all(|seen| seen.len() <= 1),
            "{name}: {names:?}"
        );
        assert!(names[0].is_disjoint(&names[1]), "{name}: {names:?}");
        // Each hears of what it asked for itself.
        assert!(notice(&first).contains("MAL-2026-1"), "{first}");
        assert!(!notice(&second).contains("MAL-2026-1"), "{second}");
    }
}

/// As without the store: no way, no variable, no word, and nothing looked at in the project.
#[tokio::test(flavor = "multi_thread")]
async fn with_package_protection_off_commands_are_as_without_it() {
    let Some(relay) = relay() else { return };
    let line = "env | grep -ic -e proxy -e cortex; ls /run/cortex-packages 2>&1 | wc -l; \
                echo 'No matching version found for left@^9.'; exit 3";
    for (name, backends) in backends() {
        let registry = registry();
        let app = app(|base| Some(registry.shop(base, relay.clone())));
        let without = self::app(|_| None);
        let of = |app: &App| app.connector.places.as_ref().unwrap().config_dir.clone();
        let on = app.run(&backends, line).await;
        crate::chat::packages::stand_in::switch(&of(&app), false);
        let off = app.run(&backends, line).await;
        let none = without.run(&backends, line).await;
        assert_ne!(on["stdout"], off["stdout"], "{name}");
        assert_eq!(off["stdout"], none["stdout"], "{name}");
        assert!(!notice(&off).contains("ackage"), "{name}: {off}");
        assert_eq!(registry.asked(), [""; 0]);
        assert_eq!(app.runtime(), [""; 0].map(PathBuf::from));
        if name == "bubblewrap" {
            let scope = task_scope(app.tree.path(), Network::Off);
            let places = app.connector.places.as_ref().unwrap();
            let (config, cache) = (&places.config_dir, &places.cache_dir);
            let shop = places.packages.as_deref();
            let isolated = in_task_sandbox(&scope, config, cache, "true", &[], shop);
            assert!(isolated.unwrap().unwrap().words.is_none());
        }
    }
}

/// The store as its proxy would close every other site to a command that has a network.
#[tokio::test]
async fn a_container_with_a_network_is_given_no_way() {
    let (base, tree) = (dir(), dir());
    let podman = base.path().join("podman");
    cortex_machines::testing::program(&podman, "#!/bin/sh\nexit 0\n");
    let places = Places {
        config_dir: base.path().join("config"),
        cache_dir: base.path().join("cache"),
        packages: Some(registry().shop(base.path(), podman.clone())),
    };
    let backends = Backends {
        podman: Some(vec![podman.into()]),
        ..Default::default()
    };
    for network in [true, false] {
        let folder = Folder::open(tree.path()).unwrap();
        let request = Request {
            folder: &folder,
            made_here: true,
            workdir: folder.path(),
            program: Program::Shell("true"),
            network,
            timeout_secs: 5,
        };
        let told = Told::default();
        let ready = prepare(&places, &backends, &told, &request).await.unwrap();
        let mut words = ready.command.as_ref().unwrap().as_std().get_args();
        let mounted = words.any(|word| word.to_string_lossy().contains("cortex-packages"));
        assert_eq!((mounted, ready.words.is_some()), (!network, !network));
        ready.keeper.as_ref().unwrap().stop();
    }
}

/// Run by the next test in a process of its own, which is then killed.
#[tokio::test(flavor = "multi_thread")]
async fn an_app_that_is_killed() {
    let Ok(asked) = std::env::var("CORTEX_TEST_KILLED") else {
        return;
    };
    let [name, tag, came] = asked.split(' ').collect::<Vec<_>>()[..] else {
        panic!("{asked}");
    };
    let app = app(|base| {
        // One that does not come to the socket leaves the names there.
        let helper = base.join("helper");
        cortex_machines::testing::program(&helper, "#!/bin/sh\nshift\nexec \"$@\"\n");
        let relay = if came == "true" {
            relay().unwrap()
        } else {
            helper
        };
        Some(registry().shop(base, relay))
    });
    println!("base {}", app.base.path().display());
    println!("tree {}", app.tree.path().display());
    let (_, backends) = backends().into_iter().find(|b| b.0 == name).unwrap();
    app.run(&backends, &endless(tag)).await;
}

/// The sockets of this computer that are known by a path under `base`.
fn sockets(base: &Path) -> Vec<String> {
    let all = std::fs::read_to_string("/proc/net/unix").unwrap();
    let ours = all
        .lines()
        .filter(|line| line.contains(base.to_str().unwrap()));
    ours.map(str::to_owned).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_killed_app_leaves_nothing_that_listens_and_no_way_for_another() {
    use std::io::BufRead as _;
    if relay().is_none() {
        return;
    }
    for (name, _) in backends() {
        for came in [true, false] {
            let tag = tag();
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("tools::connectors::bash::package_tests::an_app_that_is_killed")
                .env("CORTEX_TEST_KILLED", format!("{name} {tag} {came}"))
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let said = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
            let mut said = said.map_while(Result::ok);
            let mut path = |of: &str| {
                let line = said.find_map(|l| l.split_once(of).map(|(_, path)| path.to_owned()));
                PathBuf::from(line.unwrap())
            };
            let (base, tree) = (path("base "), path("tree "));
            assert!(
                soon(|| tree.join("started").exists()).await,
                "{name}, {came}"
            );
            let folders = || std::fs::read_dir(base.join("r")).unwrap().count();
            assert_eq!(sockets(&base).len(), 1, "{name}, {came}");
            assert!(soon(|| folders() == usize::from(!came)).await);
            child.kill().unwrap();
            child.wait().unwrap();
            // The command went with its app, and nobody listens.
            assert_eq!(left(&tag).await, [], "{name}, {came}");
            assert_eq!(sockets(&base), [""; 0], "{name}, {came}");
            // What it left before its command came goes when the next command starts.
            let (_next, _) = registry()
                .shop(&base, base.join("helper"))
                .way(&tree, "p".into());
            assert_eq!(folders(), 1);
            for dir in [base, tree] {
                std::fs::remove_dir_all(dir).unwrap();
            }
        }
    }
}

/// With the store off, a command starts with these words and this environment, and no others.
/// They were the same before there was a store.
#[tokio::test]
async fn with_the_store_off_a_command_starts_as_it_always_did() {
    let (base, tree) = (dir(), dir());
    let (base, tree) = (base.path(), tree.path().canonicalize().unwrap());
    let podman = base.join("podman");
    cortex_machines::testing::program(&podman, "#!/bin/sh\nexit 0\n");
    let bwrap = PathBuf::from("/usr/bin/bwrap");
    let places = Places {
        config_dir: base.join("config"),
        cache_dir: base.join("cache"),
        packages: None,
    };
    let t = tree.display().to_string();
    let key: Vec<_> = tree
        .iter()
        .rev()
        .take(2)
        .map(|p| p.to_str().unwrap())
        .collect();
    let mine = format!(
        "/cache/tasks/{}",
        format!("{}-{}", key[1], key[0]).trim_start_matches('.')
    );
    let environment = format!(
        "CARGO_HOME=/cache/cargo\nCARGO_TARGET_DIR={mine}/target\nCI=1\n\
         GIT_OPTIONAL_LOCKS=0\nGOCACHE=/cache/go/build\nGOMODCACHE=/cache/go/mod\nHOME=/nonexistent\nLANG=C.UTF-8\n\
         MYPY_CACHE_DIR={mine}/mypy\n\
         PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin\n\
         PIP_CACHE_DIR=/cache/pip\nPYTEST_ADDOPTS=-o cache_dir={mine}/pytest\n\
         PYTHONDONTWRITEBYTECODE=1\nRUFF_CACHE_DIR={mine}/ruff\nTERM=dumb\n\
         UV_CACHE_DIR=/cache/uv\nXDG_CACHE_HOME=/cache/xdg\nXDG_CONFIG_HOME=/tmp/config\n\
         XDG_DATA_HOME=/tmp/data\nnpm_config_cache=/cache/npm"
    );
    for container in [true, false] {
        let backends = Backends {
            podman: container.then(|| vec![podman.clone().into()]),
            bwrap: (!container).then(|| bwrap.clone()),
            mounts_open: false,
        };
        let folder = Folder::open(&tree).unwrap();
        let request = Request {
            folder: &folder,
            made_here: true,
            workdir: &tree,
            program: Program::Shell("echo hi"),
            network: false,
            timeout_secs: 5,
        };
        let told = Told::default();
        let ready = prepare(&places, &backends, &told, &request).await.unwrap();
        let command = ready.command.as_ref().unwrap().as_std();
        let words: Vec<String> = std::iter::once(command.get_program())
            .chain(command.get_args())
            .map(|word| word.to_string_lossy().into_owned())
            .collect();
        // The numbers of what is mounted, and the shell that compares them, are tested elsewhere.
        let compare = words
            .iter()
            .position(|w| w.contains("stat -c %d:%i"))
            .unwrap();
        let compared = words[compare].clone();
        let number = |path: &Path| {
            use std::os::unix::fs::MetadataExt as _;
            let found = path.metadata().unwrap();
            format!("{}:{}", found.dev(), found.ino())
        };
        let git = tree.join(".git");
        let end = format!(
            "sh -c <compare> {} {t} {} {t}/.git {} -- sh -c echo hi",
            Refused::Replaced,
            number(&tree),
            number(&git),
        );
        let line = |words: &[String]| {
            let shown = words
                .iter()
                .map(|w| if *w == compared { "<compare>" } else { w });
            shown.collect::<Vec<_>>().join(" ")
        };
        let own_cache = |isolation: &str| {
            let projects = std::fs::read_dir(base.join("cache/task-shell/projects")).unwrap();
            let projects: Vec<_> = projects.map(|entry| entry.unwrap().path()).collect();
            assert_eq!(projects.len(), 1);
            projects[0].join(isolation).display().to_string()
        };
        let mut found: Vec<String> = match container {
            true => {
                let at = words.iter().position(|w| w == "--name").unwrap() + 1;
                let env = words.iter().position(|w| w == "--env-file").unwrap() + 1;
                let image = crate::chat::workbench::image_tag();
                let expected = format!(
                    "run --rm --init --interactive=false --pull=never --userns=keep-id \
                     --cap-drop=all --security-opt no-new-privileges --read-only --pids-limit \
                     4096 --http-proxy=false --log-driver none --timeout 10 --name {} --network \
                     none --volume {t}:{t}:z --volume {t}/.git:{t}/.git:ro --volume \
                     {}:/cache:z --env-file {} --workdir {t} {image} {end}",
                    words[at],
                    own_cache("container"),
                    words[env],
                );
                // Before it: the shell that starts Podman and ends the container.
                assert_eq!(words[..2], ["/bin/sh", "-c"]);
                assert_eq!(words[3..5], [podman.to_str().unwrap(), &words[at]]);
                assert_eq!(line(&words)[line(&words[..5]).len() + 1..], expected);
                let written = std::fs::read_to_string(&words[env]).unwrap();
                written.lines().map(str::to_owned).collect()
            }
            false => {
                let mut mounts = crate::chat::sandbox::command_mounts().unwrap();
                let own = format!("--bind {t} {t} --ro-bind {t}/.git {t}/.git --bind");
                let own = format!("{own} {} /cache --chdir {t}", own_cache("bubblewrap"));
                let own = own.split(' ').map(OsString::from).collect();
                cortex_machines::task_shell::add_mounts(&mut mounts, own);
                let tools = cortex_machines::task_shell::development_tools(&tree, false);
                cortex_machines::task_shell::add_mounts(&mut mounts, tools);
                let mounts: Vec<_> = mounts.iter().map(|w| w.to_string_lossy()).collect();
                let expected = format!(
                    "/usr/bin/bwrap --info-fd {} --block-fd {} --unshare-all --unshare-user \
                     --disable-userns --die-with-parent --new-session --cap-drop ALL {} -- {end}",
                    words[2],
                    words[4],
                    mounts.join(" "),
                );
                assert_eq!(line(&words), expected);
                let set = command.get_envs().map(|(name, value)| {
                    let value = value.unwrap().to_string_lossy();
                    format!("{}={value}", name.to_string_lossy())
                });
                set.collect()
            }
        };
        found.sort();
        assert_eq!(found.join("\n"), environment);
        // The keeper ends what never started.
        ready.keeper.as_ref().unwrap().stop();
        drop(ready);
        sleep(Duration::from_millis(100)).await;
    }
}
