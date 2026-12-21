//! Offline registry fixtures; no package runner or downloaded code is executed.
use super::*;
use serde_json::json;

fn fixture() -> Value {
    json!({"agents":[{"id":"demo","name":"Demo","distribution":{
        "npx":{"package":"@demo/agent@1.2.3","args":["--acp"]},
        "uvx":{"package":"demo-agent@1.0"},
        "binary":{(platform()):{"archive":"https://github.com/demo/fixture/releases/download/v1/demo.zip","cmd":"./demo","sha256":"a".repeat(64)}}
    }}]})
}

#[test]
fn only_structured_launchers_and_verified_host_distributions() {
    let mut index = fixture();
    let entries = parse(&index).unwrap();
    assert_eq!(entries.len(), 3);
    assert_eq!(
        entries[0].agent.args,
        ["--yes", "--", "@demo/agent@1.2.3", "--acp"]
    );
    assert_eq!(entries[1].agent.args, ["demo-agent@1.0"]);
    let dist = &mut index["agents"][0]["distribution"];
    dist["npx"]["package"] = json!("--call=sh");
    dist["uvx"]["args"] = json!(["; exit"]);
    dist["binary"][platform()]["sha256"] = json!("abc");
    assert!(parse(&index).unwrap().is_empty());
    assert!(!allowed("https://github.com.example/demo"));
}

#[tokio::test]
async fn refuses_unconfirmed_stale_and_private_requests_before_download() {
    let dir = egress::private_folder(false);
    let entries = parse(&fixture()).unwrap();
    let key = entries[2].offer.selection.clone();
    let catalog = Catalog(tokio::sync::Mutex::new(entries));
    assert_eq!(
        catalog
            .install(dir.path(), &key, false)
            .await
            .unwrap_err()
            .to_string(),
        invalid().to_string()
    );
    assert_eq!(
        catalog
            .install(dir.path(), "stale", true)
            .await
            .unwrap_err()
            .to_string(),
        invalid().to_string()
    );
    assert!(catalog.install(dir.path(), &key, true).await.is_err());
    assert!(catalog.open(dir.path()).await.is_err());
    assert!(acp::load(dir.path()).is_empty());
}

#[test]
fn integrity_precedes_extraction_and_only_the_selected_file_is_copied() {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for member in ["../escape", "demo"] {
        zip.start_file(member, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(member.as_bytes()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let mut artifact = parse(&fixture()).unwrap().pop().unwrap().binary.unwrap();
    let mut out = vec![];
    assert!(artifact.extract(&bytes, &mut out).is_err());
    assert!(out.is_empty());
    artifact.digest = format!("{:x}", Sha256::digest(&bytes));
    artifact.extract(&bytes, &mut out).unwrap();
    assert_eq!(out, b"demo");
}

#[test]
fn a_synthetic_agent_is_available_to_tasks_without_replacing_manual_entries() {
    let dir = tempfile::tempdir().unwrap();
    let mut entry = parse(&fixture()).unwrap().pop().unwrap();
    let mut manual = entry.agent.clone();
    manual.id = "manual".into();
    acp::save(dir.path(), &[manual.clone()]).unwrap();
    let bytes = b"\x7fELF synthetic fixture";
    let mut artifact = entry.binary.unwrap();
    artifact.digest = format!("{:x}", Sha256::digest(bytes));
    let file = artifact.publish(dir.path(), bytes).unwrap();
    entry.agent.command = file.to_str().unwrap().into();
    register(dir.path(), entry.agent.clone(), Some(file)).unwrap();
    let reference = "acp/registry-demo";
    assert!(acp::models(dir.path())
        .iter()
        .any(|m| m.reference == reference));
    let selected = acp::find(dir.path(), reference).unwrap();
    assert_eq!(
        std::fs::read(acp::program(&selected).unwrap()).unwrap(),
        bytes
    );
    assert!(register(dir.path(), entry.agent, None).is_err());
    assert_eq!(acp::load(dir.path()), [manual, selected]);
}
