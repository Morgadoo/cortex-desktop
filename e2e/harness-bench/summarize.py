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


INFRA = ("error sending request", "auth_unavailable", "Connection error", "benchmark budget reached",
         "the reply ended before the provider ended it", "The provider is limiting requests")


def infra(d, report):
    """The model's endpoint failed the trial, not the agent: as the leaderboard, it leaves the count."""
    text = (report or {}).get("message", "")
    pi = d / "agent" / "pi.txt"
    if pi.exists():
        tail = pi.read_text(errors="replace")[-4000:]
        text += tail if '"auto_retry_end","success":false' in tail else ""
    return any(m in text for m in INFRA)


def trials(job_dir):
    if not Path(job_dir).is_dir():
        return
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
        report = json.loads(report.read_text()) if report.exists() else None
        if infra(d, report):
            reward, exc = None, "infra"
        yield {
            "trial": d.name,
            "task": r.get("task_name", d.name.split("__")[0]).split("/")[-1],
            "reward": reward,
            "exception": exc,
            "report": report,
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
        counts = collections.defaultdict(lambda: [0, 0, 0.0])
        for row in csv.DictReader(f.open()):
            if row["verdict"] == "infra-excluded":
                continue
            c = counts[row["task"]]
            c[0] += row["verdict"] == "pass"
            c[1] += 1
            c[2] += float(row.get("cost_usd") or 0)
        for task, c in counts.items():
            out[task][harness] = tuple(c)
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", required=True)
    ap.add_argument("--job", action="append", required=True,
                    help="label=job-name, or label=job1+job2 for attempts run as several jobs")
    ap.add_argument("--board")
    ap.add_argument("--setup", default="GLM-5.3-Flash_high")
    ap.add_argument("--bench", default="terminal-bench-2.1")
    ap.add_argument("--json")
    ap.add_argument("--meter", default="meter.jsonl", help="the meter's log, in --runs (meter-opus.jsonl...)")
    a = ap.parse_args()
    runs = Path(a.runs).expanduser()
    meter = meter_by_tag(runs / a.meter)
    boardd = board(Path(a.board).expanduser() if a.board else None, a.setup, a.bench)
    rows = collections.defaultdict(dict)
    totals = {}
    for spec in a.job:
        label, jobs = spec.split("=", 1)
        t = {"n": 0, "pass": 0, "cost": 0.0, "input": 0, "cached": 0, "output": 0, "infra": 0}
        for tr in (tr for job in jobs.split("+") for tr in trials(runs / job)):
            m = meter.get(tr["trial"], {"input": 0, "cached": 0, "output": 0, "cost": 0.0, "calls": 0, "errors": 0})
            passed = (tr["reward"] or 0) >= 1
            cell = rows[tr["task"]].setdefault(label, {"pass": 0, "n": 0, "cost": 0.0, "calls": 0, "marks": ""})
            if tr["exception"] == "infra":
                # Out of the count, as the leaderboard's infra-excluded trials; its tokens still cost.
                cell["marks"] += "E"
                t["infra"] += 1
                t["cost"] += m["cost"]
                continue
            cell["pass"] += passed
            cell["n"] += 1
            cell["cost"] += m["cost"]
            cell["calls"] += m["calls"]
            cell["marks"] += "✓" if passed else "✗"
            t["n"] += 1
            t["pass"] += passed
            for k in ("cost", "input", "cached", "output"):
                t[k] += m[k]
        totals[label] = t
    labels = [s.split("=", 1)[0] for s in a.job]
    print("| Task | " + " | ".join(f"{l} (passes, USD/attempt, calls/attempt)" for l in labels)
          + " | Board Oppi (passes, USD/attempt) | Board, all harnesses |")
    print("|---|" + "---|" * len(labels) + "---|---|")
    for task in sorted(rows):
        cells = []
        for l in labels:
            r = rows[task].get(l)
            if not r:
                cells.append("–")
                continue
            n = max(r["n"], 1)
            cells.append(f"{r['marks']} {r['pass']}/{r['n']}, ${r['cost'] / n:.3f}, {r['calls'] / n:.0f}")
        b = boardd.get(task, {})
        opp = b.get("oppi")
        allp = sum(v[0] for v in b.values())
        alln = sum(v[1] for v in b.values())
        print(f"| {task} | " + " | ".join(cells)
              + f" | {f'{opp[0]}/{opp[1]}, ${opp[2] / opp[1]:.3f}' if opp else '–'}"
              + f" | {f'{allp / alln:.0%}' if alln else '–'} |")
    opp_rows = [boardd[t]["oppi"] for t in rows if "oppi" in boardd.get(t, {})]
    if opp_rows:
        p, n, c = (sum(x[i] for x in opp_rows) for i in range(3))
        print(f"\nboard oppi on these tasks: {p}/{n} ({p / n:.0%}), ${c / n:.4f}/attempt")
    print()
    for l, t in totals.items():
        if t["n"]:
            print(f"{l}: {t['pass']}/{t['n']} ({t['pass'] / t['n']:.0%}), ${t['cost']:.3f} total, "
                  f"${t['cost'] / t['n']:.4f}/trial, tokens in {t['input']} (cached {t['cached']}) out {t['output']}, "
                  f"left out for endpoint failures {t['infra']}")
    if a.json:
        Path(a.json).write_text(json.dumps({"rows": rows, "totals": totals}, indent=1, default=str))


if __name__ == "__main__":
    main()
