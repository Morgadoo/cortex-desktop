#!/usr/bin/env python3
"""Check the implementation plan: detail rows, and the totals counted from them. Check the progress
log too: an entry both done and open, which a merge leaves when a branch still has the old line.

    python3 scripts/check_plan.py            report what is wrong
    python3 scripts/check_plan.py --write    count again and correct the totals
"""

import re
import sys
from collections import Counter
from pathlib import Path

PLAN = Path("docs/plano-de-implementacao.md")
PROGRESS = Path("track.md")
PACKAGE = re.compile(r"((?:[RV]\d+\.\d+|[GWX]\d+)(?:[a-zA-Z]\d?)?)\s+`([^`]+)`")
PREPARATION = re.compile(r"(P\d+)")
HEADERS = {("ID · nome", "Entrega"): PACKAGE, ("ID", "O quê"): PREPARATION}
ENTRY = re.compile(r"- \*\*(.+?)\*\*:?\s+`\[([ x~!])\]`")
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


STATES = {"x": "done", "~": "ongoing", "!": "blocked", " ": "open"}
NOT_COUNTED = {"G2"}  # Put off by the plan, outside every total.


def count(text):
    """Counts the detail rows of each phase, by size and by state."""
    phases = {}
    pattern = size = None
    for raw in text.splitlines():
        line = raw.strip()
        if not line.startswith("|"):
            pattern = pattern if line == "" else None
            continue
        cells = [cell.strip() for cell in re.split(r"(?<!\\)\|", line)[1:-1]]
        if tuple(cells[:2]) in HEADERS:
            pattern = HEADERS[tuple(cells[:2])]
            size = cells.index("Tam.") if "Tam." in cells else None
            continue
        match = pattern and pattern.fullmatch(cells[0])
        if not match or match.group(1) in NOT_COUNTED:
            continue
        # A V, R, G, W or X package belongs to the phase its ID starts with.
        phase = "Preparação" if match.group(1)[0] == "P" else re.match(r"[RV]\d+|[GWX]", match.group(1))[0]
        state = re.search(r"`\[([x~! ])\]`", cells[-1])
        row = phases.setdefault(phase, Counter())
        row["total"] += 1
        row[STATES[state[1]] if state else "unmarked"] += 1
        if size is not None and cells[size] in ("S", "M", "L"):
            row[cells[size]] += 1
    return phases


def summary(row):
    """The state of a phase as the table of phases words it."""
    if row["done"] == row["total"]:
        return f"`[x]` {row['done']} de {row['total']}"
    mark = "!" if row["blocked"] == row["total"] else "~" if row["done"] or row["ongoing"] else " "
    parts = [f"`[{mark}]` {row['done']} de {row['total']}"]
    if row["ongoing"]:
        parts.append(f"{row['ongoing']} em curso")
    if row["blocked"]:
        parts.append(f"{row['blocked']} bloqueada" + ("s" if row["blocked"] > 1 else ""))
    return "; ".join(parts)


def recount(text):
    """The plan with its three totals (phases, count line, sizes) taken from the rows."""
    phases = count(text)
    whole = sum(phases.values(), Counter())
    names = {"Prep.": "Preparação"}
    lines = text.split("\n")
    header = None
    for index, line in enumerate(lines):
        if not line.startswith("|"):
            header = None
            if line.startswith("**Contagem ("):
                prepared = phases.get("Preparação", Counter())["total"]
                lines[index] = re.sub(
                    r"\):\*\* .*? por fazer\.",
                    f"):** {whole['total'] - prepared} pacotes e {prepared} linhas de preparação. "
                    f"Das {whole['total']} linhas, {whole['done']} feitas, {whole['ongoing']} em curso, "
                    f"{whole['blocked']} bloqueadas e {whole['open']} por fazer.",
                    line,
                )
            continue
        cells = [cell.strip() for cell in line.split("|")[1:-1]]
        if header is None:
            header = cells
            continue
        if header[:2] == ["Fase", "Objetivo numa linha"]:
            phase = names.get(cells[0], cells[0].split(" ")[0])
            if phase in phases:
                cells[-2:] = [str(phases[phase]["total"]), summary(phases[phase])]
                lines[index] = "| " + " | ".join(cells) + " |"
        elif header[:2] == ["Fase", "S"] and cells[0] in (*phases, "Total"):
            row = whole if cells[0] == "Total" else phases[cells[0]]
            keys = ("S", "M", "L", "done", "ongoing", "blocked", "open", "total")
            lines[index] = "| " + " | ".join([cells[0], *(str(row[key]) for key in keys)]) + " |"
    return "\n".join(lines)


def check_totals(text):
    """Every total that differs from the rows it counts."""
    pairs = zip(text.split("\n"), recount(text).split("\n"))
    errors = [f"{number}: total is not what the rows say, expected {want}"
              for number, (have, want) in enumerate(pairs, 1) if have != want]
    return errors + [f"{phase}: {row['unmarked']} rows without a state"
                     for phase, row in count(text).items() if row["unmarked"]]


def check_progress(text):
    """Every entry of the progress log still open although another line says it is done."""
    entries = [(number, *found.groups()) for number, line in enumerate(text.split("\n"), 1)
               if (found := ENTRY.match(line))]
    done = {title: number for number, title, state in entries if state == "x"}
    return [f"{number}: {title} is done in line {done[title]}, remove this older line"
            for number, title, state in entries if state != "x" and title in done]


def main():
    root = Path(__file__).resolve().parents[1]
    path = root / PLAN
    text = path.read_text(encoding="utf-8")
    if "--write" in sys.argv[1:]:
        text = recount(text)
        path.write_text(text, encoding="utf-8")
    errors = [f"{PLAN.as_posix()}:{error}" for error in check(text) + check_totals(text)]
    progress = check_progress((root / PROGRESS).read_text(encoding="utf-8"))
    errors += [f"{PROGRESS.as_posix()}:{error}" for error in progress]
    for error in errors:
        print(error)
    return int(bool(errors))


if __name__ == "__main__":
    raise SystemExit(main())
