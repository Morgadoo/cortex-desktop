## Context

R6.3 creates each agent's machine as a rootless Podman container labelled `cortex.machine.agent=<id>`. It runs with `--cap-drop=all`, `no-new-privileges` and `--userns=keep-id`, and with `--network none` unless the agent's `MachineConfig.network` switch is on. When the switch is on, the container gets Podman's default network (pasta): the whole internet, and through it whatever the host can reach. R6.4 lets an agent click and type inside the machine with fewer approvals, and asks before an action only when the model sets `irreversible` or names a send or pay in its `intent`. R6.5 reaches the machine's VNC with `podman exec -i` and a bash relay, so no port is published. R6.11 keeps one sealed, hash-chained activity log. R6.2's Chromium runs with `--no-sandbox`.

C8 decides that a new machine's network is a list of approved domains, empty at first. Report 07 §5.2 sketches an `--internal` network with a sidecar proxy, and §8 asks for the private-address rule that `cortex-sandbox` already applies.

## Goals / Non-Goals

**Goals:** a machine never gets a network path of its own; the app's proxy is its only way out; one list per agent, empty for a new machine; the person approves a domain when the agent first tries it; a safeguard that does not depend on the model's labels; every request in the activity log; Chromium's sandbox on, or a written reason why not.

**Non-Goals:** TLS interception, a credential broker, tools other than `computer` inside the machine, protocols other than HTTP(S), and macOS or Windows (machines are Linux-only, C7).

## Decisions

### D1. No network in the machine; one relay socket out (why not `--internal`)

Every machine is created with `--network none`, whatever its mode. Its network namespace has a loopback and nothing else: no route, no DNS, no gateway, and no path to the host's loopback. When the mode is not "Sem rede", the container also gets:

- `-v <config>/machines/net/<agent>:/run/cortex-net:Z`: a folder of the app's, relabelled privately for this container;
- the image's relay (`net-relay.py`, started by `start-desktop.sh` when `/run/cortex-net` exists). It owns `127.0.0.1:3128` inside the machine and the Unix socket `/run/cortex-net/pool.sock`;
- `-e CORTEX_PROXY=http://127.0.0.1:3128`, plus `http_proxy`, `https_proxy` and `no_proxy=localhost,127.0.0.1` in both cases. Chromium gets `--proxy-server` from `browser.sh`.

The app keeps a few connections open into `pool.sock` (the pool, D4). When a program in the machine connects to port 3128, the relay joins its connection, byte for byte, to one of the app's idle connections. The relay decides nothing. All policy runs in the app.

**Why the app connects in.** It was measured on this host, with Fedora 45, Podman 6.2.1 and SELinux enforcing. A process in a container (`container_t`) cannot connect to a socket that an app outside it (`unconfined_t`) listens on. Only `--security-opt label=disable` made that work, and it removes SELinux confinement from the whole machine. The other direction, the app connecting to a socket the container owns, is allowed. The relay therefore listens and the app dials.

**Alternatives considered.**

- An `--internal` Podman network with a sidecar proxy container (report 07 §5.2). It means two containers per agent, a second image, and a sidecar that still has to reach the app's policy. The internal network also still gives the machine an interface, an address and the netavark DNS.
- pasta with port forwarding to the host's loopback. pasta cannot drop general outbound traffic while it forwards one port, so the machine would keep a route out.
- `label=disable`, rejected above.

`--network none` with one socket is the smallest surface: there is no packet path to filter, so there is nothing to get wrong.

**Python in the image.** The image already has `python3`, which Chromium's packages pull in, so the relay adds a 60-line script and no package. `socat` could not do it: it has no pool of listeners.

### D2. Modes and the list (`MachineConfig`, layer 1)

`MachineConfig { network: MachineNetwork, domains: Vec<String> }`, with `MachineNetwork = none | approved | open`:

| Mode | pt label | Mount and proxy | Proxy lets through |
|---|---|---|---|
| `none` | Sem rede | no mount, no proxy settings | nothing (no proxy runs) |
| `approved` | Só domínios aprovados | yes | hosts on the list, or allowed for this run of the machine |
| `open` | Internet aberta (advanced) | yes | every public host |

