# Tasks

## 1. Bind checks to the intended destination

- [x] 1.1 Add a validated, explicit compatible-server model check in the Rust model layer and expose it to the welcome. Test invalid URLs, path prefixes, missing keys, policy denial, 401/403, timeouts, redirects, malformed and empty lists and zero fallback requests. Update generated commands, types and network inventory where needed.
- [x] 1.2 Add webview core rules and tests for a fresh key, exact destination, stale results, list selection, retaining models and confirming replacement. Prove a refused or obsolete check cannot save.

## 2. First-run experience

- [x] 2.1 Add the compatible service to step two with labelled URL, destination notice, masked key and model choice. Preserve existing providers, privacy, local-first order, keyboard navigation, Skip, Back and distinct secure storage failures. Run the catalog and translate into pt, es, fr, de and ar. Linux checks: Back after a checked server saves nothing, Skip connects nothing and contacts no server, and a restart forces neither; keychain failures show distinct messages (provider-storage-help).
- [x] 2.2 Verify a fresh profile in isolated Linux WebKitGTK with loopback test servers and a synthetic key. Check no contact before explicit action, the first chat's endpoint and model, persistence after restart, keyboard and RTL layouts. Capture safe before/after screenshots and record outstanding macOS/Windows checks. Linux on the merged branch: the `compatible` journey passed 4/4 (one listing at the new prefix, replacement confirmed, the first chat and the chat after a restart use the checked model and prefix), and a keyboard-only Arabic run passed 3/3 (right to left, address kept left to right, no request before Enter). macOS and Windows WebKit runs are still outstanding.

## 3. Integration

- [x] 3.1 Review against provider-storage-help, update the plan and track, validate all OpenSpec changes strictly and run the checks listed in CONTRIBUTING.md under “Before you push”. Done with provider-storage-help stacked on top: 815 web tests and 9 script tests, 166 strict OpenSpec items, generated types and commands, gates, fmt, workspace Clippy and 2,301 Rust tests passed with none failing.
