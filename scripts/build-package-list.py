#!/usr/bin/env python3
"""Makes the compact list of reported packages that Cortex compares projects with, on this computer.

The source is OSV's public files for npm, PyPI and crates.io (https://google.github.io/osv.dev/data/):
reports of malicious code and known vulnerabilities. Withdrawn records are left out. The same files
always give the same list, byte for byte. Sources and licences are in THIRD-PARTY-NOTICES.md, the
reasons for the format in openspec/changes/trusted-packages/design.md (D10).

What is already used in attacks comes from one public file of ENISA, the European Union's agency for
cybersecurity, which also has the entries of CISA's list. When it cannot be fetched or read, the list
is made without these marks and says so.

    python3 scripts/build-package-list.py --download --out package-list.gz
    python3 scripts/build-package-list.py --out package-list.gz    # from what is already here
    python3 scripts/build-package-list.py --sizes                  # with and without vulnerabilities

The files are kept outside the repository (--from, by default ~/.cache/cortex-agents/osv), and the
list is never committed. Python versions are compared with the `packaging` library, or with the
copy that pip carries.

The list is UTF-8 text, one line for each package, sorted by its bytes, then compressed with gzip:

    cortex-package-list <layout> <date of the newest record> <packages> <reports> <attacks or no-attacks>
    <n, p or c><name> <report> <report>…            separated by tabs

A report is `kind|id|versions|aliases|summary`, without the empty fields at its end:

    kind       M malicious, V vulnerability, U unsound, A abandoned, N notice; a vulnerability may
               add its severity: l, m, h or c; then, when it is already used in attacks, `!` and
               who lists it: e ENISA, c CISA
    versions   separated by spaces: `*` every version, `=1.2.3` that one, `>=1<2` a range with the
               version that corrects it, `>=1<=2` one without, `>=1` or `<2` one with an open side,
               and `?` something reported that this script could not turn into any of these
    aliases    separated by commas: the CVE, and other reports of this list about the same thing
"""

import argparse
import datetime
import functools
import gzip
import json
import pathlib
import re
import sys
import unicodedata
import urllib.request
import zipfile

try:
    from packaging.version import InvalidVersion, Version
except ImportError:
    from pip._vendor.packaging.version import InvalidVersion, Version

LAYOUT = 2
SOURCE = "https://osv-vulnerabilities.storage.googleapis.com/{}/all.zip"
ATTACKS = "https://euvdservices.enisa.europa.eu/api/kev/dump"
LISTED_BY = {"eukev_kev": "e", "cisa_kev": "c"}
# On 31 December 2026 it had 1,920 entries. Far fewer are not the whole list.
LEAST_ATTACKS = 1000
CACHE = pathlib.Path.home() / ".cache/cortex-agents/osv"
ECOSYSTEMS = {"npm": "n", "PyPI": "p", "crates.io": "c"}
SEVERITIES = {"LOW": "l", "MODERATE": "m", "MEDIUM": "m", "HIGH": "h", "CRITICAL": "c"}
INFORMATIONAL = {"unsound": "U", "unmaintained": "A", "notice": "N"}
SUMMARY = 160
# What a version may hold in the list: nothing that separates its parts.
PLAIN = re.compile(r"[0-9A-Za-z.+!_-]{1,128}\Z")
NAME = re.compile(r"[^\s|\x00-\x1f\x7f]{1,214}\Z")
SEMVER = re.compile(
    r"(0|[1-9]\d{0,18})\.(0|[1-9]\d{0,18})\.(0|[1-9]\d{0,18})"
    r"(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?\Z"
)


def normal_name(ecosystem, name):
    """The name as both sides compare it: `Ecosystem::normal` in the crate does the same."""
    if ecosystem == "PyPI":
        return re.sub(r"[-_.]+", "-", name).lower()
    if ecosystem == "crates.io":
        return name.replace("_", "-").lower()
    return name


def semver_key(text):
    found = SEMVER.match(text)
    if not found:
        return None
    before = found.group(4)
    parts = [(0, int(p), "") if p.isdigit() else (1, 0, p) for p in before.split(".")] if before else []
    return (*(int(found.group(i)) for i in (1, 2, 3)), not before, parts)


@functools.lru_cache(maxsize=200_000)
def order(ecosystem, text):
    """What `text` sorts by in its ecosystem, or None when it is no version there."""
    if not PLAIN.match(text):
        return None
    if ecosystem != "PyPI":
        return semver_key(text)
    try:
        return Version(text)
    except InvalidVersion:
        return None