- **Default.** A new machine is `approved` with an empty list (C8): nothing can be reached, and the first attempt asks the person.
- **No migration.** A stored R6.3 boolean is read leniently: `true` becomes `approved`, `false` becomes `none`. An unknown value becomes `none`.
- **Changing modes.** Choosing `none` closes the proxy at once, so the machine loses its network immediately. Leaving `none` changes the container's mount, so it applies at the next start. R6.3 already recreates the container when its `cortex.machine.network` label (now `off` or `proxy`) differs. Changing between `approved` and `open`, or editing the list, applies to the next request without a restart.
- **"Internet aberta"** still goes through the proxy. It is "any public host", not "the host's network". Private ranges, the host's own addresses and IP literals stay blocked, and every request is logged. It is offered only under "Mostrar opções avançadas", with a warning, and shown to everyone once it is chosen, as R6.3's switch was.

**Entries** (`cortex-machines/src/allowlist.rs`, pure):

- `example.com` matches that host only.
- `*.example.com` matches any name below it, but not `example.com` itself.
- Entries are lowercased, and a trailing dot, scheme, port, path and spaces are dropped.
- International names are stored in their ASCII (`xn--`) form. `url::Host` converts them in the toolkit before the pure check.
- Refused entries: IP literals, a bare `*`, `*.com` and any wildcard with fewer than two labels after `*.`, wildcards anywhere but the front, labels that are not letters, digits and `-`, and names longer than 253 characters.
- At most 200 entries per agent.

**Presets** live in the window's model (`agent-machine-network-model.ts`), since only the page offers them. They are offered but never applied by themselves:

- "Pesquisa": `duckduckgo.com`, `*.duckduckgo.com`.
- "Wikipédia": `wikipedia.org`, `*.wikipedia.org`, `*.wikimedia.org`.
- "Mapas": `openstreetmap.org`, `*.openstreetmap.org`.

Report 07 §8 warns that broad domains such as `github.com` or pastebins carry data out, so no preset holds a site where anyone can publish.

**Allowed for this run** (`once`): a set per agent, held in memory by the proxy (D4), and emptied when the machine stops or the app quits. The domains the person refused are held the same way, so one blocked page does not raise the same card again and again.

### D3. The proxy's decision (`cortex-machines/src/egress.rs`, pure)

For each connection, the proxy reads one request head, at most 16 KiB within 10 s, and decides in this order:

1. **Parse.**
   - `CONNECT host:port HTTP/1.x` is a tunnel.
   - `METHOD http://host[:port]/… HTTP/1.x` is a forward request.
   - Anything else (an origin-form request, `https://` in the forward form, a missing `Host`, a malformed line, or a request split across lines with a bare `\n`) gets `400`.
2. **Host.** The host is lowercased and a trailing dot is dropped. An IP literal is refused with `403`. That includes the IPv4 and IPv6 forms and the numeric forms `inet_aton` accepts (`2130706433`, `0x7f.1`, `0177.0.0.1`): a name whose last label is all digits or starts with `0x` is treated as a literal. So are names that are not plain LDH labels.
3. **Port.** `CONNECT` goes to 443 only. A forward request goes to 80 only. Anything else gets `403`.
4. **List.** In `approved` mode, the host must match the list or the run's `once` set. Otherwise the request is blocked with `403` and reported (D5). In `open` mode, any host passes this step.
5. **Resolve.** The proxy resolves the name, within 5 s, through the host's resolver. **Every** address returned must be public (D6) and must not be one of the host's own addresses. If any is not, the request is refused with `403` ("resolves to a private address"). A name that mixes a public and a private answer is a rebinding attempt, not a choice.
6. **Connect** to the checked addresses only, in order, within 10 s each. There is no second lookup, so a short TTL cannot swap the address between the check and the connection.
7. **Relay.**
   - For `CONNECT`, the proxy answers `200 Connection established` and copies bytes. TLS is not touched.
   - For a forward request, the head is rewritten:
     - to origin form;
     - `Host` set to the URL's authority (a different `Host` header gets `400`, so a request cannot be fronted to another site on the same server);
     - hop-by-hop headers dropped (`Proxy-*`, `Connection` and the headers it names, `Keep-Alive`, `Upgrade`, `TE`, `Trailer`);
     - `Connection: close` added.

     The body follows unchanged. A redirect comes back to the browser, which makes a new request through the proxy, and that request is checked as any other.

**Limits.**

| Limit | Value |
|---|---|
| Request head | 16 KiB within 10 s |
| DNS lookup | 5 s |
| Each connect | 10 s |
| A connection with no bytes in either direction | closed after 120 s |
| A connection's life | at most 1 h |
| Bytes on one connection | 1 GiB in each direction |
| Connections open per agent (idle pool included) | 64 |

