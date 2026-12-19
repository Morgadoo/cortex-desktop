//! Prepare Tauri assets and identify development builds without requiring Git.

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn development_revision() -> Option<String> {
    // release.yml builds v* tags. Local optimized builds still need a revision.
    if std::env::var("GITHUB_REF").is_ok_and(|r| r.starts_with("refs/tags/v")) {
        return None;
    }
    let mut revision = git(&["rev-parse", "--short", "HEAD"])?;
    if revision.is_empty() || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    // Resolve paths through Git: linked worktrees have their own HEAD and index.
    for file in ["HEAD", "index"] {
        if let Some(path) = git(&["rev-parse", "--git-path", file]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if let Some(path) = git(&["symbolic-ref", "-q", "HEAD"])
        .and_then(|branch| git(&["rev-parse", "--git-path", &branch]))
    {
        println!("cargo:rerun-if-changed={path}");
    }
    if !git(&["status", "--porcelain"])?.is_empty() {
        revision.push('*');
    }
    Some(revision)
}

fn main() {
    println!("cargo:rerun-if-env-changed=GITHUB_REF");
    if let Some(revision) = development_revision() {
        println!("cargo:rerun-if-changed=src");
        println!("cargo:rerun-if-changed=crates");
        println!("cargo:rerun-if-changed=../webview");
        println!("cargo:rustc-env=CORTEX_DEV_REVISION={revision}");
    }
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-env-changed=CORTEX_UPDATE_MANIFEST_URL");
    println!("cargo:rerun-if-env-changed=CORTEX_RELEASES_REPO");

    let dist = std::path::Path::new("dist");
    if dist.exists() {
        for entry in walk_dist(dist) {
            println!("cargo:rerun-if-changed={}", entry.display());
        }
    }

    tauri_build::build()
}

fn walk_dist(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut paths = Vec::new();
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return paths;
    };
    for entry in read_dir.flatten() {
        let path = entry.path();
        paths.push(path.clone());
        if path.is_dir() {
            paths.extend(walk_dist(&path));
        }
    }
    paths
}
