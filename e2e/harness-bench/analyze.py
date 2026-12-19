#!/usr/bin/env python3
"""Per-trial failure signals, measured from the logs, for Cortex (report.json) and Pi/Oppi
(trajectory.json): context per call, truncated outputs, edit failures, command timeouts, test runs,
commits, how the run ended. One line per trial; --json for the raw rows.

    analyze.py --runs ~/.cache/cortex-agents/harness-bench/runs --job pilot-dswe-cortex --job pilot-dswe-oppi
"""
import argparse
import collections
import json
import re
from pathlib import Path

TEST = re.compile(r"\b(go test|pytest|python3? -m pytest|unittest|npm (run )?test|npx (jest|vitest)|jest|vitest|"
                  r"cargo test|make test|tox|bun test|deno test|mvn test|gradle test)\b")
COMMIT = re.compile(r"\bgit commit\b")
TIMEOUT = re.compile(r"timed out after|Command timed out|timeout", re.I)
TRUNC = re.compile(r"_truncated\": true|chars omitted|\[\.\.\. |output truncated|truncated to", re.I)


def meter_rows(path):
    by = collections.defaultdict(list)
    if path.exists():
        for line in path.open():
            try:
                r = json.loads(line)
            except ValueError:
                continue
            by[r.get("tag")].append(r)
    return by


def cortex_calls(rep):
    for s in rep.get("steps", []):
        yield s["tool"], s.get("input") or {}, s.get("output") or "", bool(s.get("error"))


def pi_calls(traj):
    for st in traj.get("steps", []):
        obs = {r.get("source_call_id"): r.get("content") for r in (st.get("observation") or {}).get("results", [])}
        for c in st.get("tool_calls") or []:
            out = obs.get(c.get("tool_call_id")) or ""
            if not isinstance(out, str):
                out = json.dumps(out)
            err = out.startswith(("Error", "error:")) or "Could not find" in out[:300]
            yield c.get("function_name"), c.get("arguments") or {}, out, err


def final_text(rep, traj):
    if rep is not None:
        return rep.get("answer") or ""
    msgs = [st.get("message") for st in traj.get("steps", []) if st.get("source") == "agent" and st.get("message")]
    return msgs[-1] if msgs else ""


def trial(d, meter):
    res = json.loads((d / "result.json").read_text())
    rw = (res.get("verifier_result") or {}).get("rewards") or {}
    exc = (res.get("exception_info") or {}).get("exception_type")
    rp, tp = d / "agent/report.json", d / "agent/trajectory.json"
    rep = json.loads(rp.read_text()) if rp.exists() else None
    traj = json.loads(tp.read_text()) if tp.exists() else None
    calls = list(cortex_calls(rep)) if rep else list(pi_calls(traj)) if traj else []
    commands = [str(i.get("command", "")) for t, i, _, _ in calls if t in ("bash__run", "bash")]
    edits = [(t, i, o, e) for t, i, o, e in calls if t in ("filesystem__fs_edit", "filesystem__fs_write", "edit", "write")]
    reads = collections.Counter(str(i.get("path")) for t, i, _, _ in calls if t in ("filesystem__fs_read", "read"))
    services = [t for t, i, _, _ in calls if t == "terminal_start"
                or re.search(r"nohup|setsid|&\s*$|&\s*\n", str(i.get("command", "")))]
    meters = meter.get(d.name, [])
    big = [m for m in meters if m.get("input", 0) >= 800]
    row = {
        "trial": d.name, "task": d.name.rsplit("__", 1)[0],
        "reward": rw.get("reward"), "f2p": rw.get("f2p"), "p2p": rw.get("p2p"), "exception": exc,
        "ending": (rep or {}).get("ending"), "seconds": round((rep or {}).get("seconds") or 0),
        "calls": len(meters), "side_calls": len(meters) - len(big),
        "max_ctx": max((m.get("input", 0) for m in meters), default=0),
        "ctx_last": big[-1].get("input", 0) if big else 0,
        "out_tokens": sum(m.get("output", 0) for m in meters),
        "tools": len(calls), "failed": sum(e for *_, e in calls),
        "edits": len(edits), "edit_fail": sum(e for *_, e in edits),
        "timeouts": sum(bool(TIMEOUT.search(o[:400])) and t in ("bash__run", "bash") for t, _, o, _ in calls),
        "truncated": sum(bool(TRUNC.search(o)) for _, _, o, _ in calls),
        "out_chars": sum(len(o) for *_, o, _ in calls),
        "test_runs": sum(bool(TEST.search(c)) for c in commands),
        "commit": any(COMMIT.search(c) for c in commands),
        "rereads": sum(n - 1 for n in reads.values() if n > 1),
        "services": len(services),
        "cached_share": round(sum(m.get("cached", 0) for m in meters) / max(1, sum(m.get("input", 0) for m in meters)), 2),
        "stuck": (rep or {}).get("stuck_nudges"),
        "files": sorted({str(i.get("path", "")) for _, i, _, _ in edits})[:12],
        "final": final_text(rep, traj or {})[:300].replace("\n", " "),
    }
    return row


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--runs", type=Path, required=True)
    ap.add_argument("--job", action="append", required=True)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--meter", default="meter.jsonl", help="the meter's log, in --runs")
    a = ap.parse_args()
    meter = meter_rows(a.runs / a.meter)
    rows = []
    for job in a.job:
        for d in sorted((a.runs / job).glob("*__*")):
            if (d / "result.json").exists():
                rows.append({"job": job, **trial(d, meter)})
    if a.json:
        print(json.dumps(rows, indent=1))
        return
    cols = ["job", "task", "reward", "f2p", "exception", "ending", "seconds", "calls", "side_calls", "max_ctx",
            "tools", "failed", "edits", "edit_fail", "timeouts", "truncated", "test_runs", "commit", "rereads", "services", "cached_share", "stuck"]
    print("| " + " | ".join(cols) + " |")
    print("|" + "---|" * len(cols))
    for r in rows:
        print("| " + " | ".join(str(round(r[c], 2) if isinstance(r[c], float) else r[c]) for c in cols) + " |")


if __name__ == "__main__":
    main()
