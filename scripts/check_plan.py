#!/usr/bin/env python3
"""Run python3 scripts/check_plan.py to check implementation plan detail rows."""

import re
from pathlib import Path

PLAN = Path("docs/plano-de-implementacao.md")
PACKAGE = re.compile(r"((?:[RV]\d+\.\d+|[GWX]\d+)[a-zA-Z]?)\s+`([^`]+)`")
PREPARATION = re.compile(r"(P\d+)")
HEADERS = {("ID · nome", "Entrega"): PACKAGE, ("ID", "O quê"): PREPARATION}
SEPARATOR = re.compile(r"\|(?:\s*:?-+:?\s*\|)+")


def check(text):
    lines = text.splitlines()
    seen = {}
    errors = []
    pattern = None
    attached = False
    for number, raw in enumerate(lines, 1):
        line = raw.strip()
        if line.startswith("#"):
            pattern = None
        if not line.startswith("|"):
            attached = False
            continue

        if number < len(lines) and SEPARATOR.fullmatch(lines[number].strip()):
            # Every table starts a new scope, including summaries and the log.
            header = tuple(cell.strip() for cell in line.split("|", 3)[1:3])
            pattern = HEADERS.get(header)
            attached = True
            continue

        first = line.split("|", 2)[1].strip()
        match = pattern and pattern.fullmatch(first)
        if not match:
            continue
        if not attached:
            errors.append(f"{number}: detached row {first}")
        for kind, value in zip(("ID", "slug"), match.groups()):
            previous = seen.setdefault((kind, value), number)
            if previous != number:
                errors.append(f"{number}: duplicate {kind} {value} (first line {previous})")

    return errors if seen else ["no detail rows found"]


def main():
    path = Path(__file__).resolve().parents[1] / PLAN
    errors = check(path.read_text(encoding="utf-8"))
    for error in errors:
        print(f"{PLAN.as_posix()}:{error}")
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
