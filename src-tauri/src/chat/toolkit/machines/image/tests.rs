//! Tests of the machine image: its tag, its build command, and the paths of a request with a
//! fake engine. One test, ignored by default, builds the real image on this computer's Podman.

use super::*;
use std::sync::Mutex;

/// An engine that says whether the image exists and prints a build's lines, and records what
/// it was asked to run.
struct Fake {
    reachable: bool,
    exists: bool,
    build_ok: bool,
    /// What `podman image ls` prints.
    images: String,
    calls: Mutex<Vec<Vec<String>>>,
}

impl Fake {
    fn new(exists: bool) -> Self {
        Fake {
            reachable: true,
            exists,
            build_ok: true,
            images: String::new(),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }

    fn record(&self, args: &[OsString]) {
        self.calls.lock().unwrap().push(
            args.iter()
                .map(|a| a.to_string_lossy().into_owned())
                .collect(),
        );
    }
}

#[async_trait::async_trait]
impl Runner for Fake {
    fn reachable(&self) -> bool {
        self.reachable
    }

    async fn succeeds(&self, args: &[OsString]) -> bool {
        self.record(args);
        self.exists
    }

    async fn output(&self, args: &[OsString]) -> Result<String, ChatError> {
        self.record(args);
        Ok(self.images.clone())
    }

    async fn stream(
        &self,
        args: &[OsString],
        line: &mut (dyn for<'l> FnMut(&'l str) + Send),
    ) -> bool {
        self.record(args);
        for text in [
            "STEP 1/3: FROM registry.fedoraproject.org/fedora:44",
            "Trying to pull registry.fedoraproject.org/fedora:44...",
            "STEP 2/3: RUN dnf -y install     tigervnc-server-minimal openbox",
            "STEP 3/3: USER agent",
        ] {
            line(text);
        }
        if !self.build_ok {
            line("Error: building at STEP \"RUN dnf\": exit status 1");
        }
        self.build_ok
    }
}

fn text(name: &str) -> &'static str {
    FILES.iter().find(|(n, _)| *n == name).unwrap().1
}

#[test]
fn the_tag_is_stable_and_follows_the_recipe() {
    let tag = image_tag();
    assert_eq!(tag, image_tag());
    let hex = tag.strip_prefix("localhost/cortex-desktop:").unwrap();
    assert_eq!(hex.len(), 12);
    assert!(hex.chars().all(|c| c.is_ascii_hexdigit()));
    assert_eq!(tag, tag_for(&FILES));

    // One more byte in the recipe makes a new image.
    let changed = format!("{}\n", text("Containerfile"));
    let mut files = FILES;
    files[0].1 = &changed;
    assert_ne!(tag_for(&files), tag);

    // So does a change to a file it copies.
    let script = text("start-desktop.sh").replace("1280x800", "1440x900");
    let mut files = FILES;
    files[1].1 = &script;
    assert_ne!(tag_for(&files), tag);

    // Renaming a file, or moving text from one file to the next, changes it too.
    assert_ne!(
        tag_for(&[("a", "bc"), ("d", "")]),
        tag_for(&[("ab", "c"), ("d", "")])
    );
    assert_ne!(
        tag_for(&[("a", "bc"), ("d", "")]),
        tag_for(&[("a", "b"), ("d", "c")])
    );
}

#[test]
fn the_build_command_line() {
    let dir = Path::new("profile/chat/machines/image");
    let args: Vec<String> = build_args("localhost/cortex-desktop:0123456789ab", dir)
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        args,
        [
            "build",
            "--pull=missing",
            "--tag",
            "localhost/cortex-desktop:0123456789ab",
            "--label",
            &install_label(dir),
            "--file",
            "profile/chat/machines/image/Containerfile",
            "profile/chat/machines/image",
        ]
    );
}

#[test]
fn steps_are_read_from_podman_output() {
    assert_eq!(
        parse_step("STEP 2/9: RUN dnf -y install --setopt=install_weak_deps=False"),
        Some((
            2,
            9,
            "RUN dnf -y install --setopt=install_weak_deps=False".into()
        ))
    );
    let long = format!("STEP 1/2: RUN {}", "x ".repeat(100));
    let (_, _, short) = parse_step(&long).unwrap();
    assert!(short.ends_with('…') && short.chars().count() == 81);
    assert_eq!(parse_step("Trying to pull …"), None);
    assert_eq!(parse_step("STEP x/9: FROM a"), None);
}

#[tokio::test]
async fn an_existing_image_is_not_built() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(true);
    let mut events = Vec::new();
    let status = build_with(&MachineImage::default(), &fake, dir.path(), &mut |e| {
        events.push(e)
    })
    .await;
    assert_eq!(status, ImageStatus::Ready);
    assert_eq!(
        fake.calls(),
        [vec!["image".to_string(), "exists".into(), image_tag()]],
        "only asked whether it exists"
    );
    assert_eq!(
        events,
        [ImageEvent::Finished {
            status: ImageStatus::Ready
        }]
    );
    assert!(
        !dir.path().join("Containerfile").exists(),
        "no context written"
    );
}

