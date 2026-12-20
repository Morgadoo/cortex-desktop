# agents/machine-network Specification

## Purpose

How an agent machine reaches the network: only through the app's proxy, to domains the person approved, never to private or host addresses, with every request logged without its content.

## Requirements

### Requirement: A machine reaches the network only through the app's proxy
An agent's machine SHALL have no network interface besides its loopback. Its only way out SHALL be an HTTP proxy run by the app, reached through a relay in the machine that joins each connection to one the app opened into a socket the machine owns. The proxy SHALL support HTTP `CONNECT` and HTTP forward requests without intercepting TLS, SHALL resolve names itself, and SHALL connect only to the addresses it checked.

#### Scenario: A direct connection fails
- **WHEN** a program in the machine connects to an IP address directly
- **THEN** the connection fails, because the machine has no route

#### Scenario: The relay socket is a link
- **WHEN** the machine replaces its relay socket with a symbolic link to another socket
- **THEN** the app does not connect to it

### Requirement: One list of approved domains per agent, empty at first
Each agent SHALL have its own list of approved domains, empty for a new machine. An entry SHALL be a host (matching that host only) or `*.domain` (matching names below it). IP literals, bare or too broad wildcards and invalid names SHALL be refused with a reason. In "Só domínios aprovados", the proxy SHALL let a request through only when its host is on the list or allowed for the current run of the machine. Presets SHALL be offered but never applied by themselves.

#### Scenario: A domain outside the list fails
- **WHEN** an agent with an empty list loads `https://example.com`
- **THEN** the proxy refuses the tunnel, and the activity log records the request as denied

#### Scenario: A wildcard does not match its parent
- **WHEN** the list holds `*.example.com` and the machine asks for `example.com`
- **THEN** the request is refused

#### Scenario: A preset is offered
- **WHEN** the person opens the network section of an agent with an empty list
- **THEN** "Pesquisa" is offered, and the list stays empty until the person picks it

### Requirement: Private and host addresses are never reached
The proxy SHALL refuse IP literals in every form, SHALL refuse a name if any address it resolves to is private, loopback, link-local, reserved, an IPv4 address in an IPv6 form that is one of those, or one of the host's own addresses, and SHALL do so in every mode, "Internet aberta" included.

#### Scenario: DNS rebinding
- **WHEN** an approved name resolves to `127.0.0.1`, or to a public and a private address
- **THEN** the request is refused and nothing is connected

#### Scenario: IP literal
- **WHEN** the machine asks for `CONNECT 93.184.215.14:443` or `http://2130706433/`
- **THEN** the request is refused

### Requirement: Only HTTPS and plain HTTP ports
The proxy SHALL accept `CONNECT` only to port 443 and forward requests only to port 80 with the `http` scheme. A forward request's `Host` header SHALL equal the URL's host, and hop-by-hop and upgrade headers SHALL be removed. Request heads, lookups, connects, idle time, a connection's life, bytes per connection and connections per agent SHALL be limited.

#### Scenario: CONNECT to another port
- **WHEN** the machine asks for `CONNECT example.com:22` with `example.com` approved
- **THEN** the request is refused

#### Scenario: A redirect to a domain outside the list
- **WHEN** an approved site redirects the browser to a domain that is not approved
- **THEN** the browser's new request is checked and refused like any other

### Requirement: The person approves a blocked domain
When the agent's machine is refused a domain during a chat, the person SHALL see an approval card "O agente tentou aceder a X" with "Permitir este domínio" (while the machine runs), "Permitir sempre" (added to the list) and "Recusar", and the agent's tool result SHALL say what was blocked and decided. Only the person SHALL approve a domain, never the approval mode, the Decisor or a chat grant.

#### Scenario: Allowed for this run
- **WHEN** the agent's page load is blocked and the person presses "Permitir este domínio"
- **THEN** the domain is reachable until the machine stops, the list is unchanged, and the agent is told to reload

