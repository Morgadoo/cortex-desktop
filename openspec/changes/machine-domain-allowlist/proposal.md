## Why

Roadmap phase **R6 (Agentes)**, package R6.12, from decision **C8** ("Rede de uma máquina nova: lista de domínios, vazia no início") and report 07 §5.2, §6.6, §8, §10 point 2 and F3 ("Rede `--internal` + proxy com lista de domínios por agente"). R6.3 gave each machine an on/off network switch, and "on" meant the whole internet, the local network and the host: the option C8 calls not recommended. R6.4 left its irreversible-action check to the model's own `irreversible` flag and wrote that the proxy is "required before R6.12 gives machines network". Goal point 5 ("agentes com máquina própria") needs machines that can browse without being able to reach anything the person did not approve.

## What Changes

- **No direct egress.** Every machine runs with `--network none`: a loopback and nothing else. The only way out is an HTTP proxy that the app runs. A small relay in the image owns a Unix socket in a folder the app mounts, and the app keeps connections open into it. SELinux stays on: a container may not connect to a socket outside it, but the app may connect to one the container owns.
- **The proxy** (HTTP `CONNECT` and HTTP forward, TLS never intercepted) lets a request through only when its host is on that agent's list (exact host, or `*.domain` for subdomains). The proxy resolves DNS, not the machine. IP literals are refused, and so are names that resolve to a private, loopback, link-local, reserved or host-own address. Every resolved address is checked and the connection goes to the checked address, so DNS rebinding cannot swap it. `CONNECT` goes to port 443 only and forward requests to port 80 only. Head size, time, byte and connection limits apply.
- **The list.** One per agent, empty for a new machine, so nothing can be reached until the person approves a domain. The agent's Machine section shows the list with add and remove, offers presets without applying them ("Pesquisa" → DuckDuckGo, "Wikipédia", "Mapas" → OpenStreetMap), and lists the domains blocked recently, each with "Permitir uma vez" or "Permitir sempre".
- **When the agent is blocked**, its `computer` call comes back with one clear sentence. In a chat, the person also sees an approval card, "O agente tentou aceder a X", with "Permitir este domínio" (for as long as the machine runs), "Permitir sempre" (added to the list) or "Recusar".
- **The switch becomes three modes**: "Sem rede", "Só domínios aprovados" (the default for a new machine, C8) and "Internet aberta". The last is advanced only, not recommended, and comes with a warning. It still goes through the proxy, which keeps the local network and the host out of reach and logs every request.
- **A safeguard that does not depend on the model:** a domain the person has not approved is never reached, whatever the model says about its action. The first request to each new domain waits for the person, whether it reads or sends. The design explains why the proxy cannot tell reads from sends inside HTTPS without intercepting TLS, and what that leaves to R6.4 and R6.6.
- **Audit.** Every allowed and blocked request goes to the activity log (R6.11) as a `machine_network` entry with the host, port, method, status, bytes and agent. Never a path, query string, header, cookie or body.
- **Chromium's own sandbox is turned on.** The machine keeps only `CAP_SYS_CHROOT`, which Podman's default seccomp profile needs before it allows the `chroot` call the sandbox makes. Chromium then drops `--no-sandbox`. The image changes, so its tag changes, and the old tag is removed by the app's own build (R6.3 D7).
- A security review in design.md, covering proxy bypass by direct IP, DNS rebinding, IPv6, `CONNECT` to other ports, redirects, WebSocket, the relay socket, and host-side link attacks.
- Strings in five languages ("tu" in pt); CSS on tokens.

## Capabilities

### New Capabilities

- `agents/machine-network`: the proxy, the per-agent list and its three modes, blocking and approving domains, the safeguard that does not depend on the model, the audit of requests, and Chromium's sandbox.

### Modified Capabilities

- `agents/machine-lifecycle`: "Machines are created locked down, without network by default" is replaced by "Machines are created locked down, with network only through the app's proxy". A machine never gets a network of its own, and the R6.3 on/off switch becomes the three modes.

## Out of scope

- The credential broker (F3): injecting secrets at the proxy.
- `browser_act` and `terminal` inside the machine (F3), and MCP servers inside the machine.
- TLS interception, and any check of what a request inside HTTPS contains.
- Ports other than 443 for `CONNECT` and 80 for plain HTTP, and protocols other than HTTP(S). For example, `git` over SSH and plain `ws://`.
- Docker (F2), krun or gVisor (F4), and snapshots (R6.13).
- macOS and Windows: machines are Linux-only (R6.1, C7). Nothing changes there.

## Impact

- `src-tauri/crates/cortex-machines`: new `egress.rs` (address rules, request heads, the decision) and `allowlist.rs` (entries, matching, presets). Both are pure and tested. `cortex-sandbox` reuses the address rule instead of keeping its own copy.
- `src-tauri/src/chat/toolkit/machines/`: new `proxy.rs` (the per-agent relay pool, serving, DNS and connecting, limits, events and audit). `lifecycle.rs` creates the container with the relay mount, the proxy settings and `SYS_CHROOT`. `MachineConfig` gains `network: MachineNetwork` and `domains`.
- `assets/desktop/`: new `net-relay.py`. `start-desktop.sh` starts the relay, and `browser.sh` uses the proxy and drops `--no-sandbox`. New image tag.
- `automation/agents/machine.rs`, `turn/tools` (the blocked-domain card after a machine action), `storage/audit` (`Kind::MachineNetwork`), and commands in `agents_commands.rs`.
- Webview: the network part of the agent's Machine section moves to a new `agent-machine-network.ts` with a tested model, and the approval card gets wording for a blocked domain.
- No data migration (the project rule). An `Agent.machine.network` stored as R6.3's boolean is still read: `true` becomes "Só domínios aprovados" with an empty list, and `false` becomes "Sem rede".