Above the connection limit, the pool waits, and new connections queue in the relay for up to 10 s.

### D4. The proxy in the app (`toolkit/machines/proxy.rs`, layer 1)

`Machines` gains `net: proxy::Net`, a map from agent to its live proxy. No new static.

- **The live proxy of an agent** holds:
  - the policy (mode, list, `once`, refused), behind a lock;
  - a stop signal;
  - the recently blocked hosts (at most 20, newest first);
  - the hosts blocked since the agent's last action, which the turn reads (D5).
- **The pool.** Four tasks each dial `pool.sock` and wait for the first byte. On the first byte, a task hands the connection to `serve` and dials again. A semaphore of 64 counts idle and active connections together. A failed dial retries with backoff, from 0.1 s up to 2 s. The pool ends by itself after 60 s without a successful dial (the machine stopped).
- **Dialling safely.** The container can write in `/run/cortex-net`, so it could put a symbolic link at `pool.sock` that points at, for example, the host's Podman socket. The app therefore never connects to the path:
  1. It opens the folder with `O_PATH | O_DIRECTORY | O_NOFOLLOW`.
  2. It opens `pool.sock` in that folder with `O_PATH | O_NOFOLLOW`.
  3. It requires `fstat` to report a socket owned by the person's user.
  4. It connects to `/proc/self/fd/<n>`, which is that inode and no other.
- **When it starts and stops.**
  - `ensure` starts the proxy, or updates its policy. It is called after a start, when the page asks for the state of a running machine, before each `computer` action, and after every change to the list or the mode.
  - `close` ends it, and is called by stop and destroy (R6.3) before Podman.
  - A machine started before the app restarted gets its proxy at the first `ensure`.
- **Seams for tests.** `Resolve` (DNS) and `Dial` (TCP connect) are traits. The real ones are `tokio::net::lookup_host` and `TcpStream::connect`. The integration tests serve real HTTP over loopback through a fake resolver.
- **Host's own addresses** are read from `getifaddrs` when the proxy starts (`libc`, one `unsafe` block). They are refused even when public, so a public IPv6 address on the person's computer cannot reach its services.

### D5. Blocked: what the agent and the person see

- **The page in the machine.**
  - A blocked forward request gets a short HTML `403`: "Cortex blocked this address: X is not on this agent's approved domains."
  - A blocked `CONNECT` gets `403`, which Chromium shows as `ERR_TUNNEL_CONNECTION_FAILED`.
- **The agent.** After each `computer` action on its machine, the turn reads the hosts blocked since the last action, at most three. For each host not refused in this run, it asks the person through the chat's approval card:
  - tool `machine__allow_domain`, input `{ "domain": "<host>" }`;
  - the card reads "The agent tried to reach X" / "O agente tentou aceder a X", with "Recusar", "Permitir sempre" and "Permitir este domínio";
  - Once adds the host to `once`, Always adds it to the agent's list (stored), and Deny adds it to the refused set.

  The tool result then ends with one sentence per host:
  - allowed: "The machine's proxy blocked X (not on your approved domains). The user allowed it: reload the page to load it.";
  - refused: "… The user did not allow it: do not try that site again; if you cannot go on without it, say so.";
  - in a run with nobody to answer, the headless host denies, and the agent is told the same, so the person can allow the host from the page later.
- **The person, outside a turn** (for example while holding the machine, R6.6). The Machine section lists the hosts blocked recently, each with "Permitir uma vez" and "Permitir sempre". The `chat://machine-network` event redraws it. The page still never polls Podman.
- **Approvals of domains are always the person's.** They do not go through the approval mode, the Decisor or a chat's "Always allow". Autonomous mode cannot approve a domain.

### D6. The address rule, in one place

`is_private` moves from `cortex-sandbox/src/host.rs` to `cortex_machines::egress::is_private`, unchanged, and `cortex-sandbox` re-exports it. One rule decides what a written tool and a machine may reach. It refuses:

- IPv4: private, loopback, link-local, CGNAT, documentation, benchmarking, `0/8`, `192.0.0/24`, multicast, broadcast and `240/4`;
- IPv6: loopback, unspecified, ULA, link-local, site-local, multicast, documentation, local-use NAT64 and Teredo;
- an IPv4 address carried inside IPv6 (mapped, compatible, NAT64 and 6to4), which is judged as that IPv4 address.