#### Scenario: Refused
- **WHEN** the person presses "Recusar"
- **THEN** the domain stays blocked, the agent is told not to try it again, and the same domain does not raise another card while the machine runs

#### Scenario: Nobody can answer
- **WHEN** a run with nobody to answer is blocked
- **THEN** the domain stays blocked, the agent is told, and the domain appears in the page's recently blocked list

### Requirement: The page lists recently blocked domains
The agent's Machine section SHALL list the domains its machine was refused recently, newest first, each with "Permitir uma vez" and "Permitir sempre", and SHALL redraw when a new one is blocked.

#### Scenario: Blocked while the person holds the machine
- **WHEN** the person, holding the machine, opens a site that is not approved
- **THEN** the site appears under "Bloqueados recentemente" on the agent's page, and "Permitir sempre" adds it to the list

### Requirement: A model-independent safeguard before any request leaves
Whatever the model labels its actions, no request SHALL reach a domain the person has not approved for that agent in "Só domínios aprovados": the first request to each new domain, with or without a body, SHALL wait for the person. "Internet aberta" SHALL be offered only with advanced options, SHALL be marked not recommended with a warning that it has no per-domain step, and SHALL still go through the proxy.

#### Scenario: A submit to a new domain
- **WHEN** the model clicks a button that posts a form to a domain not on the list, without marking the action irreversible
- **THEN** the request is blocked and the person is asked

#### Scenario: Internet aberta is advanced
- **WHEN** advanced options are off and the mode is not already "Internet aberta"
- **THEN** the network section offers only "Sem rede" and "Só domínios aprovados"

### Requirement: Every request is in the activity log without its content
Every request through the proxy, allowed or blocked, SHALL be written to the activity log with its host, port, method, status, bytes, agent and duration, and SHALL NOT include its path, query string, headers, cookies or body.

#### Scenario: A forward request
- **WHEN** the machine fetches `http://example.com/private?token=abc`
- **THEN** the entry holds `example.com:80` and `GET`, and neither `/private` nor `token`

### Requirement: Chromium runs with its own sandbox
The machine's Chromium SHALL run with its sandbox on, so each renderer has its own namespaces and seccomp filter. Only when the host forbids nested user namespaces SHALL it start without the sandbox, and it SHALL write why in the machine's log.

#### Scenario: Sandboxed renderers
- **WHEN** Chromium runs in a machine created by the app
- **THEN** its renderers run in their own user namespace with a seccomp filter

### Requirement: Domains blocked together are asked about together
The domains a machine was refused since the agent's previous action SHALL be put to the person on one card that names each of them and offers "Permitir estes N sites" (for this run), "Permitir sempre" and "Recusar", each applied to all of them. One domain SHALL keep the single-domain card.

#### Scenario: Several sites at once
- **WHEN** one page load of the agent is refused three domains
- **THEN** one card names the three, and "Permitir estes 3 sites" lets all three through until the machine stops

### Requirement: A run with nobody to answer skips a blocked site
A run with nobody to answer SHALL never wait on a domain card by default: the domain SHALL stay refused for the rest of the run, the agent SHALL be told it was skipped, the run's report SHALL list it under the sites it did not open, and one notification at the run's end SHALL ask the person to allow the skipped sites from the agent's page. An advanced per-agent switch SHALL instead let a run whose schedule pauses for approval wait on the card.

#### Scenario: A scheduled run meets an unknown site
- **WHEN** a scheduled run of an agent is refused a domain
- **THEN** no card waits, the run goes on, and its report lists the domain

#### Scenario: Waiting is chosen
- **WHEN** the agent's switch is on and its schedule pauses for approval
- **THEN** the run waits on the card as a chat does

### Requirement: The page allows every recently blocked domain at once
When the agent's Machine section lists more than one recently blocked domain, it SHALL offer "Permitir todos", which adds each of them to the agent's list.

#### Scenario: After a run that skipped sites
- **WHEN** a scheduled run skipped two sites and the person presses "Permitir todos" on the agent's page
- **THEN** both are on the list and no longer shown as blocked
