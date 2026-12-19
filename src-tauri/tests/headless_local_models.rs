//! Exercise real pre-window startup. Linux keeps config and local data separate and
//! lets us isolate the child from the desktop keychain with a private bus address.
#![cfg(target_os = "linux")]

use cortex_store::data_folder::{current_versions, write_manifest, Manifest};
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn private_prompt_uses_an_installed_model_without_a_window() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("config");
    let data = home.path().join("data");
    let app = "io.github.morgadoo.cortex-desktop";
    let profile = config.join(app);
    fs::create_dir_all(profile.join("chat")).unwrap();
    let manifest = Manifest::new(&current_versions(), env!("CARGO_PKG_VERSION"));
    write_manifest(&profile, &manifest).unwrap();
    fs::write(
        profile.join("chat/providers.json"),
        r#"{"profiles":{"private":true}}"#,
    )
    .unwrap();

    let model = data.join(app).join("models/qwen3.5-4b");
    fs::create_dir_all(&model).unwrap();
    for file in ["model.gguf", "mmproj.gguf", ".complete"] {
        fs::write(model.join(file), []).unwrap();
    }
    let server = home.path().join("llama-server");
    fs::write(&server, include_bytes!("fixtures/fake-llama-server.py")).unwrap();
    fs::set_permissions(&server, fs::Permissions::from_mode(0o700)).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_cortex-desktop"))
        .current_dir(home.path())
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", config)
        .env("XDG_DATA_HOME", data)
        .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
        .env("CORTEX_LLAMA_SERVER", server)
        .args(["-p", "Hello", "--model", "local/qwen3.5-4b"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        "local-answer"
    );
    assert!(model.join("record.jsonl").is_file());
}