#[tokio::test]
async fn a_missing_image_is_built_step_by_step() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(false);
    let mut events = Vec::new();
    let status = build_with(&MachineImage::default(), &fake, dir.path(), &mut |e| {
        events.push(e)
    })
    .await;
    assert_eq!(status, ImageStatus::Ready);
    let calls = fake.calls();
    // Asked whether it exists, built it, then listed the image's tags (none old here).
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[2][..2], ["image", "ls"]);
    let expected: Vec<String> = build_args(&image_tag(), dir.path())
        .into_iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    assert_eq!(calls[1], expected);
    let steps: Vec<(u32, u32)> = events
        .iter()
        .filter_map(|e| match e {
            ImageEvent::Step { step, total, .. } => Some((*step, *total)),
            ImageEvent::Finished { .. } => None,
        })
        .collect();
    assert_eq!(steps, [(1, 3), (2, 3), (3, 3)]);
    assert_eq!(
        events.last(),
        Some(&ImageEvent::Finished {
            status: ImageStatus::Ready
        })
    );
    // The context is the recipe and what it copies, and the log keeps every line.
    for (name, text) in FILES {
        assert_eq!(
            std::fs::read_to_string(dir.path().join(name)).unwrap(),
            text
        );
    }
    let log = std::fs::read_to_string(dir.path().join("build.log")).unwrap();
    assert!(log.contains("Trying to pull"));
}

#[tokio::test]
async fn with_privado_on_no_image_is_built() {
    let private = crate::chat::egress::private_folder(false);
    let _here = crate::chat::egress::in_folder(private.path());
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake::new(false);
    let status = build_with(&MachineImage::default(), &fake, dir.path(), &mut |_| {}).await;
    let ImageStatus::Failed { error } = status else {
        panic!("{status:?}");
    };
    assert!(
        error.starts_with("[privado-blocked:container-image]"),
        "{error}"
    );
    // Podman was only asked whether the image is here.
    assert_eq!(fake.calls().len(), 1);
}

#[tokio::test]
async fn a_new_build_removes_the_old_tags() {
    let dir = tempfile::tempdir().unwrap();
    let tag = image_tag();
    let fake = Fake {
        images: format!(
            "localhost/cortex-desktop:000000000000\n{tag}\nlocalhost/cortex-desktop:<none>\nlocalhost/other:1\n"
        ),
        ..Fake::new(false)
    };
    build_with(&MachineImage::default(), &fake, dir.path(), &mut |_| {}).await;
    let calls = fake.calls();
    assert_eq!(
        calls[2],
        [
            "image",
            "ls",
            "--filter",
            "reference=localhost/cortex-desktop",
            "--filter",
            &format!("label={}", install_label(dir.path())),
            "--format",
            "{{.Repository}}:{{.Tag}}"
        ]
    );
    let removed: Vec<&Vec<String>> = calls.iter().filter(|c| c[0] == "rmi").collect();
    assert_eq!(
        removed,
        [&vec![
            "rmi".to_string(),
            "localhost/cortex-desktop:000000000000".into()
        ]],
        "only the old tag, never the new one or another image, never forced"
    );

    // An image that was already there is not a new build: nothing is removed.
    let fake = Fake {
        images: "localhost/cortex-desktop:000000000000\n".into(),
        ..Fake::new(true)
    };
    build_with(&MachineImage::default(), &fake, dir.path(), &mut |_| {}).await;
    assert!(fake.calls().iter().all(|c| c[0] != "rmi"));
}

#[tokio::test]
async fn a_failed_build_says_why() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake {
        build_ok: false,
        ..Fake::new(false)
    };
    let status = build_with(&MachineImage::default(), &fake, dir.path(), &mut |_| {}).await;
    let ImageStatus::Failed { error } = status else {
        panic!("expected a failure, got {status:?}");
    };
    assert!(error.ends_with("exit status 1"));
    assert!(error.contains("STEP 3/3"));
}

#[tokio::test]
async fn without_podman_nothing_runs() {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake {
        reachable: false,
        ..Fake::new(false)
    };
    let status = build_with(&MachineImage::default(), &fake, dir.path(), &mut |_| {}).await;
    assert_eq!(status, ImageStatus::Unavailable);
    assert!(fake.calls().is_empty());
}

#[tokio::test]
async fn one_build_at_a_time() {
    let dir = tempfile::tempdir().unwrap();
    let image = MachineImage::default();
    image.building.store(true, Ordering::SeqCst);
    let fake = Fake::new(false);
    let status = build_with(&image, &fake, dir.path(), &mut |_| {}).await;
    assert_eq!(status, ImageStatus::Building);
    assert!(fake.calls().is_empty(), "no second build");
    // When a build ends, the flag is lowered.
    image.building.store(false, Ordering::SeqCst);
    build_with(&image, &fake, dir.path(), &mut |_| {}).await;
    assert!(!image.building.load(Ordering::SeqCst));
}

