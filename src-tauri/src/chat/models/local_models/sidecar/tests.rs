//! The sidecar's life cycle against `tests/fixtures/fake-llama-server.py`, a stand-in that
//! speaks the same flags, key and health check. Unix only: it runs the script by its shebang.

use super::*;

/// The fake server, copied out and made executable (the repository does not keep modes).
/// `cp` writes it, not this process: a program another test starts at that moment would inherit the
/// file still open for writing, and the fake would not start ("text file busy").
fn fake(dir: &Path) -> PathBuf {
    let path = dir.join("llama-server");
    let copied = std::process::Command::new("cp")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/fake-llama-server.py"
        ))
        .arg(&path)
        .status();
    assert!(copied.unwrap().success());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    path
}

fn quick() -> Sidecar {
    Sidecar::with_timing(Timing {
        health_timeout: Duration::from_secs(15),
        backoff: Duration::from_millis(20),
        backoff_cap: Duration::from_millis(100),
        stable_after: Duration::from_secs(60),
        max_crashes: 3,
    })
}

/// A model folder of its own, where the fake records each start.
fn model_dir(root: &Path, id: &str) -> PathBuf {
    let dir = root.join(id);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn records(dir: &Path) -> Vec<serde_json::Value> {
    std::fs::read_to_string(dir.join("record.jsonl"))
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

#[cfg(unix)]
fn alive(pid: u32) -> bool {
    // SAFETY: signal 0 only asks whether the process exists.
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

fn client() -> reqwest::Client {
    crate::support::http::client(Duration::from_secs(10)).unwrap()
}

async fn status_with(endpoint: &Endpoint, key: Option<&str>, path: &str) -> u16 {
    let mut request = client().get(format!("http://127.0.0.1:{}{path}", endpoint.port));
    if let Some(key) = key {
        request = request.bearer_auth(key);
    }
    request.send().await.unwrap().status().as_u16()
}

/// Waits until the server's pid is a new one, after a crash.
async fn next_pid(sidecar: &Sidecar, old: u32) -> u32 {
    for _ in 0..200 {
        if let Some(pid) = sidecar.pid().filter(|p| *p != old) {
            return pid;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no new server after the crash");
}

#[test]
fn the_arguments_bind_to_this_computer_with_a_long_context_and_tools() {
    let dir = tempfile::tempdir().unwrap();
    let launch = Launch {
        binary: PathBuf::from("llama-server"),
        model_dir: dir.path().to_path_buf(),
        model: "qwen2.5-0.5b".into(),
        target: Placement::Gpu.into(),
        mode: Mode::CHAT,
    };
    let text = |a: Vec<std::ffi::OsString>| {
        a.iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let plain = text(args(&launch, 4242));
    assert!(plain.contains("--host 127.0.0.1 --port 4242"), "{plain}");
    assert!(plain.contains("--ctx-size 32768"), "{plain}");
    assert!(plain.contains("--jinja"));
    assert!(plain.contains("--no-webui"));
    assert!(plain.contains("--offline"));
    assert!(plain.contains("--alias qwen2.5-0.5b"));
    assert!(!plain.contains("--mmproj"));
    assert!(!plain.contains("api-key"), "the key is never an argument");
    assert!(
        !plain.contains("--device"),
        "on the card, llama.cpp fits the layers itself"
    );
    let processor = Launch {
        target: Placement::Cpu.into(),
        ..launch.clone()
    };
    assert!(text(args(&processor, 4242)).contains("--device none --n-gpu-layers 0"));
    let named = Launch {
        target: Target {
            placement: Placement::Gpu,
            device: Some("Vulkan1".into()),
        },
        ..launch.clone()
    };
    let named = text(args(&named, 4242));
    assert!(named.contains("--device Vulkan1"), "{named}");
    assert!(!named.contains("--n-gpu-layers"));
    std::fs::write(dir.path().join("mmproj.gguf"), b"").unwrap();
    let vision = text(args(&launch, 4242));
    assert!(vision.contains(&format!(
        "--mmproj {}",
        dir.path().join("mmproj.gguf").display()
    )));
}

#[test]
fn retrieval_servers_get_their_role_a_short_context_and_no_gpu() {
    let dir = tempfile::tempdir().unwrap();
    let launch = |mode, placement: Placement| Launch {
        binary: PathBuf::from("llama-server"),
        model_dir: dir.path().to_path_buf(),
        model: "m".into(),
        target: placement.into(),
        mode,
    };
    let text = |a: Vec<std::ffi::OsString>| {
        a.iter()
            .map(|s| s.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let embed = text(args(&launch(Mode::EMBEDDING, Placement::Cpu), 1));
    assert!(embed.contains("--ctx-size 4096"), "{embed}");
    assert!(embed.contains("--embedding --pooling last"), "{embed}");
    assert!(embed.contains("--ubatch-size 4096"), "{embed}");
    assert!(embed.contains("--device none"), "{embed}");
    assert!(embed.contains("--host 127.0.0.1") && embed.contains("--offline"));
    let rerank = text(args(&launch(Mode::RERANKER, Placement::Cpu), 1));
    assert!(rerank.contains("--reranking"), "{rerank}");
    assert!(!rerank.contains("--embedding"), "{rerank}");
    assert!(rerank.contains("--device none"), "{rerank}");
    let chat = text(args(&launch(Mode::CHAT, Placement::Gpu), 1));
    assert!(!chat.contains("--device") && !chat.contains("--embedding"));
}

#[test]
fn every_key_is_new_and_long() {
    let (a, b) = (new_key(), new_key());
    assert_ne!(a, b);
    assert_eq!(a.len(), 64);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
}

#[cfg(unix)]
#[tokio::test]
async fn it_starts_answers_its_health_check_and_wants_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    let endpoint = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    assert_eq!(status_with(&endpoint, None, "/health").await, 200);
    assert_eq!(status_with(&endpoint, None, "/v1/models").await, 401);
    assert_eq!(
        status_with(&endpoint, Some("wrong"), "/v1/models").await,
        401
    );
    assert_eq!(
        status_with(&endpoint, Some(&endpoint.key), "/v1/models").await,
        200
    );
    // Asked again, the same server.
    let pid = sidecar.pid().unwrap();
    assert_eq!(
        sidecar
            .ensure(&binary, &model, "a", Placement::Gpu)
            .await
            .unwrap(),
        endpoint
    );
    assert_eq!(sidecar.pid(), Some(pid));
    assert_eq!(records(&model).len(), 1);
    sidecar.stop().await;
}

#[cfg(unix)]
#[tokio::test]
async fn the_key_travels_in_the_environment_and_the_users_llama_variables_do_not() {
    // As if the user's shell had them: they would open the server to the network.
    std::env::set_var("LLAMA_ARG_HOST", "0.0.0.0");
    std::env::set_var("LLAMA_ARG_UI", "1");
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    let endpoint = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    let record = &records(&model)[0];
    assert_eq!(
        record["env"],
        serde_json::json!({ "LLAMA_API_KEY": endpoint.key })
    );
    let args = record["args"].to_string();
    assert!(!args.contains(&endpoint.key));
    assert!(args.contains("\"--host\",\"127.0.0.1\""), "{args}");
    sidecar.stop().await;
}

#[cfg(unix)]
#[tokio::test]
async fn after_a_crash_it_comes_back_with_a_new_port_and_key() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    let first = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    let pid = sidecar.pid().unwrap();
    let _ = client()
        .post(format!("http://127.0.0.1:{}/crash", first.port))
        .send()
        .await;
    let new_pid = next_pid(&sidecar, pid).await;
    assert!(!alive(pid));
    let second = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    assert_eq!(sidecar.pid(), Some(new_pid));
    assert_ne!(second.key, first.key);
    assert_eq!(
        status_with(&second, Some(&first.key), "/v1/models").await,
        401,
        "the old key is no longer accepted"
    );
    assert_eq!(
        status_with(&second, Some(&second.key), "/v1/models").await,
        200
    );
    assert_eq!(records(&model).len(), 2);
    sidecar.stop().await;
}

#[cfg(unix)]
#[tokio::test]
async fn a_server_that_keeps_crashing_is_given_up_with_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let binary = dir.path().join("llama-server");
    std::fs::write(
        &binary,
        "#!/bin/sh\necho 'cannot load the model' >&2\nexit 1\n",
    )
    .unwrap();
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&binary, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    let err = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("cannot load the model"), "{err}");
    assert_eq!(sidecar.pid(), None);
    // The next request tries afresh, and fails the same way.
    assert!(sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .is_err());
}

#[cfg(unix)]
#[tokio::test]
async fn stopping_leaves_no_process() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    let pid = sidecar.pid().unwrap();
    assert!(alive(pid));
    sidecar.stop().await;
    assert!(!alive(pid));
    assert_eq!(sidecar.pid(), None);
}

#[cfg(unix)]
#[tokio::test]
async fn the_exit_hook_kills_it_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let sidecar = quick();
    sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap();
    let pid = sidecar.pid().unwrap();
    sidecar.shutdown();
    assert!(!alive(pid));
    // And it is not started again behind the app's back.
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(sidecar.pid(), None);
    assert_eq!(records(&model).len(), 1);
}

#[cfg(unix)]
#[tokio::test]
async fn dropping_the_sidecar_kills_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    let pid = {
        let sidecar = quick();
        sidecar
            .ensure(&binary, &model, "a", Placement::Gpu)
            .await
            .unwrap();
        sidecar.pid().unwrap()
    };
    assert!(!alive(pid));
}

#[cfg(unix)]
#[tokio::test]
async fn another_model_replaces_the_running_one() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let (a, b) = (model_dir(dir.path(), "a"), model_dir(dir.path(), "b"));
    let sidecar = quick();
    sidecar
        .ensure(&binary, &a, "a", Placement::Gpu)
        .await
        .unwrap();
    let first = sidecar.pid().unwrap();
    let endpoint = sidecar
        .ensure(&binary, &b, "b", Placement::Gpu)
        .await
        .unwrap();
    assert!(!alive(first));
    assert_ne!(sidecar.pid(), Some(first));
    assert_eq!(records(&b).len(), 1);
    assert_eq!(
        status_with(&endpoint, Some(&endpoint.key), "/v1/models").await,
        200
    );
    // Deleting a model that is not running leaves the server alone; deleting the running one
    // stops it.
    let pid = sidecar.pid().unwrap();
    assert!(!sidecar.stop_model("a"));
    assert!(alive(pid));
    assert!(sidecar.stop_model("b"));
    assert!(!alive(pid));
}

