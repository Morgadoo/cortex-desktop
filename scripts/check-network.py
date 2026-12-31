#!/usr/bin/env python3
"""Checks that every network destination in the code is in the inventory, docs/network.md.

The promise is that nothing leaves the computer without the person having configured it. This
check keeps the list of what can leave honest. It fails when:

  - the shipped code holds a URL whose host is not in a table of docs/network.md, or
  - a file starts making connections (an HTTP client, the shared one of support/http.rs, a
    WebSocket, a raw socket, the person's browser, a package runner such as npx or uvx, which
    downloads the code it runs) without being listed in scripts/check-network-clients.txt, or
  - a listed file never asks the egress gate (`egress::`, src-tauri/src/chat/models/egress.rs),
    which is where Privado keeps everything on this computer. A file that cannot or need not ask
    it says why on its line, after a `|` (it reaches only this computer, or another file asks
    the gate for it), or
  - Rust code makes an HTTP client or opens a connection of its own instead of sending with a
    `Pass` (src-tauri/src/chat/models/egress/send.rs), which asks the gate before each request and
    each redirect and keeps a key at its server. The few files that must, say why on their line,
    after a `>`.

Comments, test modules, test files and held-out test sets (`*-heldout.json`) do not count: they
never run in the app. Hosts reserved
for examples (`.example`, `.test`, `.invalid`, `example.com`) and this computer (`localhost`,
`127.0.0.1`, `[::1]`, the app's own `cortexapp.localhost`) are never destinations.

To add a destination: add a row to the right table of docs/network.md, with the host in
backticks in its first column; or, for a row that names a service generically (model
providers), add the host to docs/network-hosts.txt with the start of that row's first column.
`*` stands for any part of a name, as in `*.github.com`. To add a file that connects: add its
path to scripts/check-network-clients.txt, and make sure the destinations it reaches are in
docs/network.md. The clients list may only hold files that still
connect: the check also fails on a line that is no longer needed (delete it).

    python3 scripts/check-network.py          # check
    python3 scripts/check-network.py --list   # print every host found, with where it is
"""

import fnmatch
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
INVENTORY = ROOT / "docs" / "network.md"
HOSTS = ROOT / "docs" / "network-hosts.txt"
CLIENTS = ROOT / "scripts" / "check-network-clients.txt"

# What ships: the app's Rust, its crates, the window's code and pages, the browser extension and
# the app's configuration.
SOURCES = [
    ("src-tauri/src", ("*.rs", "*.json")),
    ("src-tauri/crates", ("*.rs",)),
    ("webview", ("*.ts", "*.html", "*.css", "*.mjs", "*.js", "*.json")),
    ("extension", ("*.js", "*.html", "*.json")),
    ("src-tauri", ("tauri.conf.json",)),
    ("src-tauri/assets", ("*.json", "*.html", "*.js", "*.css", "*.sh", "*.py", "Containerfile")),
    ("src-tauri/capabilities", ("*.json",)),
]

URL = re.compile(r"\b(?:https?|wss?)://(\[[0-9a-fA-F:]+\]|[A-Za-z0-9*{}._-]+)")

# What opens a connection in Rust or in the window. A file holding one is a network client.
CLIENT = re.compile(
    r"reqwest::(?:Client|ClientBuilder|get|blocking)\b|\breqwest::\w+::(?:Client|get)\b"
    r"|\bClient::(?:new|builder)\(\)|\bClientBuilder::new\("
    r"|connect_async|tokio_tungstenite|\bTcpStream::connect|\bUdpSocket::bind"
    r"|\blookup_host\(|\bto_socket_addrs\(|\bupdater_builder\("
    r"|\bnew WebSocket\(|\bnew EventSource\(|\bsendBeacon\("
    # What sends with a pass: requests, WebSockets and rig's clients.
    r"|\bPass::(?:new|app|here_or|by)\(|\bonly_here\(|\.pass\(&?(?:config_)?dir\)"
    # Starting the person's browser on a page (toolkit/webpage.rs).
    r"|\bfind_browser\("
    # A package runner, which downloads a program and runs it: npx and its kind by name alone, and
    # a package manager where the code finds or starts it.
    r"|[\"'](?:npx|uvx|bunx|pnpx|pipx)[\"']"
    r"|\b(?:locate|find_program|resolve|Command::new)\([^\"\n]*\"(?:npm|pnpm|yarn|uv|pip3?)\""
)