def bound(ecosystem, text):
    """An end of a range. The advisories for npm and crates.io also write `1.2`, `2026.04.1` and
    `0.6.0rc1`, where the registry has `1.2.0`, `2026.4.1` and `0.6.0-rc1`."""
    if ecosystem == "PyPI" or semver_key(text):
        return text
    loose = re.fullmatch(r"(\d+)(?:\.(\d+))?(?:\.(\d+))?(?:-?([A-Za-z][0-9A-Za-z.-]*))?", text)
    if not loose:
        return text
    numbers = ".".join(str(int(n or 0)) for n in loose.groups()[:3])
    return f"{numbers}-{loose.group(4)}" if loose.group(4) else numbers


def intervals(ecosystem, events):
    """The ranges of one list of events, as (first, end, whether the end is corrected).

    As OSV evaluates them: the events in the order of their versions, each one starting or ending
    what is affected. None when a version cannot be read.
    """
    points = []
    for event in events:
        for kind, text in event.items():
            if kind not in ("introduced", "fixed", "last_affected"):
                return None
            start = kind == "introduced" and text == "0"
            text = None if start else bound(ecosystem, text)
            key = None if start else order(ecosystem, text)
            if not start and key is None:
                return None
            points.append((kind, text, key))
    start = [p for p in points if p[2] is None]
    rest = sorted((p for p in points if p[2] is not None), key=lambda p: p[2])
    found, opened = [], None
    waiting = start[:1] + rest
    while waiting:
        # Of the events at one version, an end first when a range is open, else a beginning.
        same = [p for p in waiting if p[2] == waiting[0][2]]
        point = next((p for p in same if (p[0] == "introduced") == (opened is None)), same[0])
        waiting.remove(point)
        kind, text, key = point
        if kind == "introduced":
            opened = opened or point
        elif opened:
            if opened[2] is None or key > opened[2] or (kind == "last_affected" and key == opened[2]):
                found.append((opened, point))
            opened = None
    if opened:
        found.append((opened, None))
    return found


def holds(interval, key):
    (_, _, first), end = interval
    if first is not None and key < first:
        return False
    if end is None:
        return True
    return key < end[2] if end[0] == "fixed" else key <= end[2]


def written(interval):
    (_, first, _), end = interval
    text = f">={first}" if first else ""
    if end:
        text += ("<" if end[0] == "fixed" else "<=") + end[1]
    return text or "*"


def versions(ecosystem, affected):
    """The versions of one `affected` entry, in the list's words. Empty when it names none, only
    commits for example: another entry of the same report may."""
    found, unread = [], False
    for given in affected.get("ranges") or []:
        if given.get("type") not in ("SEMVER", "ECOSYSTEM"):
            continue  # commits say nothing about versions
        parsed = intervals(ecosystem, given.get("events") or [])
        if parsed is None:
            unread = True
        else:
            found += parsed
    words = {written(i) for i in found}
    if "*" in words:
        return {"*"}
    for text in affected.get("versions") or []:
        key = order(ecosystem, text)
        # Most lists of versions repeat what the ranges say.
        if key is not None and any(holds(i, key) for i in found):
            continue
        if PLAIN.match(text):
            words.add(f"={text}")
        else:
            unread = True
    if unread:
        words.add("?")
    return words


def plain(text):
    """One short line of a report's own words, without marks, links or control characters."""
    text = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = "".join(" " if unicodedata.category(c)[0] in "CZ" else c for c in text)
    text = " ".join(re.sub(r"[`*#]+", "", text).split())
    if len(text) > SUMMARY:
        text = text[:SUMMARY].rsplit(" ", 1)[0].rstrip(",;:.") + "…"
    return text


def summary(record):
    given = plain(record.get("summary") or "")
    if given:
        return given
    # The first sentence, from its first line that is not a heading.
    lines = [l for l in (record.get("details") or "").splitlines() if l.strip() and not l.startswith("#")]
    return re.split(r"(?<=[a-z)\"'`])\. ", plain(" ".join(lines[:4])))[0]


def kind(record, affected):
    if record["id"].startswith("MAL-"):
        return "M"
    said = [(affected.get(k) or {}).get("informational") for k in ("database_specific", "ecosystem_specific")]
    for word in said:
        if word:
            return INFORMATIONAL.get(word, "N")
    severity = (record.get("database_specific") or {}).get("severity")
    return "V" + SEVERITIES.get(str(severity).upper(), "")


def records(folder, ecosystem):
    with zipfile.ZipFile(folder / ecosystem / "all.zip") as files:
        for name in sorted(files.namelist()):
            yield json.loads(files.read(name))


def attacks(text, least=LEAST_ATTACKS):
    """The CVEs already used in attacks, each with the letters of who lists it."""
    found = {}
    for entry in json.loads(text):
        by = "".join(letter for source, letter in LISTED_BY.items() if source in entry["sources"])
        if re.fullmatch(r"CVE-\d{4}-\d{4,}", entry["cveId"]) and by:
            found[entry["cveId"]] = by
    if len(found) < least:
        raise ValueError(f"only {len(found)} entries")
    return found