#[cfg(unix)]
#[tokio::test]
async fn out_of_card_memory_is_given_up_at_once_and_the_processor_works() {
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    std::fs::write(model.join("oom"), b"").unwrap();
    let sidecar = quick();
    let err = sidecar
        .ensure(&binary, &model, "a", Placement::Gpu)
        .await
        .unwrap_err();
    assert!(super::super::gpu::out_of_memory(&err.to_string()), "{err}");
    assert_eq!(records(&model).len(), 1, "not tried again on the card");
    sidecar
        .ensure(&binary, &model, "a", Placement::Cpu)
        .await
        .unwrap();
    let args = records(&model)[1]["args"].to_string();
    assert!(
        args.contains(r#""--device","none","--n-gpu-layers","0""#),
        "{args}"
    );
}

/// A card that always reads as empty, so the manager tries it first.
struct EmptyCard;

impl super::super::gpu::Probe for EmptyCard {
    fn read(&self) -> Option<super::super::gpu::Card> {
        Some(super::super::gpu::Card {
            vram: Some(super::super::gpu::Vram {
                total_mb: 4_000,
                free_mb: 4_000,
            }),
            device: None,
        })
    }
}

#[cfg(unix)]
#[tokio::test]
async fn the_chat_model_falls_back_to_the_processor_through_the_manager() {
    use super::super::gpu::{GpuMemory, Owner, NO_ROOM};
    let dir = tempfile::tempdir().unwrap();
    let binary = fake(dir.path());
    let model = model_dir(dir.path(), "a");
    std::fs::write(model.join("oom"), b"").unwrap();
    let sidecar = Arc::new(quick());
    let gpu = GpuMemory::new(Arc::new(EmptyCard));
    let unload = {
        let sidecar = sidecar.clone();
        move || sidecar.shutdown()
    };
    let endpoint = super::super::server::serve(
        &gpu,
        &sidecar,
        unload,
        &binary,
        &model,
        "a",
        super::super::gpu::Wanted::InUse,
        super::CONTEXT,
    )
    .await
    .unwrap()
    .value;
    assert_eq!(
        status_with(&endpoint, Some(&endpoint.key), "/v1/models").await,
        200
    );
    assert_eq!(
        gpu.placement(Owner::Chat),
        Some(("a".into(), Placement::Cpu))
    );
    // The first turn says so; it keeps the model until it ends.
    let turn = gpu.hold(Owner::Chat, "a").unwrap();
    assert_eq!(turn.notice, Some(NO_ROOM));
    let starts = records(&model);
    assert_eq!(starts.len(), 2);
    assert!(!starts[0]["args"].to_string().contains("--device"));
    assert!(starts[1]["args"]
        .to_string()
        .contains(r#""--device","none""#));
}

/// R5.4 with fakes: on an 8 GB computer, Equilibrado's table model is planned with its
/// projector, and once its files are there it starts on the (fake) `llama-server` with
/// `--mmproj` and the 8 GB tier's context.
#[cfg(unix)]
#[tokio::test]
async fn equilibrado_on_8_gb_downloads_and_runs_the_4b_with_its_projector() {
    use super::super::device::{self, Hardware, Stored};
    use crate::chat::profiles::Profile;
    let data = tempfile::tempdir().unwrap();
    let root = data.path().join("models");
    std::fs::create_dir_all(&root).unwrap();
    let eight = Hardware {
        ram_total_mb: Some(8 * 1024),
        ram_free_mb: Some(6 * 1024),
        ..Hardware::default()
    };
    device::save(
        &root,
        &Stored {
            hardware: Some(eight),
            ..Stored::default()
        },
    )
    .unwrap();
    // The pick, and what its download fetches.
    let id = device::load(&root)
        .model_for(Profile::Balanced)
        .flatten()
        .unwrap();
    assert_eq!(id, "qwen3.5-4b");
    let vision = device::Candidate::of(id, Profile::Balanced).unwrap().vision;
    let files = super::super::files_to_fetch(super::super::entry(id).unwrap(), vision);
    let names: Vec<&str> = files.iter().map(|f| f.name).collect();
    assert_eq!(names, ["model.gguf", "mmproj.gguf"]);
    // The download, faked: the files in place and the folder marked complete.
    let dir = model_dir(&root, id);
    for name in names {
        std::fs::write(dir.join(name), b"").unwrap();
    }
    std::fs::write(dir.join(".complete"), b"").unwrap();
    assert!(super::super::installed_for(&root, id, true));
    // The run, through the graphics card's manager, as a chat turn starts it.
    let context = super::super::chat_context(&root);
    assert_eq!(context, 16_384);
    let binary = fake(data.path());
    let sidecar = Arc::new(quick());
    let gpu = super::super::gpu::GpuMemory::new(Arc::new(EmptyCard));
    let unload = {
        let sidecar = sidecar.clone();
        move || sidecar.shutdown()
    };
    let endpoint = super::super::server::serve(
        &gpu,
        &sidecar,
        unload,
        &binary,
        &dir,
        id,
        super::super::gpu::Wanted::InUse,
        context,
    )
    .await
    .unwrap()
    .value;
    assert_eq!(
        status_with(&endpoint, Some(&endpoint.key), "/v1/models").await,
        200
    );
    let args = records(&dir)[0]["args"].to_string();
    assert!(args.contains(r#""--ctx-size","16384""#), "{args}");
    assert!(args.contains("--mmproj"), "{args}");
    assert!(args.contains(r#""--alias","qwen3.5-4b""#), "{args}");
    sidecar.shutdown();
}

/// The cause of `another_model_replaces_the_running_one` failing now and then: the port picked
/// for the new server was taken by another test's server before it bound it, that server
/// answered `/health`, and the sidecar reported it ready with a key it refuses (401). A server
/// that does not hold this start's key is a lost port now, not a ready one.
#[cfg(unix)]
#[tokio::test]
async fn a_server_with_another_key_on_the_port_is_not_ours() {
    let dir = tempfile::tempdir().unwrap();
    let launch = Launch {
        binary: fake(dir.path()),
        model_dir: model_dir(dir.path(), "a"),
        model: "a".into(),
        target: Placement::Cpu.into(),
        mode: Mode::CHAT,
    };
    let port = free_port().unwrap();
    // Someone else's server holds the port.
    // Another test forking while `fake` still had the copy open for writing can make the first
    // exec fail with "text file busy"; that is the test machine, not the sidecar.
    let mut tries = 0;
    let _theirs = loop {
        match spawn(&launch, port, "theirs") {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 20 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(50));
            }
            other => break other.unwrap(),
        }
    };
    let client = client();
    let up = async {
        while client
            .get(format!("http://127.0.0.1:{port}/health"))
            .send()
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(15), up)
        .await
        .unwrap();
    assert!(holds_key(&client, port, "theirs").await);
    assert!(!holds_key(&client, port, "ours").await);
    // Ours: still alive, its port lost. The health wait says so instead of "ready".
    let ours = Proc {
        child: std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .unwrap(),
        output: Arc::default(),
    };
    let slot: Slot = Arc::new(Mutex::new(Some(ours)));
    let (_stop_tx, mut stop) = watch::channel(false);
    let health = healthy(&slot, port, "ours", Duration::from_secs(10), &mut stop).await;
    assert!(health == Health::Exited, "a foreign server is not ready");
}
