//! npm, pip, uv and Cargo themselves, under bubblewrap, with a registry over HTTPS that is only
//! here. What is stored then serves them with Privado on and without a network, and what opens a
//! private registry goes no further than the store.

use cortex_packages::files::Files;
use cortex_packages::Ecosystem;

use super::*;
use crate::chat::egress::set_private;
use crate::chat::packages::stand_in::web_tests::Web;

/// Of a tool: the files of its project, the command that installs `left` and prints from where it
/// is, and the file in which it writes what it took.
struct Tool {
    name: &'static str,
    project: &'static [(&'static str, &'static str)],
    command: &'static str,
    says: &'static str,
    lock: Option<(&'static str, &'static str)>,
}

const TOOLS: [Tool; 4] = [
    Tool {
        name: "npm",
        project: &[(
            "package.json",
            r#"{"name": "mine", "dependencies": {"left": "^1"}}"#,
        )],
        command: "npm install --no-fund && node -p 'require(\"left\")'",
        says: "from npm",
        lock: Some((
            "package-lock.json",
            "https://registry.npmjs.org/left/-/left-1.0.0.tgz",
        )),
    },
    Tool {
        name: "pip",
        project: &[],
        command: "python3 pip.whl/pip install --disable-pip-version-check --target out left && \
                  PYTHONPATH=out python3 -c 'import left; print(left.FROM)'",
        says: "from PyPI",
        lock: None,
    },
    Tool {
        name: "uv",
        project: &[(
            "pyproject.toml",
            "[project]\nname = \"mine\"\nversion = \"1\"\nrequires-python = \">=3.9\"\n\
             dependencies = [\"left\"]\n",
        )],
        command: "UV_PYTHON_DOWNLOADS=never uv run python -c 'import left; print(left.FROM)'",
        says: "from PyPI",
        lock: Some(("uv.lock", "https://files.pythonhosted.org/packages/ab/cd/")),
    },
    Tool {
        name: "cargo",
        project: &[
            (
                "Cargo.toml",
                "[package]\nname = \"mine\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\
                 [dependencies]\nleft = \"1\"\n",
            ),
            (
                "src/main.rs",
                "fn main() { println!(\"{}\", left::FROM); }\n",
            ),
        ],
        command: "cargo run",
        says: "from crates",
        lock: Some((
            "Cargo.lock",
            "registry+https://github.com/rust-lang/crates.io-index",
        )),
    },
];

/// The wheel of pip that `CORTEX_TEST_PIP` names: it runs without being installed.
fn pip() -> Option<PathBuf> {
    std::env::var_os("CORTEX_TEST_PIP").map(PathBuf::from)
}

/// Whether the command finds the tool. Where bubblewrap has to be there, so do the tools.
async fn is_here(app: &App, backends: &Backends, tool: &Tool) -> bool {
    let here = match tool.name {
        "pip" => pip().is_some(),
        name => {
            let out = app.run(backends, &format!("{name} --version")).await;
            out["exit_code"] == 0
        }
    };
    if !here {
        let required = std::env::var("CORTEX_REQUIRE_BWRAP");
        assert_ne!(required.as_deref(), Ok("1"), "{} is missing", tool.name);
        cortex_machines::testing::skipped(&format!("no {}", tool.name));
    }
    here
}