The proxy adds the host's own addresses (D4).

### D7. The safeguard that does not depend on the model (the R6.4 follow-up)

R6.4 asks before an action that the model labels `irreversible`, or whose `intent` names a send or pay. A model misled by a page can leave both out. Two kinds of proxy check were considered:

- treating a non-GET/HEAD request to a domain approved only for reading as needing approval;
- asking on the first request with a body.

Both need to see the method or the body. Inside HTTPS, the proxy sees only `CONNECT host:443`, so that would mean intercepting TLS: a certificate authority trusted inside the machine, and the app reading every page. That is out of scope and against the spirit of C8. The upload size of a tunnel was also rejected as a signal: a form submit is a few hundred bytes, the same as a GET with its cookies.

**The chosen safeguard.** No request, read or send, reaches a domain the person has not approved for this agent. The list is empty for a new machine, so the first request to every new domain, with or without a body, waits for the person through the card in D5, whatever the model says about it. This is the "at minimum" option, widened from "requests with a body" to "every request", because the proxy cannot see bodies inside HTTPS.

**What this leaves.**

- Sends to a domain the person has already approved are not caught by the proxy. They stay with:
  - R6.4's hints and R6.6's review pause before actions labelled irreversible;
  - the Decisor;
  - the untrusted-content gate for host tools;
  - and the person's choice of what to approve. The card says that an allowed domain can receive what the agent types there.
- In "Internet aberta" there is no per-domain step. That is why it is advanced, not recommended and warned about.

This is written in the spec and in the option's warning, so the app does not promise more.

### D8. Chromium's sandbox (`--no-sandbox` removed)

It was measured on the R6.2 image, `--cap-drop=all`, `no-new-privileges` and `--userns=keep-id` on Podman 6.2.1.

- Nested user, PID, network and mount namespaces work (`unshare -Urpf`, `-Urn` and `-Urm` all succeed).
- Chromium's zygote still dies, because Podman's default seccomp profile refuses `chroot` unless the container holds `CAP_SYS_CHROOT`, and the namespace sandbox chroots its children into an empty folder.
- With `--cap-add=SYS_CHROOT`, sandboxed Chromium starts. Each renderer then has its own user, PID and network namespaces, and `Seccomp: 2` (its own BPF filter).

So the container keeps `CAP_SYS_CHROOT` and `browser.sh` drops `--no-sandbox --test-type`. The agent user can call `chroot` inside its own container. With `no-new-privileges`, and no setuid binary that it would let it use, that grants nothing.

**Why this is the safer choice.**

- A renderer exploit must now break Chromium's sandbox, then the container, then the kernel's user namespace boundary.
- Before, it only had to break the container.
- Creating user namespaces was already allowed inside the container: Podman's profile allows `unshare` and `clone`. So the kernel attack surface does not grow.

**The alternative**, a custom seccomp profile, would copy containers-common's 1,000-line JSON and drift from the host's Podman. It was rejected.

If a host forbids nested user namespaces (for example `user.max_user_namespaces=0`), Chromium cannot start sandboxed. The image's `browser.sh` checks first with `unshare -U true`. Only when that fails does it add `--no-sandbox`, and it writes why to the machine's log, so the machine stays usable. The container stays the boundary, as before R6.12.

### D9. Audit (`storage/audit`, layer 0)

`Kind::MachineNetwork` (`machine_network`) with `audit::machine_network(dir, agent, request)`, written when a connection ends:

| Field | What it holds |
|---|---|
| `tool` | the method (`CONNECT`, `GET`, …) |
| `arguments` | `host:port` only |
| `outcome` | `ok` when it went through, `denied` when blocked, `error` when it failed upstream |
| `detail` | the status (`200`, `403 not on the list`, `403 private address`, `502 could not connect`) |
| `bytes` | bytes up and down |
| `agent` | the agent's name |
| `millis` | how long it took |

Never written: the path, the query string, headers, cookies or bodies. The forward request's path is dropped before the entry is built, so it never reaches `record()`.

Writes run on the blocking pool, one per connection, never per byte. Approving a domain from the card is an `approval` entry (R6.11 D6). Approving it from the page is a `grant` entry naming the domain and the agent.

### D10. Commands and window

**Commands.**

