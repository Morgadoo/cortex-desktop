# Tasks: machine-domain-allowlist

## 1. Rules (pure, `cortex-machines`)

- [ ] 1.1 `egress.rs`: `is_private` moved from `cortex-sandbox` (re-exported there), IP-literal detection, request-head parsing (`CONNECT`, forward), the forward head rewrite, the decision with ports and modes, limits as constants (D3, D6)
- [ ] 1.2 `allowlist.rs`: entry normal form and refusals, matching (exact, `*.`), presets (D2)
- [ ] 1.3 Tests: every refusal of an entry; exact versus wildcard matching; IP literals in every form; private, mapped and embedded addresses; parsing and rewriting heads (Host mismatch, hop-by-hop, bare LF, oversized); ports; modes

## 2. The proxy (`toolkit/machines/proxy.rs`)

- [ ] 2.1 `Net` in `Machines`: live proxy per agent, policy, once, refused, blocked lists, events (D4, D5)
- [ ] 2.2 The pool: safe dial of `pool.sock` (`O_PATH`, `O_NOFOLLOW`, socket check, `/proc/self/fd`), four idle connections, semaphore of 64, backoff and end
- [ ] 2.3 Serving: head with limits, decision, `Resolve` and `Dial` seams, every address public and not the host's own, connect to the checked addresses, `CONNECT` and forward relays with byte, idle and life limits
- [ ] 2.4 Audit: `Kind::MachineNetwork` and `audit::machine_network` (host, port, method, status, bytes, agent; never paths) (D9)
- [ ] 2.5 Tests over loopback: allowed `CONNECT` and forward reach a local server; a host off the list fails and is reported; rebinding (a name resolving to 127.0.0.1, and to a public and a private address) is refused; IP literals are refused; `CONNECT` to port 22 is refused; a forward request with a different `Host` is refused; the audit entry holds no path; a symbolic link at `pool.sock` is not followed

## 3. The machine

- [ ] 3.1 `net-relay.py`; `start-desktop.sh` starts it; `browser.sh` uses the proxy, drops `--no-sandbox` (with the user-namespace check); `Containerfile` copies the relay; `image.rs` hashes it (D1, D8)
- [ ] 3.2 `MachineConfig { network: MachineNetwork, domains }` with the lenient read of R6.3's boolean; `lifecycle.rs` creates with `--network none` always, the mount, the proxy settings, `--cap-add=SYS_CHROOT`, label `off`/`proxy`; stop and destroy close the proxy; destroy removes the net folder (D2)
- [ ] 3.3 Tests: create arguments per mode; the label change recreates; old boolean is read
- [ ] 3.4 Rebuild the image under its new tag with the app's flow; the old tag is removed by that flow only

## 4. The agent and the turn

- [ ] 4.1 `agents/machine.rs`: `set_network(mode)`, domain add/remove/once, `ensure_network`, `network_view` (D2, D4)
- [ ] 4.2 `turn/tools/on_machine.rs`: `on_machine` moved out of `tools.rs`; ensure the proxy before an action; after it, the blocked-domain card (`machine__allow_domain`) and the sentence for the model (D5)
- [ ] 4.3 Commands: `chat_agent_machine_network(id, mode)`, `chat_agent_machine_net`, `chat_agent_machine_domain`; regenerate commands and types (D10)
- [ ] 4.4 Tests: the card is asked for a blocked host and Once / Always / Deny do what they say; a refused host is not asked again in the run; a headless run denies; the model's sentence

## 5. The window

- [ ] 5.1 `agent-machine-network.ts` and its model: modes, warning, list, add with inline refusal, presets, recently blocked with allow once / always; `chat://machine-network` redraws (D10)
- [ ] 5.2 `approvals.ts`: title and buttons for a blocked domain
- [ ] 5.3 Tests of the model (mode offered, warnings, preset entries already present)
- [ ] 5.4 Strings in five languages ("tu" in pt); CSS on tokens

## 6. Real run

- [ ] 6.1 On the host's rootless Podman, own Xvfb and a fresh HOME: an agent with an empty list fails to load example.com; after "Permitir este domínio" it loads; a direct-IP fetch from inside the container fails; screenshots
- [ ] 6.2 Remove the test containers, volumes and folders by name; log host changes in `~/Documentos/_Logs/system-changes/2026-12-17-cortex-agent-machine-image.md`

## 7. Review and checks

- [ ] 7.1 Security review written in design.md (bypasses: direct IP, rebinding, IPv6, other ports, redirects, WebSocket, the relay socket)
- [ ] 7.2 CONTRIBUTING "Before you push", `LC_ALL=C scripts/generate-types.sh --check`, `openspec validate machine-domain-allowlist --strict`
