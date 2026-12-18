# Tasks: network-egress-inventory

## 1. Mini apps without CDNs (C4)

- [x] 1.1 Bundle Chart.js 4.6.3 and D3 7.9.2 (`package.json`, `build-webview.mjs`), served at `/_vendor/` (`frames::LIBRARIES`) (D1)
- [x] 1.2 `APP_CSP` without remote hosts; the `canvas` tool's guidance names the built-in libraries and a system font stack (D2)
- [x] 1.3 `frames::offline_libraries` rewrites CDN addresses of the built-in libraries when an app's page is served (D2)
- [x] 1.4 Licences in `THIRD-PARTY-NOTICES.md`
- [x] 1.5 Tests: no remote host in any directive of the app policy; the libraries are served; CDN addresses become the bundled copies, other versions and packages stay

## 2. Updates only when chosen (M8)

- [x] 2.1 `update_checks` off by default; `updater::startup` skips the check unless turned on, and in Privado (D3)
- [x] 2.2 The welcome's last step asks once; Settings → Updates shows the switch and "Check now" (`chat_check_for_updates`)
- [x] 2.3 Tests: the default; `automatic_check` with Privado on and off; the schema's default matches
- [x] 2.4 Strings in five languages (pt with "tu")

## 3. Inventory and check (F3)

- [x] 3.1 `docs/network.md` and `docs/network-hosts.txt`
- [x] 3.2 `scripts/check-network.py` and `scripts/check-network-clients.txt`; in CI and in CONTRIBUTING (D4)
- [x] 3.3 Tried: a new URL and a new client in a file fail the check; the same in a comment or a test module do not

## 4. Checks

- [ ] 4.1 Run CONTRIBUTING's "Before you push", `LC_ALL=C scripts/generate-types.sh --check` and `openspec validate network-egress-inventory --strict`
- [ ] 4.2 In the app, on a fresh profile and without network: no connection at first start; a mini app draws a chart with the bundled Chart.js
