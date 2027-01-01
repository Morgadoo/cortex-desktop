#!/usr/bin/env python3
"""Compares what the list of reported packages says with OSV's own answer, for a sample of packages.

Run by hand after a change to scripts/build-package-list.py or to the matching in
src-tauri/crates/cortex-packages. It is not part of the app or of CI: it sends the names and
versions of the sample to api.osv.dev, which the app never does. The sample is made of widely used
packages at the versions where a report begins or ends, of reported packages picked by chance
(always the same ones), and of public lockfiles given with --lock. Never give it a project of a
person's own.

    python3 scripts/build-package-list.py --out /tmp/package-list.gz
    python3 scripts/compare-package-list.py /tmp/package-list.gz --lock <a public Cargo.lock>

Exit code 0 when every difference is explained: a record changed after the list was made, something
the app says it does not know, or a Python version made locally (`2.6.0+cu124`), which the app holds
as the published one it was made from and OSV as a later one.
"""

import argparse
import collections
import gzip
import json
import pathlib
import random
import re
import subprocess
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
API = "https://api.osv.dev/v1/"
ECOSYSTEMS = {"n": ("npm", "npm"), "p": ("pypi", "PyPI"), "c": ("crates", "crates.io")}
POPULAR = {
    "n": """lodash express react react-dom axios chalk debug minimist semver ws next vite webpack
        esbuild rollup typescript eslint jquery moment uuid commander glob minimatch qs body-parser
        cookie node-fetch undici tar tar-fs braces micromatch json5 yargs-parser ini postcss nth-check
        follow-redirects form-data jsonwebtoken socket.io engine.io handlebars marked dompurify vue
        @babel/traverse @babel/core rimraf event-stream ua-parser-js coa rc colors""",
    "p": """requests urllib3 jinja2 flask django numpy pillow cryptography pyyaml werkzeug certifi
        idna setuptools pip wheel aiohttp fastapi starlette sqlalchemy lxml tornado twisted paramiko
        gunicorn scrapy pandas tensorflow torch transformers gradio jupyter-server notebook ipython
        ansible celery redis pymongo markdown bleach mistune black virtualenv protobuf httpx""",
    "c": """time tokio hyper regex openssl rustls chrono serde smallvec crossbeam-deque h2 bytes
        libc rand idna url reqwest actix-web wasmtime diesel sqlx ring webpki memoffset
        generic-array nix tar zip image libgit2-sys rustix curve25519-dalek futures-util""",
}


def ends(text):
    """The versions that a report names in the list, without the lowest of all."""
    found = re.findall(r"(?:>=|<=|<|=)([^\s<>=]+)", text)
    return [v for v in found if v != "0.0.0-0"]


def sample(rows, locks):
    """(letter of the ecosystem, name, version), without repeats and always the same."""
    chance = random.Random(20261231)
    asked = set()
    for letter, names in POPULAR.items():
        for name in names.split():
            known = sorted({v for r in rows.get(letter + name, []) for v in ends(r.split("|")[2])})
            for version in chance.sample(known, min(4, len(known))) + ["1.0.0"]:
                asked.add((letter, name, version))
    for letter in ECOSYSTEMS:
        mine = sorted(key for key in rows if key.startswith(letter))
        for key in chance.sample(mine, 60):
            known = sorted({v for r in rows[key] for v in ends(r.split("|")[2])})
            for version in chance.sample(known, min(2, len(known))) + ["1.0.0"]:
                asked.add((letter, key[1:], version))
    for lock in locks:
        text = lock.read_text(encoding="utf-8")
        if lock.name == "Cargo.lock":
            pattern = r'name = "([^"]+)"\nversion = "([^"]+)"\nsource = "registry'
            asked |= {("c", *found) for found in re.findall(pattern, text)}
        elif lock.name == "package-lock.json":
            for place, entry in json.loads(text)["packages"].items():
                if "node_modules/" in place and "version" in entry:
                    name = entry.get("name") or place.rsplit("node_modules/", 1)[1]
                    asked.add(("n", name, entry["version"]))
        else:
            sys.exit(f"only Cargo.lock and package-lock.json: {lock}")
    return sorted(asked)


def post(path, body):
    request = urllib.request.Request(API + path, json.dumps(body).encode(), {"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return json.load(answer)


def osv(asked):
    """The ids OSV gives for each one asked, and when each record was changed."""
    ids, changed = [set() for _ in asked], {}
    waiting = [
        (i, {"package": {"ecosystem": ECOSYSTEMS[e][1], "name": name}, "version": version})
        for i, (e, name, version) in enumerate(asked)
    ]
    while waiting:
        now, waiting = waiting[:500], waiting[500:]
        answers = post("querybatch", {"queries": [query for _, query in now]})["results"]
        for (i, query), answer in zip(now, answers, strict=True):
            for found in answer.get("vulns") or []:
                ids[i].add(found["id"])
                changed[found["id"]] = found["modified"]
            if token := answer.get("next_page_token"):
                waiting.append((i, {**query, "page_token": token}))
    return ids, changed


def ours(list_path, asked):
    lines = "".join(f"{ECOSYSTEMS[e][0]}\t{name}\t{version}\n" for e, name, version in asked)
    said = subprocess.run(
        ["cargo", "run", "-q", "-p", "cortex-packages", "--example", "compare_packages", "--", str(list_path)],
        cwd=ROOT / "src-tauri", input=lines, check=True, stdout=subprocess.PIPE, text=True,
    )
    answers = [json.loads(line) for line in said.stdout.splitlines() if line.startswith("{")]
    return [({i for i in a["ids"] if not i.startswith("CVE-")}, a["doubts"]) for a in answers]


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    args.add_argument("list", type=pathlib.Path)
    args.add_argument("--lock", type=pathlib.Path, action="append", default=[])
    args = args.parse_args()
    head, *lines = gzip.decompress(args.list.read_bytes()).decode().splitlines()
    date = head.split("\t")[2]
    rows = {key: rest.split("\t") for key, _, rest in (line.partition("\t") for line in lines)}
    asked = sample(rows, args.lock)
    theirs, changed = osv(asked)
    mine = ours(args.list.resolve(), asked)
    assert len(mine) == len(asked)
    count = collections.Counter()
    unexplained = 0
    for (letter, name, version), (ids, doubts), expected in zip(asked, mine, theirs, strict=True):
        kind = "the same"
        if ids != expected:
            doubted = {d.get("id") for d in doubts}
            missing, added = expected - ids, ids - expected
            later = {i for i in missing if changed[i] > date}
            not_a_version = any(d["why"] == "versionNotKnown" for d in doubts)
            if not missing and ECOSYSTEMS[letter][0] == "pypi" and "+" in version:
                kind = "made locally"
            elif not added and not_a_version:
                kind = "said as not known here"
            elif missing <= doubted | later and not added:
                kind = "said as not known here" if missing - later else "changed after the list"
            else:
                kind = "different"
                unexplained += 1
            print(f"{kind}: {ECOSYSTEMS[letter][1]} {name} {version}: only OSV {sorted(missing)}, only here {sorted(added)}, doubts {doubts}")
        count[ECOSYSTEMS[letter][1], kind] += 1
        if expected:
            count[ECOSYSTEMS[letter][1], "with a report"] += 1
    names = {(e, name) for e, name, _ in asked}
    print(f"{len(names)} packages at {len(asked)} versions, list of {date}")
    for (ecosystem, kind), n in sorted(count.items()):
        print(f"  {ecosystem}: {kind}: {n}")
    sys.exit(1 if unexplained else 0)


if __name__ == "__main__":
    main()
