## Why

Phase R3 (Código) and versão pessoal 1. On 30 December 2026 the owner asked for one trusted store of code libraries for every language and project, which also watches them for compromised versions and known vulnerabilities, before version 1 (`docs/visao-do-dono.md`, last section). It builds on the isolation of report 08 §5.5: isolated commands have no network, so work that needs a library stops and asks for help. That day two games asked for in one sentence stopped for want of Three.js.

The comparison of existing solutions, with what was tried and the sources, is in `docs/armazem-de-bibliotecas.md`.

## What Changes

- **Three.js is built into the app**, beside Chart.js and D3, so games and 3D apps made in a chat work offline.
- **Cortex knows which packages each project uses**, from its lockfiles, and compares them on this computer with a list of malicious packages and known vulnerabilities.
- **Isolated commands can install packages.** `npm`, `pip`, `uv` and `cargo` reach one thing only: a store inside Cortex. It fetches from npm, PyPI and crates.io, checks what arrives and keeps one copy for every project. Commands still have no network.
- **Rules before a package enters.** Its checksum must match. A version reported as malicious never enters. A version younger than 7 days waits, and the previous one is used. A person is asked only in doubtful cases, in plain words.
- **A later report raises an alert** that names the projects affected and offers to replace the version.
- **A page, "Code packages"**: is everything fine, what needs me, and what to do. Details are behind advanced options.
- **Each project gets package caches of its own.** The cache folder shared by all tasks is no longer used, and nothing is imported from it.
- With Privado on, only what is already stored is used.

The store is written in Rust inside the app. No server is embedded (design D1).

## Capabilities

### New Capabilities
- `packages/store`: how isolated commands get packages, what is kept, and what leaves this computer.
- `packages/rules`: which versions enter, which wait, and when a person is asked.
- `packages/watch`: what each project uses, what is known against it, alerts and the page.

### Modified Capabilities
- `code/task-shell`: an isolated command reaches the store's socket, and its caches belong to its project.
- `artifacts/app-sandbox`: Three.js among the libraries built in for apps.

## Impact

- New crate `src-tauri/crates/cortex-packages` (no window, no network) and a small static helper that runs inside the isolation.
- `src-tauri/src/chat/toolkit/packages/`, `src-tauri/crates/cortex-machines/src/task_shell.rs`, `src-tauri/src/tools/connectors/bash/isolation.rs`, one commands file, the page and its entries in Código, the project page, Settings and Hoje.
- `src-tauri/src/chat/toolkit/canvas/frames.rs` and `scripts/build-webview.mjs` for Three.js.
- Two new `Purpose`s in the egress gate, new rows in `docs/network.md`, one new kind in the activity log, one new data format, `packages`, at version 1.
- Likely new dependencies: `rcgen` for the store's certificate and `pep440_rs` for Python versions. HTTP and TLS use what the app already has.
- New strings in the five languages.

**Platforms.** Watching works on Linux, macOS and Windows. The store needs isolated commands, so it is Linux only: the AppImage first, and the Flatpak after V1.3F. On macOS and Windows commands are not isolated and use the person's own tools, as today.

**Out of scope:** private registries and their tokens, publishing packages, packages taken straight from Git, languages other than JavaScript, Python and Rust, containers and system packages, licence rules, checking signatures and provenance, sharing unpacked files between projects, and the cloud service itself (design D13 says only what must fit it).