# A client or a connection made outside a pass. A name with another import is found by its crate.
OWN = re.compile(
    r"\breqwest::(?:Client|ClientBuilder|get|blocking)\b|\breqwest::\{[^}]*\bClient"
    r"|\bClient(?:Builder)?::(?:new|builder)\(|\brig_reqwest\b|\bconfig_from_env\(|\bfrom_env\(\)"
    r"|\bconnect_async|\bclient_async|\bTcpStream::connect|\bUdpSocket::bind|\bbuilder_dangerous\("
    r"|\bhttp::(?:client|build|model_client|connect|asking)\(|\bupdater_builder\("
)

# A call to the egress gate (`crate::chat::egress::check…`, `egress::on_this_computer`), or a pass,
# which asks it by itself.
GATE = re.compile(
    r"\begress::(?:check|check_in|on_this_computer|decide|receipt::(?:Operation|vector))\b"
    r"|\bPass::(?:new|app|here_or|by)\(|\bonly_here\(|\bpass\.connect\("
)

NEVER_DESTINATIONS = [
    "localhost", "*.localhost", "127.*", "0.0.0.0", "[::1]", "[::]",
    "*.example", "example.com", "*.example.com", "example.org", "*.example.org",
    "example.net", "*.test", "*.invalid",
]


def is_test_file(rel):
    parts = rel.parts
    name = rel.name
    return (
        "tests" in parts
        or "testing" in parts
        or "benches" in parts
        or "examples" in parts
        or name in ("tests.rs", "test_utils.rs")
        or name.endswith(("_tests.rs", "_test.rs", ".test.ts", ".spec.ts", "-heldout.json"))
    )


def without_tests(text, suffix):
    """Rust: the file without its test modules. Code can follow one, so each is cut out up to its
    closing brace, which rustfmt puts at the start of a line, and blank lines keep the numbers."""
    if suffix != ".rs":
        return text
    text = re.sub(
        r"(?ms)^#\[cfg\(test\)\]\n(?:pub(?:\([^)]*\))?\s+)?mod \w+ \{\n.*?^\}$",
        lambda m: "\n" * m.group().count("\n"),
        text,
    )
    cut = re.search(r"#\[cfg\(test\)\]\s*(?:pub(?:\([^)]*\))?\s+)?mod \w+\s*\{", text)
    return text[: cut.start()] if cut else text


def in_comment(line, start):
    """Whether the text at `start` is inside a comment: a `//` before it on the line (not the one
    in `://`), or a line of a block comment (`*`, `/*`, `<!--`)."""
    stripped = line.lstrip()
    if stripped.startswith(("*", "/*", "<!--", "#")) and not stripped.startswith("#["):
        return True
    for m in re.finditer(r"//", line[:start]):
        if m.start() == 0 or line[m.start() - 1] != ":":
            return True
    return False


def files():
    for folder, patterns in SOURCES:
        base = ROOT / folder
        if not base.exists():
            continue
        found = set()
        for pattern in patterns:
            # `src-tauri` names one file of its own; the other folders are searched whole.
            found |= {base / pattern} if (base / pattern).is_file() else set(base.rglob(pattern))
        for path in sorted(found):
            rel = path.relative_to(ROOT)
            if path.is_file() and not is_test_file(rel) and "generated" not in rel.parts:
                yield path, rel


