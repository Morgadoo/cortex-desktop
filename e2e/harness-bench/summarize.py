#!/usr/bin/env python3
"""Summarizes benchmark jobs: per task and per harness, the verdict, the tokens and cost the meter
counted, time, and the leaderboard's own pass rate on that task for the same model and effort.

    summarize.py --runs ~/.cache/cortex-agents/harness-bench/runs \
        --job cortex=pilot-tb-cortex --job oppi=pilot-tb-oppi \
        [--board ~/.cache/cortex-agents/harness-bench/research/bucket/results] \
        [--setup GLM-5.3-Flash_high] [--bench terminal-bench-2.1] [--json out.json]

The board's files are the public results bucket of the Harness Leaderboard
(huggingface.co/buckets/harness-hub/harness-leaderboard, results/<harness>/<setup>/<bench>/trials.csv).
"""

import argparse
import collections
import csv
import json
from pathlib import Path


def meter_by_tag(path):
    out = collections.defaultdict(lambda: {"input": 0, "cached": 0, "output": 0, "cost": 0.0, "calls": 0, "errors": 0})
    if not path.exists():
        return out
    for line in path.open():
        try:
            r = json.loads(line)
        except ValueError:
            continue
        m = out[r["tag"]]
        for k in ("input", "cached", "output", "cost"):
            m[k] += r.get(k) or 0
        m["calls"] += 1
        m["errors"] += r.get("status", 200) >= 400
    return out


def trials(job_dir):
    for d in sorted(Path(job_dir).iterdir()):
        res = d / "result.json"
        if not d.is_dir() or not res.exists():
            continue
        r = json.loads(res.read_text())
        reward = None
        vr = r.get("verifier_result") or {}
        rewards = vr.get("rewards") or {}
        if rewards:
            reward = rewards.get("reward", next(iter(rewards.values())))
        exc = (r.get("exception_info") or {}).get("exception_type")
        started, ended = r.get("started_at"), r.get("finished_at")
        report = d / "agent" / "report.json"
        yield {
            "trial": d.name,
            "task": r.get("task_name", d.name.split("__")[0]).split("/")[-1],
            "reward": reward,
            "exception": exc,
            "report": json.loads(report.read_text()) if report.exists() else None,
            "started": started,
            "ended": ended,
        }


def board(board_dir, setup, bench):
    """task -> {harness: (passes, attempts)} from the leaderboard's trials.csv files."""
    out = collections.defaultdict(dict)
    if not board_dir:
        return out
    for f in Path(board_dir).glob(f"*/{setup}/{bench}/trials.csv"):
        harness = f.parts[-4]
        counts = collections.defaultdict(lambda: [0, 0])
        for row in csv.DictReader(f.open()):
            if row["verdict"] == "infra-excluded":
                continue
            c = counts[row["task"]]
            c[0] += row["verdict"] == "pass"
            c[1] += 1
        for task, c in counts.items():
            out[task][harness] = tuple(c)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", required=True)
    ap.add_argument("--job", action="append", required=True, help="label=job-name")
    ap.add_argument("--board")
    ap.add_argument("--setup", default="GLM-5.3-Flash_high")
    ap.add_argument("--bench", default="terminal-bench-2.1")
    ap.add_argument("--json")
    a = ap.parse_args()
    runs = Path(a.runs).expanduser()
    meter = meter_by_tag(runs / "meter.jsonl")
    boardd = board(Path(a.board).expanduser() if a.board else None, a.setup, a.bench)
    rows = collections.defaultdict(dict)
    totals = {}
    for spec in a.job:
        label, job = spec.split("=", 1)
        t = {"n": 0, "pass": 0, "cost": 0.0, "input": 0, "cached": 0, "output": 0, "infra": 0}
        for tr in trials(runs / job):
            m = meter.get(tr["trial"], {"input": 0, "cached": 0, "output": 0, "cost": 0.0, "calls": 0, "errors": 0})
            passed = (tr["reward"] or 0) >= 1
            rows[tr["task"]][label] = {**tr, "meter": m, "passed": passed}
            t["n"] += 1
            t["pass"] += passed
            t["infra"] += tr["exception"] is not None and tr["reward"] is None
            for k in ("cost", "input", "cached", "output"):
                t[k] += m[k]
        totals[label] = t
    labels = [s.split("=", 1)[0] for s in a.job]
    print(f"| Task | " + " | ".join(f"{l}" for l in labels) + " | Board Oppi | Board all harnesses |")
    print("|---|" + "---|" * len(labels) + "---|---|")
    for task in sorted(rows):
        cells = []
        for l in labels:
            r = rows[task].get(l)
            if not r:
                cells.append("–")
                continue
            mark = "✓" if r["passed"] else ("erro" if r["reward"] is None else "✗")
            cells.append(f"{mark} ${r['meter']['cost']:.3f} {r['meter']['calls']}c")
        b = boardd.get(task, {})
        opp = b.get("oppi")
        allp = sum(p for p, _ in b.values())
        alln = sum(n for _, n in b.values())
        print(f"| {task} | " + " | ".join(cells)
              + f" | {f'{opp[0]}/{opp[1]}' if opp else '–'} | {f'{allp / alln:.0%}' if alln else '–'} |")
    print()
    for l, t in totals.items():
        if t["n"]:
            print(f"{l}: {t['pass']}/{t['n']} ({t['pass'] / t['n']:.0%}), ${t['cost']:.3f} total, "
                  f"${t['cost'] / t['n']:.4f}/trial, tokens in {t['input']} (cached {t['cached']}) out {t['output']}, "
                  f"errors without verdict {t['infra']}")
    if a.json:
        Path(a.json).write_text(json.dumps({"rows": rows, "totals": totals}, indent=1, default=str))


if __name__ == "__main__":
    main()