def kept_attacks(folder):
    """The same from the file fetched before, or None, which is said."""
    try:
        return attacks((folder / "attacks.json").read_text(encoding="utf-8"))
    except (OSError, ValueError, KeyError, TypeError) as why:
        print(f"no marks of what is used in attacks: {type(why).__name__}: {why}", file=sys.stderr)
        return None


def build(sources, vulnerabilities=True, used=None):
    """The list's text, from (ecosystem, records of it) and what `attacks` gives."""
    packages, newest = {}, ""
    for ecosystem, given in sources:
        for record in given:
            newest = max(newest, record["modified"])
            if record.get("withdrawn"):
                continue
            for affected in record.get("affected") or []:
                package = affected.get("package") or {}
                if package.get("ecosystem") != ecosystem:
                    continue
                what = kind(record, affected)
                if what != "M" and not vulnerabilities:
                    continue
                by = {letter for i in [record["id"], *(record.get("aliases") or [])] for letter in (used or {}).get(i, "")}
                if by and what != "M":
                    what += "!" + "".join(letter for letter in LISTED_BY.values() if letter in by)
                name = normal_name(ecosystem, package["name"])
                if not NAME.match(name):
                    print(f"left out, no package can have this name: {record['id']} {name!r}", file=sys.stderr)
                    continue
                key = ECOSYSTEMS[ecosystem] + name
                rows = packages.setdefault(key, {})
                if record["id"] in rows:
                    rows[record["id"]][1].update(versions(ecosystem, affected))
                    continue
                words = "" if what == "M" else summary(record)
                rows[record["id"]] = (what, versions(ecosystem, affected), record.get("aliases") or [], words)
    reports = {i for rows in packages.values() for i in rows}
    lines = []
    for key, rows in packages.items():
        line = [key]
        for i, (what, spec, aliases, words) in sorted(rows.items()):
            spec = {"*"} if "*" in spec else spec or {"?"}
            known = sorted({a for a in aliases if a != i and (a in rows or a.startswith("CVE-")) and NAME.match(a) and "," not in a})
            line.append("|".join([what, i, " ".join(sorted(spec)), ",".join(known), words]).rstrip("|"))
        lines.append("\t".join(line))
    lines.sort(key=lambda line: line.split("\t", 1)[0].encode())
    date = datetime.datetime.fromisoformat(newest).astimezone(datetime.timezone.utc)
    head = ["cortex-package-list", str(LAYOUT), date.strftime("%Y-%m-%dT%H:%M:%SZ"), str(len(lines)), str(len(reports))]
    head.append("no-attacks" if used is None else "attacks")
    return "\n".join(["\t".join(head), *lines]) + "\n"


def compressed(text):
    return gzip.compress(text.encode(), 9, mtime=0)


def download_attacks(folder):
    """Fetches ENISA's file. Without it there is none, not an old one, and the list says so."""
    target = folder / "attacks.json"
    target.unlink(missing_ok=True)
    try:
        with urllib.request.urlopen(ATTACKS, timeout=60) as answer:
            target.write_bytes(answer.read(16 << 20))
        print(f"attacks: {target.stat().st_size:,} bytes")
    except OSError as why:
        print(f"what is used in attacks could not be fetched: {why}", file=sys.stderr)


def download(folder):
    for ecosystem in ECOSYSTEMS:
        target = folder / ecosystem / "all.zip"
        target.parent.mkdir(parents=True, exist_ok=True)
        part = target.with_suffix(".part")
        with urllib.request.urlopen(SOURCE.format(ecosystem), timeout=60) as answer, part.open("wb") as out:
            while block := answer.read(1 << 20):
                out.write(block)
        part.replace(target)
        print(f"{ecosystem}: {target.stat().st_size:,} bytes")


def main():
    args = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    args.add_argument("--from", dest="folder", type=pathlib.Path, default=CACHE)
    args.add_argument("--download", action="store_true")
    args.add_argument("--out", type=pathlib.Path)
    args.add_argument("--sizes", action="store_true")
    args = args.parse_args()
    if args.download:
        download(args.folder)
        download_attacks(args.folder)
    used = kept_attacks(args.folder)
    loaded = lambda: ((e, records(args.folder, e)) for e in ECOSYSTEMS)
    for name, with_all in (("whole list", True), ("malicious only", False)):
        if not (args.sizes or (with_all and args.out)):
            continue
        text = build(loaded(), with_all, used)
        packed = compressed(text)
        head = text.split("\n", 1)[0].split("\t")
        print(f"{name}: {head[3]} packages, {head[4]} reports to {head[2]}; {len(text.encode()):,} bytes, {len(packed):,} compressed")
        if with_all and args.out:
            args.out.write_bytes(packed)


if __name__ == "__main__":
    main()