def scan():
    """({host: [where]}, {file that opens connections}, {file that asks the egress gate},
    {Rust file that makes a client or a connection of its own: where})."""
    hosts, clients, gated, own = {}, set(), set(), {}
    for path, rel in files():
        code = without_tests(path.read_text(errors="replace"), path.suffix)
        if GATE.search(code):
            gated.add(str(rel))
        for number, line in enumerate(code.splitlines(), 1):
            for m in URL.finditer(line):
                if in_comment(line, m.start()):
                    continue
                host = m.group(1).lower().rstrip(".")
                # A placeholder (`https://{host}`) is a destination the person types; the code
                # that builds it is found as a client instead.
                if not host or "{" in host:
                    continue
                hosts.setdefault(host, []).append(f"{rel}:{number}")
            made = path.suffix == ".rs" and OWN.search(line)
            if made and not in_comment(line, made.start()):
                own.setdefault(str(rel), f"{rel}:{number}")
                clients.add(str(rel))
            c = CLIENT.search(line)
            if c and not in_comment(line, c.start()):
                clients.add(str(rel))
    return hosts, clients, gated, own


def rows():
    """The first column of every table row of docs/network.md, header rows left out."""
    out = []
    for line in INVENTORY.read_text().splitlines():
        cells = line.split("|")
        if not line.startswith("|") or set(line) <= set("|-: ") or len(cells) < 3:
            continue
        if cells[1].strip() == "Destination":
            continue
        out.append(cells[1].strip())
    return out


def inventory(problems):
    """The host patterns the inventory allows: the backticked names in the first column of its
    tables, and the lines of docs/network-hosts.txt, each of which must name an existing row."""
    firsts = rows()
    patterns = [p for first in firsts for p in re.findall(r"`([^`\s]+)`", first)]
    for number, line in enumerate(HOSTS.read_text().splitlines(), 1):
        if not line.strip() or line.startswith("#"):
            continue
        host, _, row = line.strip().partition(" ")
        row = row.strip()
        if not row or not any(first.startswith(row) for first in firsts):
            problems.append(f"{HOSTS.relative_to(ROOT)}:{number}: no row of docs/network.md starts with {row!r}")
        patterns.append(host)
    return [p.lower() for p in patterns]


def listed(host, patterns):
    return any(fnmatch.fnmatchcase(host, p) for p in patterns)


def main():
    hosts, clients, gated, own = scan()
    if "--list" in sys.argv:
        for host in sorted(hosts):
            print(f"{host}\t{hosts[host][0]}\t({len(hosts[host])})")
        print("\nclients:\n" + "\n".join(sorted(clients)))
        return 0
    problems = []
    patterns = inventory(problems)
    for host, where in sorted(hosts.items()):
        if listed(host, NEVER_DESTINATIONS) or listed(host, patterns):
            continue
        problems.append(f"{host} ({where[0]}) is not in docs/network.md")
    # `path`, `path | why it does not ask the gate` or `path > why it connects by itself`.
    known, exempt, alone = set(), set(), set()
    for line in CLIENTS.read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        path, bar, why = re.match(r"([^|>]*)([|>]?)(.*)", line).groups()
        known.add(path.strip())
        if bar:
            if not why.strip():
                problems.append(f"{path.strip()}: the reason after `{bar}` is empty")
            (exempt if bar == "|" else alone).add(path.strip())
    for path in sorted(set(own) - exempt - alone):
        problems.append(
            f"{own[path]} makes a client or a connection of its own: send with a pass "
            "(crate::chat::egress::Pass)"
        )
    for path in sorted(alone - set(own)):
        problems.append(f"{path} makes no connection of its own now: drop the `>` reason on its line")
    for path in sorted(clients - known):
        problems.append(f"{path} opens connections but is not in {CLIENTS.relative_to(ROOT)}")
    for path in sorted(known - clients):
        problems.append(f"{path} is in {CLIENTS.relative_to(ROOT)} but opens no connection: delete its line")
    for path in sorted((known & clients) - exempt - gated):
        problems.append(f"{path} connects without asking the egress gate (crate::chat::egress)")
    for path in sorted(exempt & gated):
        problems.append(f"{path} asks the egress gate now: drop the `|` reason on its line")
    for p in problems:
        print(f"check-network: {p}")
    if problems:
        print("check-network: see the top of scripts/check-network.py for how to add a destination")
        return 1
    print(
        f"check-network: {len(hosts)} hosts and {len(clients)} client files, all in the "
        f"inventory ({len(rows())} rows); {len(clients - exempt)} ask the egress gate, "
        f"{len(own)} of the files connect by themselves, each with its reason"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
