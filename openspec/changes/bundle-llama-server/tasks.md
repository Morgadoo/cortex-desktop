# Tasks: bundle-llama-server

## 1. The pin and the script

- [x] 1.1 `llama-release.json` gains `source` (repository, the tag's commit, macOS x86_64)
- [x] 1.2 `scripts/fetch-llama-server.mjs`: target to platform, archive or source plan, download with SHA-256 check, unpack, keep the server, libraries under their load names and licences, `VERSION.txt`
- [x] 1.3 `scripts/fetch-llama-server.test.mjs` (plans, load names, kept files, a bad checksum, the licence), run by `npm test`
- [x] 1.4 `.gitignore`: `src-tauri/llama.cpp/`

## 2. The packages

- [x] 2.1 `src-tauri/tauri.llama.conf.json`: the resource folder, `.deb` and `.rpm` dependencies
- [x] 2.2 `tauri.conf.json`: `THIRD-PARTY-NOTICES.md` in every package's resources
- [x] 2.3 `release.yml`: run the script per target before `tauri-action`, pass the second config

## 3. The runtime

- [x] 3.1 `runtime::bundled`: the resource folder of each package, before the download
- [x] 3.2 Tests: the lookup order, each package's layout finds its copy before a downloaded one and falls back to it without, the source pin, the config and workflow agree with the script

## 4. Checks on a real build

- [x] 4.1 The script for Linux x64 (checksum, `--version`, `--list-devices`), and `--from-source` on Linux
- [x] 4.2 A `.deb` and an AppImage built with the config; the server and its libraries inside
- [x] 4.3 Offline (`unshare -rn`), fresh HOME, own Xvfb: the installed app finds the bundled server and answers with a tiny model in Privado

## 5. Docs and checks

- [x] 5.1 `docs/network.md`, `THIRD-PARTY-NOTICES.md`, `docs/releasing.md` (step and size), the plan and `versao-pessoal-1.md`
- [x] 5.2 No new user-facing strings (nothing to translate)
- [x] 5.3 CONTRIBUTING "Before you push", `check-network.py`, `generate-types.sh --check`, `openspec validate bundle-llama-server --strict`, `actionlint` if available