/// A project with nothing installed, and no cache of a tool.
fn start_again(app: &App, tool: &Tool) {
    let tree = app.tree.path();
    for entry in std::fs::read_dir(tree).unwrap().flatten() {
        let path = entry.path();
        let gone = match path.is_dir() {
            true => std::fs::remove_dir_all(&path),
            false => std::fs::remove_file(&path),
        };
        gone.unwrap();
    }
    let _ = std::fs::remove_dir_all(app.base.path().join("cache"));
    for (path, text) in tool.project {
        let path = tree.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    if let Some(wheel) = pip().filter(|_| tool.name == "pip") {
        std::fs::copy(wheel, tree.join("pip.whl")).unwrap();
    }
}

/// As if what the registries said of `left` came three hours ago.
fn three_hours_later(base: &Path) {
    let files = Files::new(base.join("packages"));
    for ecosystem in [Ecosystem::Npm, Ecosystem::PyPi, Ecosystem::CratesIo] {
        if let Some((at, bytes)) = files.answer(ecosystem, "left", usize::MAX) {
            let at = at - chrono::TimeDelta::hours(3);
            files.keep_answer(ecosystem, "left", &bytes, at).unwrap();
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn each_tool_installs_through_the_store_and_again_from_what_is_stored() {
    let (Some(relay), true) = (relay(), crate::chat::sandbox::here_for_test()) else {
        return;
    };
    let backends = only(bubblewrap().unwrap().clone());
    for tool in &TOOLS {
        let web = Web::new().await;
        web.has_left();
        let mut app = app(|base| Some(web.shop(base, relay.clone())));
        if !is_here(&app, &backends, tool).await {
            continue;
        }
        let installs = |out: &Value| {
            assert_eq!(out["exit_code"], 0, "{}: {out}", tool.name);
            let stdout = out["stdout"].as_str().unwrap();
            assert!(
                stdout.trim_end().ends_with(tool.says),
                "{}: {out}",
                tool.name
            );
            if let Some((file, address)) = tool.lock {
                let lock = std::fs::read_to_string(app.tree.path().join(file)).unwrap();
                // The newest is of yesterday and the one before it is reported.
                let others = ["1.1.0", "1.2.0"].map(|version| lock.contains(version));
                assert!(lock.contains(address) && others == [false; 2], "{lock}");
                assert!(
                    !lock.contains("127.0.0.1") && !lock.contains("localhost"),
                    "{lock}"
                );
            }
        };
        start_again(&app, tool);
        let out = app.run(&backends, tool.command).await;
        installs(&out);
        assert!(!notice(&out).contains("were used"), "{out}");
        let heard = web.heard();
        assert!(!heard.is_empty());
        for head in &heard {
            assert!(head.starts_with("GET ") && head.contains("left"), "{head}");
            assert!(!head.contains("1.1.0") && !head.contains("1.2.0"), "{head}");
        }

        three_hours_later(app.base.path());
        set_private(&app.base.path().join("config"), true);
        start_again(&app, tool);
        let out = app.run(&backends, tool.command).await;
        installs(&out);
        let said = notice(&out);
        assert!(said.contains("because Private is on"), "{out}");
        assert!(said.contains("came 3 hours ago"), "{out}");
        assert_eq!(web.heard(), [""; 0], "{}", tool.name);

        // Another start of the app, without a network.
        set_private(&app.base.path().join("config"), false);
        start_again(&app, tool);
        let shop = web.shop_without_network(app.base.path(), relay.clone());
        app.connector.places.as_mut().unwrap().packages = Some(shop);
        let out = app.run(&backends, tool.command).await;
        let installs = |out: &Value| assert_eq!(out["exit_code"], 0, "{}: {out}", tool.name);
        installs(&out);
        assert!(notice(&out).contains("could not be reached"), "{out}");
    }
}

/// Each asks for 1.2, of which there is only the version of yesterday.
#[tokio::test(flavor = "multi_thread")]
async fn a_tool_that_needs_a_version_that_waits_fails_and_that_version_is_named() {
    let (Some(relay), true) = (relay(), crate::chat::sandbox::here_for_test()) else {
        return;
    };
    let backends = only(bubblewrap().unwrap().clone());
    for tool in &TOOLS {
        let web = Web::new().await;
        web.has_left();
        let app = app(|base| Some(web.shop(base, relay.clone())));
        if !is_here(&app, &backends, tool).await {
            continue;
        }
        start_again(&app, tool);
        for (path, text) in tool.project {
            let text = text
                .replace("\"^1\"", "\"^1.2\"")
                .replace("left = \"1\"", "left = \"1.2\"");
            let text = text.replace("[\"left\"]", "[\"left>=1.2\"]");
            std::fs::write(app.tree.path().join(path), text).unwrap();
        }
        // pip has no file of a project: only what it prints says what it looked for.
        let line = tool.command.replace("out left", "out 'left>=1.2'");
        let out = app.run(&backends, &line).await;
        let said = notice(&out);
        assert_ne!(out["exit_code"], 0, "{}: {out}", tool.name);
        assert!(said.contains("none that fits"), "{}: {out}", tool.name);
        assert!(
            said.contains("\"left 1.2.0\" (waits until"),
            "{}: {out}",
            tool.name
        );
        assert!(!said.contains("left 1.0.0"), "{}: {out}", tool.name);
    }
}

/// What npm is given comes from outside the profile, and the switches of the profile are encrypted.
#[tokio::test(flavor = "multi_thread")]
async fn npm_installs_with_encryption_on_and_again_from_what_is_stored() {
    use crate::chat::at_rest;
    if !crate::chat::audit::isolated(
        "npm_installs_with_encryption_on_and_again_from_what_is_stored",
    ) {
        return;
    }
    let (Some(relay), true) = (relay(), crate::chat::sandbox::here_for_test()) else {
        return;
    };
    let (backends, tool) = (only(bubblewrap().unwrap().clone()), &TOOLS[0]);
    let web = Web::new().await;
    web.has_left();
    let app = app(|base| Some(web.shop(base, relay.clone())));
    if !is_here(&app, &backends, tool).await {
        return;
    }
    let (config, key) = (app.base.path().join("config"), at_rest::new_key());
    std::fs::create_dir_all(&config).unwrap();
    at_rest::enable_with(&config, key).unwrap();
    for private in [false, true] {
        set_private(&config, private);
        at_rest::unlock(config.clone(), Some(key));
        let switches = std::fs::read(config.join("chat/providers.json")).unwrap();
        assert!(switches.starts_with(at_rest::MAGIC));
        start_again(&app, tool);
        web.heard();
        let out = app.run(&backends, tool.command).await;
        assert_eq!(out["exit_code"], 0, "{out}");
        assert_eq!(
            notice(&out).contains("because Private is on"),
            private,
            "{out}"
        );
        assert_eq!(web.heard().is_empty(), private);
    }
    assert!(at_rest::status(&config).waiting.is_empty());
    for folder in ["packages", "cache"] {
        for entry in walkdir::WalkDir::new(app.base.path().join(folder)) {
            let entry = entry.unwrap();
            if entry.file_type().is_file() {
                let bytes = std::fs::read(entry.path()).unwrap();
                assert!(!bytes.starts_with(at_rest::MAGIC), "{entry:?}");
            }
        }
    }
}

/// Without the store, Cargo is offline over the person's own downloads, as it always was.
#[tokio::test(flavor = "multi_thread")]
async fn cargo_uses_the_cache_of_the_project_only_with_a_way_to_the_store() {
    let (Some(relay), true) = (relay(), crate::chat::sandbox::here_for_test()) else {
        return;
    };
    let backends = only(bubblewrap().unwrap().clone());
    let line = "echo \"$CARGO_HOME $CARGO_NET_OFFLINE\"";
    for (with_store, says) in [(true, "/cache/cargo false"), (false, "/tmp/cargo true")] {
        let app = app(|base| with_store.then(|| registry().shop(base, relay.clone())));
        let out = app.run(&backends, line).await;
        assert_eq!(out["stdout"], format!("{says}\n"), "{out}");

        let places = app.connector.places.as_ref().unwrap();
        let scope = task_scope(app.tree.path(), Network::Off);
        let (config, cache) = (&places.config_dir, &places.cache_dir);
        let shop = places.packages.as_deref();
        let line = format!("{line} > said");
        let isolated = in_task_sandbox(&scope, config, cache, &line, &[], shop).unwrap();
        let terminals = Arc::new(crate::chat::terminal::Terminals::default());
        let id = terminals.start_isolated("chat", &line, isolated.unwrap());
        let id = id.unwrap();
        let running = crate::chat::terminal::CommandStatus::Running;
        assert!(soon(|| terminals.get(&id).unwrap().status != running).await);
        let said = std::fs::read_to_string(app.tree.path().join("said")).unwrap();
        assert_eq!(said, format!("{says}\n"));
    }
}

const TOKEN: &str = "npm_Vq7TokenOfThisTest93xK";
const CHILD: &str = "CORTEX_TEST_TOKEN";

/// Prints everything that is logged, by the app and by what it is made of.
struct Printed;

impl log::Log for Printed {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        println!("LOG {} {}", record.target(), record.args());
    }

    fn flush(&self) {}
}

/// Run by the next test in a process of its own, where it can see all that is logged.
#[tokio::test(flavor = "multi_thread")]
async fn commands_that_send_a_token() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    log::set_logger(&Printed).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let backends = only(bubblewrap().unwrap().clone());
    let web = Web::new().await;
    web.has_left();
    let app = app(|base| Some(web.shop(base, relay().unwrap())));
    let own = format!("//registry.npmjs.org/:_authToken={TOKEN}\n");
    let other =
        format!("registry=https://npm.example.com/\n//npm.example.com/:_authToken={TOKEN}\n");
    let index = format!("https://me:{TOKEN}@pypi.org/simple");
    let pip = format!("python3 pip.whl/pip install --disable-pip-version-check --target out --index-url {index} left");
    let uv = format!("uv venv -q && uv pip install -q --default-index {index} left");
    let by_hand = format!(
        "curl -sS -H 'Authorization: Bearer {TOKEN}' -H 'Cookie: a={TOKEN}' -H 'npm-otp: {TOKEN}' \
         {FILE} -o /dev/null; curl -sS '{FILE}?token={TOKEN}'; curl -sS -X PUT -d {TOKEN} {FILE}; \
         curl -sS https://me:{TOKEN}@npm.example.com/left"
    );
    for (name, settings, line, works) in [
        ("npm", own.as_str(), "npm install left", true),
        ("npm", &other, "npm install --fetch-retries=0 left", false),
        ("pip", "", &pip, true),
        ("uv", "", &uv, true),
        ("curl", "", &by_hand, false),
    ] {
        let tool = TOOLS.iter().find(|tool| tool.name == name);
        if let Some(tool) = tool {
            if !is_here(&app, &backends, tool).await {
                continue;
            }
            start_again(&app, tool);
        }
        std::fs::write(app.tree.path().join(".npmrc"), settings).unwrap();
        let out = app.run(&backends, line).await;
        let said = notice(&out);
        assert_eq!(out["exit_code"] == 0, works, "{name}: {out}");
        // What the tools print is theirs: the store's own words are in the notice.
        assert!(!said.contains(TOKEN), "{said}");
        match works || name == "curl" {
            true => assert!(said.contains("sent a key or a password"), "{name}: {out}"),
            false => assert!(
                said.contains("asked for \"npm.example.com\""),
                "{name}: {out}"
            ),
        }
    }
    let heard = web.heard();
    assert!(!heard.is_empty());
    for head in heard {
        let head = head.to_lowercase();
        for name in ["authorization", "cookie", "npm-otp"] {
            assert!(!head.contains(name), "{head}");
        }
        assert!(!head.contains(&TOKEN.to_lowercase()), "{head}");
    }
    log::info!("the end of the commands");
    println!("base {}", app.base.path().display());
    std::mem::forget(app.base);
}

#[test]
fn a_token_that_a_tool_sends_is_nowhere_but_in_the_project() {
    use base64::prelude::{Engine as _, BASE64_STANDARD};
    if relay().is_none() || !crate::chat::sandbox::here_for_test() {
        return;
    }
    let ran = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--nocapture"])
        .arg("tools::connectors::bash::package_tests::tools_tests::commands_that_send_a_token")
        .env(CHILD, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&ran.stdout).into_owned();
    let errors = String::from_utf8_lossy(&ran.stderr).into_owned();
    assert!(ran.status.success(), "{said}{errors}");
    eprint!("{errors}");
    // As pip and uv send it, and a part of it.
    let sent = BASE64_STANDARD.encode(format!("me:{TOKEN}"));
    let parts = [&TOKEN[..12], &TOKEN[12..], &sent[4..20], &sent[20..36]];
    let clean = |text: &[u8], of: &str| {
        for part in parts {
            let found = text.windows(part.len()).any(|w| w == part.as_bytes());
            assert!(!found, "{part} in {of}");
        }
    };
    let logged: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("LOG "))
        .collect();
    assert!(logged
        .iter()
        .any(|line| line.contains("the end of the commands")));
    clean(logged.join("\n").as_bytes(), "the log");
    let base = said.lines().find_map(|line| line.strip_prefix("base "));
    let base = PathBuf::from(base.unwrap());
    let mut read = 0;
    for entry in walkdir::WalkDir::new(&base).into_iter().flatten() {
        // The tools' own caches are the project's.
        let of_tools = entry.path().starts_with(base.join("cache"));
        if entry.file_type().is_file() && !of_tools {
            let bytes = std::fs::read(entry.path()).unwrap();
            clean(&bytes, &entry.path().display().to_string());
            let mut plain = Vec::new();
            use std::io::Read as _;
            if flate2::read::GzDecoder::new(&bytes[..])
                .read_to_end(&mut plain)
                .is_ok()
            {
                clean(&plain, &entry.path().display().to_string());
            }
            read += 1;
        }
    }
    assert!(read > 3, "{read} files");
    std::fs::remove_dir_all(base).unwrap();
}