- `chat_agent_machine_network(id, mode)` replaces `on: bool`.
- `chat_agent_machine_net(id)` returns `MachineNetView { mode, domains, blocked, allowedOnce }`.
- `chat_agent_machine_domain(id, domain, action)`, with `action` one of `add`, `remove` or `once`, gives the domain's normal form back or the reason it was refused. Every change updates the live proxy.

That is two new commands.

**Window.** `agent-machine-network.ts` (new) and `agent-machine-network-model.ts` (tested):

- the three modes as a segmented choice, with "Internet aberta" only with advanced options on, or when already chosen;
- the warning line for the chosen mode;
- the list, each entry with a remove button;
- an add field with "Adicionar", and the refusal reason inline;
- the presets as chips that add their entries;
- "Bloqueados recentemente", with "Permitir uma vez" and "Permitir sempre".

The section shows for any machine, not only under advanced options: C8 makes the list the normal way a machine reaches the web. `approvals.ts` gets the title and buttons for `machine__allow_domain`. CSS on tokens.

### D11. The owner's rule: default plus a setting

- The network default is "Só domínios aprovados" with an empty list, a decision (C8). "Sem rede" and "Internet aberta" are the settings.
- "Permitir este domínio" (this run) is the card's default action. "Permitir sempre" is the alternative on the same card.
- Ports, limits and the refusal of IP literals are security limits, not doubts: there is no setting for them.

## Layers

- `cortex-machines` (crate, no Tauri): `egress.rs` and `allowlist.rs`.
- Layer 1, toolkit: `machines/proxy.rs`, and `machines/lifecycle.rs` changes.
- Layer 0, storage: `audit` kind and writer.
- Layer 2, automation: `agents/machine.rs` (the list, modes, `ensure_network`).
- Layer 2, turn: `turn/tools/on_machine.rs`. It holds `on_machine`, moved out of `tools.rs`, which was over its size budget, and the blocked-domain card.
- Layer 3: the commands.

`check-layers.py` covers all of these.

## Approval and sandboxing

Nothing here lets a model reach more than before. A machine never has a network interface. The proxy lets a request through only to a domain the person approved for that agent, or to a public host in "Internet aberta", which only the person can choose. Only the person can approve a domain: the card, or the page. The approval mode, the Decisor and chat grants cannot. Podman runs with fixed arguments, as in R6.3. The relay socket is dialled without following links (D4). The proxy never parses or stores a request's content beyond its first line and headers.

## Platforms

Linux only, like machines (R6.1). On macOS and Windows `workbench::podman()` is `None`, no machine exists, and no proxy starts. Inside a Flatpak or a toolbox, the mount path is in the person's home, which the host's Podman sees at the same path.

## Security review

Reviewed after implementation, against the code in `cortex-machines` (`allowlist.rs`, `egress.rs`) and `chat/toolkit/machines/proxy*`. Each bypass below names what stops it and the test that shows it.

