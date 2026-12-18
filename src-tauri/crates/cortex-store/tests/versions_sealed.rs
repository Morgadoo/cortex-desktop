//! Versions of what Cortex keeps for itself (R8.9 `single-version-mechanism`) are sealed like
//! every artifact, with the switch off. A test binary of its own: the at-rest key is
//! process-wide.

use cortex_store::{at_rest, versions};
use serde_json::json;

const SECRET: &str = "Ana prefers the merger talks on Friday";

#[test]
fn versions_are_sealed_with_the_switch_off() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path();
    assert!(!at_rest::marker(config).enabled);
    at_rest::unlock(config.to_path_buf(), Some([5u8; 32]));
    let before = json!([{ "title": "Notes", "body": SECRET }]);
    let after = json!([{ "title": "Notes", "body": format!("{SECRET}, at noon.") }]);
    versions::keep(config, "knowledge", "pages", &before, &after).unwrap();
    let store = config.join("chat/artifact-store");
    let files: Vec<_> = walkdir::WalkDir::new(&store)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| e.into_path())
        .collect();
    assert!(!files.is_empty());
    for path in &files {
        let raw = std::fs::read(path).unwrap();
        assert!(
            raw.starts_with(at_rest::MAGIC),
            "{} is sealed",
            path.display()
        );
        assert!(
            !String::from_utf8_lossy(&raw).contains("merger"),
            "{} leaks content",
            path.display()
        );
    }
    assert!(!config.join("chat/versions").exists());
    let earlier = versions::list(config, "knowledge", "pages").unwrap();
    assert_eq!(earlier.len(), 1);
    assert_eq!(earlier[0].value, before);
}