#[test]
fn the_recipe_has_a_screen_a_browser_and_no_secrets() {
    let recipe = text("Containerfile");
    for package in ["tigervnc-server-minimal", "openbox", "chromium", "xdotool"] {
        assert!(recipe.contains(package), "{package} is installed");
    }
    assert!(
        recipe.lines().any(|l| l.trim() == "USER agent"),
        "runs as a user, not root"
    );
    for name in ["start-desktop.sh", "browser.sh"] {
        assert!(recipe.contains(&format!("COPY --chmod=0755 {name} ")));
    }
    assert!(text("start-desktop.sh").contains("-localhost"));
    for (name, text) in FILES {
        let lower = text.to_lowercase();
        for word in [
            "api_key",
            "apikey",
            "secret=",
            "token=",
            "password=",
            "-----begin",
        ] {
            assert!(!lower.contains(word), "{name} mentions {word}");
        }
    }
}

/// Builds the real image on this computer's Podman and checks it exists. A download of about a
/// gigabyte the first time: run it by hand.
///
///     cargo test -p cortex --lib machine_image_builds_for_real -- --ignored --nocapture
#[tokio::test]
#[ignore = "builds the real image with Podman"]
async fn machine_image_builds_for_real() {
    // Under the build folder, which the host's Podman sees at the same path from a toolbox.
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("machine-image-context");
    let mut steps = 0;
    let status = build_with(&MachineImage::default(), &Podman, &dir, &mut |e| {
        if let ImageEvent::Step {
            step,
            total,
            instruction,
        } = &e
        {
            steps += 1;
            println!("{step}/{total} {instruction}");
        }
    })
    .await;
    assert_eq!(status, ImageStatus::Ready, "{status:?}");
    println!("{} ({steps} steps)", image_tag());
    assert!(Podman.succeeds(&exists_args(&image_tag())).await);
}

#[test]
fn the_machine_reaches_out_only_through_its_relay_and_chromium_keeps_its_sandbox() {
    assert!(text("Containerfile")
        .contains("COPY --chmod=0755 net-relay.py /usr/local/bin/cortex-net-relay"));
    assert!(text("start-desktop.sh").contains("cortex-net-relay &"));
    let relay = text("net-relay.py");
    assert!(relay.contains("/run/cortex-net/pool.sock") && relay.contains("\"127.0.0.1\", PORT"));
    let browser = text("browser.sh");
    assert!(browser.contains("--proxy-server=$CORTEX_PROXY"));
    // No background traffic of its own that would be put to the person as a blocked domain.
    assert!(browser.contains("--disable-background-networking"));
    assert!(browser.contains("--disable-component-update"));
    // A connection the app closed (it quit or restarted) is never handed to a program.
    assert!(text("net-relay.py").contains("app_reader.at_eof()"));
    let policy: serde_json::Value = serde_json::from_str(text("chromium-policy.json")).unwrap();
    assert_eq!(policy["BrowserNetworkTimeQueriesEnabled"], false);
    assert_eq!(policy["NetworkPredictionOptions"], 2);
    // Autofill and the password manager ask content-autofill.googleapis.com about every form
    // the agent opens.
    assert_eq!(policy["AutofillAddressEnabled"], false);
    assert_eq!(policy["AutofillCreditCardEnabled"], false);
    assert_eq!(policy["PasswordManagerEnabled"], false);
    assert!(text("Containerfile").contains("/etc/chromium/policies/managed/cortex.json"));
    // `--no-sandbox` only in the branch for a host without user namespaces.
    let launch = browser.split("exec chromium-browser").nth(1).unwrap();
    assert!(!launch.contains("--no-sandbox"));
    assert!(browser.contains("if ! unshare -U true"));
}

/// An agent that minimised or closed Chromium must still find a way to start it, and a terminal:
/// Fedora's menu built its entries with a helper that fails in this image.
#[test]
fn the_desktop_menu_starts_the_browser_and_a_terminal_directly() {
    let recipe = text("Containerfile");
    assert!(recipe.contains("COPY --chmod=0644 openbox-menu.xml /etc/xdg/openbox/menu.xml"));
    assert!(recipe.contains(r#"key="C-A-t""#));
    let menu = text("openbox-menu.xml");
    assert!(menu.contains(r#"<menu id="root-menu""#));
    for command in ["cortex-browser", "xterm"] {
        assert!(
            menu.contains(&format!("<command>{command}</command>")),
            "{command}"
        );
    }
    assert!(!menu.contains("execute="), "no pipe menu");
    assert!(
        !menu.contains(r#"name="Exit""#),
        "no way to end the desktop"
    );
}