| Bypass | What stops it | Test |
|---|---|---|
| **Direct IP from the container** | The container has `--network none`: no interface but loopback, so no route out. The relay is the only way, and it reaches only the app. A URL with an IP literal reaches the proxy and is refused before any lookup. | Real run (6.1, `curl` to an IP exits 7); `addresses_other_ports_and_two_hosts_are_refused_without_a_lookup` |
| **IP literal in other forms** (`[::1]`, `0x7f.1`, `2130706433`, `1.1`, trailing dot) | `allowlist::numeric` and `egress::parse` treat any name whose last label is numeric, or any bracketed host, as an address. The allow-list refuses addresses as entries. | `cortex-machines` `allowlist` and `egress` tests |
| **DNS rebinding** | The proxy resolves once and connects only to the addresses it checked (`check_addresses`, then dial those `SocketAddr`s). A second lookup never happens. One private answer refuses the whole name. | `a_name_that_resolves_to_a_private_address_is_refused` |
| **Private and special ranges** | `is_private` (shared with `cortex-sandbox`): loopback, RFC 1918, CGNAT, link-local, multicast, documentation, benchmarking, `0/8`, `240/4`, broadcast, ULA `fc00::/7`, `fe80::/10`, `::`/`::1`, NAT64 `64:ff9b::/96`, 6to4 and Teredo with an embedded private v4, and IPv4-mapped/compatible forms. | `egress` tests, `a_name_that_resolves_to_a_private_address_is_refused` |
| **This computer's own public address, and its IPv6 network** | `own_addresses()` (`getifaddrs`) at proxy start. An answer equal to one of them (IPv4) or on the same `/64` (IPv6, where the person's other devices also have public addresses) is refused. | `this_computers_own_address_is_refused_even_when_public`, `egress` tests |
| **IPv6** | Same checks, on the canonical form (mapped addresses compared as IPv4). The container has no IPv6 route either. | `egress` tests |
| **`CONNECT` to other ports** (SSH, SMTP, databases on a public host) | `CONNECT` only to 443; plain forward only to `http://` on 80. Anything else is refused before the lookup. | `addresses_other_ports_and_two_hosts_are_refused_without_a_lookup` |
| **Host header mismatch, request smuggling** | Forward requests are rebuilt in origin form; a `Host` that differs from the URL is refused (400); CL with TE, two CLs, userinfo, bare LF and control bytes are refused; hop-by-hop headers are stripped and `Connection: close` added, so one connection carries one request to one checked host. | `egress` tests, `a_plain_request_goes_out_rewritten_and_its_path_is_never_logged` |
| **Redirects** | Each new connection is checked on its own. A redirect from an approved site to another domain is a new `CONNECT` for that domain and is refused or asked like any other. A redirect inside the same TLS connection stays on the approved host. | By construction; real run |
| **WebSocket** | `wss://` is a `CONNECT` to 443 of the named host, checked like HTTPS. Plain `ws://` needs `Upgrade`, which the forward path strips, so it fails. Accepted. | `egress` tests |
| **Domain fronting** (SNI or inner `Host` for another site on a shared CDN) | Not stopped: the proxy does not see inside TLS (D2). Mitigated by narrow entries, `TooBroad` refusing public suffixes, presets with no shared hosts, and the card naming the exact domain. | Accepted risk below |
| **The relay socket** (the container plants a link to the Podman socket or another socket of the person) | The app opens the agent's folder with `O_PATH`/`O_NOFOLLOW`, then `pool.sock` the same way, checks that it is a socket owned by this user, and connects through `/proc/self/fd`. A link is refused; a socket of another user is refused. | `the_relay_socket_is_not_reached_through_a_link` |
| **Flooding** | 64 connections per agent, 16 KiB head in 10 s, 5 s lookup, 10 s connect, 120 s idle, 1 h life, 1 GiB each way; at most 3 domains asked at once, a refused domain is not asked again in the run, 4 idle pool slots. | `a_head_that_never_ends_is_refused`, `allowances_refusals_and_what_waits_to_be_asked` |
| **Leaking the person's data through the log** | The audit entry holds agent, method, `host:port`, status, reason, bytes and time. Never a path, query, header, cookie or body. | `a_plain_request_goes_out_rewritten_and_its_path_is_never_logged` |
| **Chromium escaping its own process** | The renderer sandbox is now on (`--cap-add=SYS_CHROOT`, nested user namespaces): renderers run in their own user, PID and network namespaces with seccomp. `--no-sandbox` is used only when `unshare -U` fails, and the browser then says so. | Image test; manual check of `/proc/<renderer>/status` (`Seccomp: 2`) |
| **Prompt injection asking for a new domain** | Every new domain is asked of the person (D7); the model cannot approve one. "Always" writes the list; "Once" lasts until the machine stops; a refusal is remembered for the run. | `a_blocked_domain_is_put_to_the_person_and_the_model_is_told` |

**Chromium's own traffic.** The real run showed Chromium reaching Google on its own (network time, a preconnect to the default search engine, AI mode, component updates). Each would have been put to the person as a blocked domain. Launch flags (`--disable-background-networking` and others) and a managed policy (`chromium-policy.json`: no network time, no prediction, no search suggestions, no AI mode, DuckDuckGo as the search engine) stop them; a fresh profile made no request by itself.

Residual risks are in the next section.

## Risks / Trade-offs

- **Domain fronting through an approved CDN.** A tunnel to an approved host can carry TLS with another SNI or `Host` inside. The proxy cannot see inside TLS. Approve narrow domains. The card names the domain exactly, and presets avoid shared hosts.
- **A broad approved domain carries data out.** Report 07 §8. The card warns, and no preset includes such a site.
- **Plain `ws://` and other ports do not work.** Accepted. `wss://` to an approved domain works through `CONNECT`.
- **A program in the machine that ignores the proxy settings** gets no network at all. That is the point.
- **The relay's Python** is the image's own `python3`. If a future image dropped it, the machine would have no network, and the image test (task 3.4) catches that.
