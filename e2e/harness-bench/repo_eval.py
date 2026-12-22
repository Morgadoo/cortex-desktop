#!/usr/bin/env python3
"""Runs a code agent on historical tasks of this repository and judges it with the evaluator's own
tests (change `repo-eval-cases`).

    repo_eval.py --list
    repo_eval.py --prove [--case ID ...]         each case fails on its parent and passes on the fix
    repo_eval.py --test ID --tree DIR            judge a changed checkout, isolated
    repo_eval.py --run --out DIR --model M ...   agent attempts, two per model; spends money
    repo_eval.py --report --out DIR              every round: passed, failed, unusable or missing

The cases are in repo-cases.json. A candidate never chooses the test or the command: the judged
tree is the case's parent commit, plus the candidate's changed files, minus its edits to anything
that decides how tests run, plus the test files of the historical fix. The command runs under
Bubblewrap with no network, no home folder, a read-only tree and a time limit. Code written to
forge the test output inside the test's own process is not detected; the stored diff is there
for review.

`--tree` and attempts need only git; the tests need what their case says (`node`, `python3`, or
`cargo` with the crates already downloaded), and `node_modules` in the checkout or at
--node-modules. Standard library only. Linux only.
"""

import argparse
import collections
import fnmatch
import hashlib
import io
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import threading
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
SHA = re.compile(r"[0-9a-f]{40}")
# Files that decide how tests run. A candidate's edit to one of them is not judged.
PROTECTED = ("package.json", "package-lock.json", ".npmrc", "tsconfig*.json",
             "rust-toolchain", "rust-toolchain.toml")
PROTECTED_PATHS = ("scripts/test-webview.mjs",)
PROTECTED_DIRS = ("node_modules", ".cargo")
TAIL = 32 * 1024
AGENT = ["{agent_bin}", "-p", "--code", "{repo}", "--task-file", "{task}", "--model", "{model}",
         "--output-dir", "{out}", "--keep", "--no-record", "--time-limit", "{time_limit}",
         "--max-turns", "{max_turns}", "--max-price", "{max_price}"]
# The headless run's report.json (R13.1a), as much of it as an attempt keeps.
REPORT_KEYS = ("model", "ending", "exit_code", "message", "model_calls", "tool_calls",
               "failed_tool_calls", "stuck_nudges", "stuck_stopped", "input_tokens",
               "output_tokens", "cached_tokens", "cost", "priced_cost", "seconds")


class EvalError(Exception):
    """A round or a command that could not be judged, as opposed to a failed test."""


# --- cases ---------------------------------------------------------------------------------------

def safe_path(path):
    parts = path.split("/")
    return bool(path) and not path.startswith("/") and ".." not in parts and ".git" not in parts


def load_cases(path):
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    cases, seen = data.get("cases"), set()
    if not isinstance(cases, list) or not cases:
        raise EvalError(f"{path}: no cases")
    for c in cases:
        name = c.get("id", "?")
        if not re.fullmatch(r"[a-z0-9][a-z0-9-]*", name) or name in seen:
            raise EvalError(f"case {name}: bad or repeated id")
        seen.add(name)
        for key in ("parent", "fix"):
            if not SHA.fullmatch(c.get(key, "")):
                raise EvalError(f"case {name}: {key} must be a full commit id")
        files = c.get("evaluator_files")
        if not files or not all(safe_path(f) for f in files):
            raise EvalError(f"case {name}: evaluator_files must be paths inside the repository")
        command = c.get("command")
        if not command or not all(isinstance(a, str) for a in command):
            raise EvalError(f"case {name}: command must be a list of arguments")
        if type(c.get("min_passed")) is not int or c["min_passed"] < 1:
            raise EvalError(f"case {name}: min_passed must be at least 1")
        if c.get("needs") not in ("node", "python", "rust"):
            raise EvalError(f"case {name}: needs must be node, python or rust")
        if not str(c.get("task", "")).strip():
            raise EvalError(f"case {name}: no task text")
    return cases


def cases_hash(cases):
    text = json.dumps(cases, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(text.encode()).hexdigest()


def pick(cases, names):
    if not names:
        return cases
    by_id = {c["id"]: c for c in cases}
    unknown = [n for n in names if n not in by_id]
    if unknown:
        raise EvalError("unknown case: " + ", ".join(unknown))
    return [by_id[n] for n in names]


# --- git -----------------------------------------------------------------------------------------

def git(args, gitdir=None, worktree=None, index=None, cwd=None, data=None):
    """git with none of the user's or a candidate's configuration, hooks or monitors."""
    env = {"PATH": os.environ.get("PATH", "/usr/bin:/bin"), "HOME": "/nonexistent",
           "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null", "LC_ALL": "C.UTF-8"}
    if index:
        env["GIT_INDEX_FILE"] = str(index)
    argv = ["git", "-c", "core.hooksPath=/dev/null", "-c", "core.fsmonitor=false",
            "-c", "core.autocrlf=false", "-c", "core.quotePath=false"]
    if gitdir:
        argv.append(f"--git-dir={gitdir}")
    if worktree:
        argv.append(f"--work-tree={worktree}")
    done = subprocess.run(argv + args, cwd=cwd or worktree, env=env, input=data,
                          capture_output=True)
    if done.returncode:
        raise EvalError(f"git {args[0]}: {done.stderr.decode('utf-8', 'replace').strip()[:500]}")
    return done.stdout


class Store:
    """The evaluator's own bare clone: candidate trees are written here and nowhere else."""

    def __init__(self, repo, scratch):
        self.scratch = Path(scratch)
        self.gitdir = self.scratch / "eval.git"
        git(["clone", "--quiet", "--bare", "--shared", str(Path(repo).resolve()), str(self.gitdir)])

    def git(self, args, **kw):
        return git(args, gitdir=self.gitdir, **kw)

    def tree(self, commit):
        return self.git(["rev-parse", "--verify", f"{commit}^{{tree}}"]).decode().strip()

    def candidate_tree(self, parent, worktree):
        """The tree of a changed checkout, against `parent`. Its own .git is never read."""
        worktree = Path(worktree).resolve()
        for folder, dirs, files in os.walk(worktree):
            if folder == str(worktree):
                dirs[:] = [d for d in dirs if d not in (".git", "node_modules", "target")]
                continue
            dirs[:] = [d for d in dirs if d not in ("node_modules", "target")]
            if ".git" in dirs or ".git" in files:
                raise EvalError("nested_repository")
        index = self.scratch / "candidate.index"
        index.unlink(missing_ok=True)
        self.git(["read-tree", parent], index=index)
        self.git(["add", "-A", "--", "."], worktree=worktree, index=index)
        return self.git(["write-tree"], index=index).decode().strip()

    def changed(self, parent, tree):
        out = self.git(["diff", "--name-only", "--no-renames", "-z", self.tree(parent), tree])
        return [p for p in out.decode("utf-8", "surrogateescape").split("\0") if p]

    def diff(self, parent, tree):
        return self.git(["diff", "--binary", "--no-renames", self.tree(parent), tree])

    def entry(self, commit, path):
        line = self.git(["ls-tree", commit, "--", path]).decode().strip()
        if not line:
            return None
        mode, kind, rest = line.split(None, 2)
        return (mode, rest.split("\t", 1)[0]) if kind == "blob" else None

    def export(self, tree, dest):
        """Writes a tree as plain files; a link that leaves it is refused."""
        data = self.git(["archive", "--format=tar", tree])
        Path(dest).mkdir(parents=True, exist_ok=True)
        try:
            with tarfile.open(fileobj=io.BytesIO(data)) as tar:
                tar.extractall(dest, filter="data")
        except tarfile.TarError as e:
            raise EvalError(f"unsafe_tree: {e}") from e


def protected(path, case):
    parts = path.split("/")
    return (path in case["evaluator_files"] or path in PROTECTED_PATHS
            or any(d in parts for d in PROTECTED_DIRS)
            or any(fnmatch.fnmatchcase(parts[-1], p) for p in PROTECTED))


def judged_tree(store, case, candidate):
    """The tree the test runs on, and the candidate's changes that were set aside."""
    refused = [p for p in store.changed(case["parent"], candidate) if protected(p, case)]
    index = store.scratch / "judged.index"
    index.unlink(missing_ok=True)
    store.git(["read-tree", candidate], index=index)
    wanted = {p: case["parent"] for p in refused}
    wanted.update({p: case["fix"] for p in case["evaluator_files"]})
    # Removals first, so a candidate's folder where a file belongs does not block the file.
    info = [f"0 {'0' * 40}\t{p}" for p in wanted]
    for path, commit in wanted.items():
        entry = store.entry(commit, path)
        if entry:
            info.append(f"{entry[0]} {entry[1]}\t{path}")
        elif commit == case["fix"]:
            raise EvalError(f"case {case['id']}: {path} is not a file of the fix")
    store.git(["update-index", "--index-info"], index=index, data=("\n".join(info) + "\n").encode())
    return store.git(["write-tree"], index=index).decode().strip(), refused


# --- processes -----------------------------------------------------------------------------------

def end_group(process):
    try:
        os.killpg(process.pid, signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        pass


def run_bounded(argv, timeout, env=None, cwd=None):
    """Runs in its own process group, keeps the end of the output, ends the group at the limit."""
    started = time.monotonic()
    process = subprocess.Popen(argv, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                               stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                               start_new_session=True)
    tail = bytearray()

    def drain():
        for chunk in iter(lambda: process.stdout.read1(65536), b""):
            tail.extend(chunk)
            del tail[:-TAIL]

    reader = threading.Thread(target=drain, daemon=True)
    reader.start()
    timed_out = False
    try:
        process.wait(timeout)
    except subprocess.TimeoutExpired:
        timed_out = True
    finally:
        end_group(process)
        process.wait()
    reader.join(10)
    return {"exit_code": process.returncode, "timed_out": timed_out,
            "seconds": round(time.monotonic() - started, 2),
            "output": tail.decode("utf-8", "replace")}


def sandbox_argv(tree, command, node_modules=None, rust=None):
    """bwrap's command line: system folders and the tree read-only, nothing of the home folder."""
    bwrap = shutil.which("bwrap")
    if not bwrap:
        raise EvalError("sandbox: bwrap is not installed")
    argv = [bwrap, "--unshare-all", "--die-with-parent", "--new-session", "--clearenv",
            "--ro-bind", "/usr", "/usr"]
    for name in ("/bin", "/sbin", "/lib", "/lib64"):
        if os.path.islink(name):
            argv += ["--symlink", os.readlink(name), name]
        elif os.path.isdir(name):
            argv += ["--ro-bind", name, name]
    for name in ("/etc/ld.so.cache", "/etc/alternatives"):
        argv += ["--ro-bind-try", name, name]
    argv += ["--proc", "/proc", "--dev", "/dev", "--size", str(1 << 30), "--tmpfs", "/tmp",
             "--dir", "/tmp/home", "--ro-bind", str(tree), "/work"]
    path = ["/usr/bin", "/bin"]
    env = {"HOME": "/tmp/home", "TMPDIR": "/tmp", "LANG": "C.UTF-8", "LC_ALL": "C.UTF-8",
           "PYTHONDONTWRITEBYTECODE": "1",
           "NODE_OPTIONS": "--test-reporter=tap --test-reporter-destination=stdout"}
    program = command[0]
    if rust:
        cargo_home, rustup_home, target = rust
        argv += ["--ro-bind", str(cargo_home), "/cargo", "--ro-bind", str(rustup_home), "/rustup",
                 "--bind", str(target), "/target"]
        env.update(CARGO_HOME="/cargo", RUSTUP_HOME="/rustup", CARGO_TARGET_DIR="/target",
                   CARGO_NET_OFFLINE="true", CARGO_INCREMENTAL="0")
        if os.environ.get("CARGO_BUILD_JOBS"):
            env["CARGO_BUILD_JOBS"] = os.environ["CARGO_BUILD_JOBS"]
        path.insert(0, "/cargo/bin")
    else:
        found = shutil.which(program)
        if not found:
            raise EvalError(f"sandbox: {program} is not installed")
        real = Path(found).resolve()
        if not str(real).startswith("/usr/"):
            # An installation outside the system folders (a CI tool cache): its prefix only.
            prefix = real.parent.parent
            argv += ["--ro-bind", str(prefix), str(prefix)]
            path.insert(0, str(real.parent))
    if node_modules:
        argv += ["--ro-bind", str(node_modules), "/work/node_modules"]
    env["PATH"] = ":".join(path)
    for key, value in env.items():
        argv += ["--setenv", key, value]
    return argv + ["--chdir", "/work", "--"] + list(command)


def passed_count(output, needs):
    """How many tests the runner's last summary says passed."""
    if needs == "rust":
        return sum(int(n) for n in re.findall(r"^test result: ok\. (\d+) passed", output, re.M))
    if needs == "python":
        ran = re.findall(r"^Ran (\d+) tests? in ", output, re.M)
        ok = re.findall(r"^OK(?: \(.*?skipped=(\d+).*\))?\s*$", output, re.M)
        return int(ran[-1]) - int(ok[-1] or 0) if ran and ok else 0
    found = re.findall(r"^(?:#|ℹ) pass (\d+)\s*$", output, re.M)
    return int(found[-1]) if found else 0


def toolchain():
    home = Path(os.environ.get("HOME", "/nonexistent"))
    cargo = Path(os.environ.get("CARGO_HOME") or home / ".cargo")
    rustup = Path(os.environ.get("RUSTUP_HOME") or home / ".rustup")
    if not cargo.is_dir() or not rustup.is_dir():
        raise EvalError("sandbox: no Rust toolchain for this case")
    return cargo, rustup


def judge(store, case, candidate, options):
    """Runs the case's command on the judged tree."""
    tree, refused = judged_tree(store, case, candidate)
    with tempfile.TemporaryDirectory(prefix="repo-eval-", dir=store.scratch) as scratch:
        work = Path(scratch) / "work"
        store.export(tree, work)
        node_modules, rust = None, None
        if case["needs"] == "node" and options.node_modules:
            node_modules = Path(options.node_modules).resolve()
            if not node_modules.is_dir():
                raise EvalError(f"sandbox: no node_modules at {options.node_modules}")
            (work / "node_modules").mkdir(exist_ok=True)
        if case["needs"] == "rust":
            target = Path(scratch) / "target"
            target.mkdir()
            rust = (*toolchain(), target)
        argv = sandbox_argv(work, case["command"], node_modules, rust)
        # A sandbox that cannot start is not a failed test.
        check = argv[:argv.index("--") + 1] + ["/usr/bin/true"]
        probe = run_bounded(check, 60)
        if probe["exit_code"] != 0:
            raise EvalError("sandbox: " + probe["output"].strip()[-500:])
        result = run_bounded(argv, case.get("timeout", options.test_timeout))
    result["passed_count"] = passed_count(result["output"], case["needs"])
    result["protected"] = refused
    result["passed"] = (result["exit_code"] == 0 and not result["timed_out"]
                        and result["passed_count"] >= case["min_passed"])
    return result


# --- modes ---------------------------------------------------------------------------------------

def prove(cases, store, options):
    bad = 0
    for case in cases:
        if case["needs"] == "rust" and not options.rust:
            print(f"UNPROVEN {case['id']}: needs a Rust build (--rust)")
            continue
        try:
            before = judge(store, case, store.tree(case["parent"]), options)
            after = judge(store, case, store.tree(case["fix"]), options)
        except EvalError as e:
            bad += 1
            print(f"ERROR {case['id']}: {e}")
            continue
        ok = after["passed"] and before["exit_code"] != 0 and not before["timed_out"]
        bad += not ok
        print(f"{'PROVEN' if ok else 'NOT PROVEN'} {case['id']}: parent exit {before['exit_code']}, "
              f"fix exit {after['exit_code']} with {after['passed_count']} passed "
              f"(needs {case['min_passed']}), {before['seconds'] + after['seconds']:.1f} s")
        if not ok and options.verbose:
            print("--- parent\n" + before["output"][-3000:] + "\n--- fix\n" + after["output"][-3000:])
    return 1 if bad else 0


def write_json(path, value):
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(json.dumps(value, indent=1) + "\n", encoding="utf-8")
    temporary.replace(path)


def slug(model):
    digest = hashlib.sha256(model.encode()).hexdigest()[:6]
    return re.sub(r"[^A-Za-z0-9._-]+", "-", model).strip(".-")[:60] + "-" + digest


def attempt_dir(out, case_id, model, rep):
    return Path(out) / "attempts" / case_id / slug(model) / str(rep)


def snapshot(store, parent, dest):
    """A repository with the parent's files and no history, so the fix cannot be read from it."""
    store.export(store.tree(parent), dest)
    git(["init", "--quiet"], cwd=dest)
    git(["add", "-A", "-f"], cwd=dest)
    git(["-c", "user.name=evaluator", "-c", "user.email=evaluator@localhost",
         "commit", "--quiet", "--no-verify", "-m", "Starting point"], cwd=dest)


def agent_round(store, case, model, rep, folder, options):
    """One attempt: the agent in a fresh repository, then the evaluator's test on what it left."""
    record = {"case": case["id"], "model": model, "rep": rep, "status": "unusable",
              "failures": ["interrupted"], "agent": None, "test": None}
    # A round run again keeps what the earlier try spent, which the totals still count.
    previous = read_json(folder / "attempt.json")
    if previous:
        earlier = previous.pop("earlier", [])
        record["earlier"] = earlier + [{k: previous.get(k) for k in ("failures", "agent")}]
    if folder.exists():
        shutil.rmtree(folder)
    folder.mkdir(parents=True)
    write_json(folder / "attempt.json", record)
    record["failures"] = []
    repo, temporary, output = folder / "repo", folder / "tmp", folder / "agent"
    started = time.monotonic()
    try:
        temporary.mkdir()
        output.mkdir()
        snapshot(store, case["parent"], repo)
        task = folder / "task.md"
        task.write_text(case["task"].strip() + "\n", encoding="utf-8")
        values = {"agent_bin": options.agent_bin, "repo": repo, "task": task, "model": model,
                  "out": output, "time_limit": options.time_limit,
                  "max_turns": options.max_turns, "max_price": options.max_price}
        template = shlex.split(options.agent) if options.agent else AGENT
        argv = [part.format(**values) for part in template]
        if options.prices and not options.agent:
            argv += ["--prices", options.prices]
        env = dict(os.environ, TMPDIR=str(temporary))
        try:
            ran = run_bounded(argv, options.time_limit + options.grace, env=env, cwd=repo)
        except OSError as e:
            raise EvalError(f"agent_not_started: {e.strerror}") from e
        (folder / "agent.log").write_text(ran["output"], encoding="utf-8")
        record["agent"] = {"exit_code": ran["exit_code"], "seconds": ran["seconds"]}
        report = output / "report.json"
        try:
            data = json.loads(report.read_text(encoding="utf-8"))
            record["agent"].update({k: data[k] for k in REPORT_KEYS if k in data})
        except (OSError, ValueError):
            if not options.agent and not ran["timed_out"]:
                raise EvalError("no_report") from None
        code = ran["exit_code"]
        if ran["timed_out"]:
            record["failures"].append("agent_timeout")
        elif code in (1, 2):
            # The headless run's "settings" and "model or network" exits: not the agent's work.
            raise EvalError(f"agent_exit_{code}")
        elif code < 0:
            raise EvalError("agent_crashed")
        elif code:
            record["failures"].append(f"agent_exit_{code}")
        trees = sorted(temporary.glob("cortex-code-*/tree"))
        if not options.agent and not trees:
            raise EvalError("no_worktree")
        candidate = store.candidate_tree(case["parent"], trees[0] if trees else repo)
        patch = store.diff(case["parent"], candidate)
        (folder / "diff.patch").write_bytes(patch)
        record["diff"] = {"file": "diff.patch", "bytes": len(patch),
                          "files": store.changed(case["parent"], candidate)}
        if not patch:
            record["failures"].append("no_changes")
        result = judge(store, case, candidate, options)
        (folder / "test.log").write_text(result.pop("output"), encoding="utf-8")
        record["test"] = result
        if result["protected"]:
            record["failures"].append("protected_changed")
        if result["timed_out"]:
            record["failures"].append("test_timeout")
        elif not result["passed"]:
            record["failures"].append("test_failed")
        record["status"] = "passed" if result["passed"] else "failed"
    except EvalError as e:
        record["failures"].append(str(e))
    record["seconds"] = round(time.monotonic() - started, 2)
    write_json(folder / "attempt.json", record)
    for leftover in (repo, temporary):
        shutil.rmtree(leftover, ignore_errors=True)
    return record


def read_json(path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def run(cases, store, options):
    out = Path(options.out).resolve()
    if out.is_relative_to(Path(options.repo).resolve()):
        raise EvalError("--out must be outside the checkout, so the agent is not inside it")
    if not options.model:
        raise EvalError("--run needs --model for each authorised model; there is no default")
    if options.reps < 1:
        raise EvalError("--reps must be at least 1")
    out.mkdir(parents=True, exist_ok=True)
    plan = {"cases_hash": cases_hash(cases), "cases": [c["id"] for c in cases],
            "models": list(dict.fromkeys(options.model)), "reps": options.reps,
            "limits": {"time": options.time_limit, "turns": options.max_turns,
                       "price": options.max_price},
            "agent": "custom" if options.agent else "cortex-desktop"}
    previous = read_json(out / "plan.json")
    if previous and previous != plan:
        raise EvalError(f"{out} holds a run with another plan; use a new --out")
    write_json(out / "plan.json", plan)
    for case in cases:
        for model in plan["models"]:
            for rep in range(1, options.reps + 1):
                folder = attempt_dir(out, case["id"], model, rep)
                done = read_json(folder / "attempt.json")
                # A round with a record is not run again, so a resumed run spends nothing twice.
                if done and not (options.retry and done["status"] == "unusable"):
                    continue
                record = agent_round(store, case, model, rep, folder, options)
                print(f"{record['status']:8} {case['id']} {model} #{rep} "
                      f"{' '.join(record['failures'])}", flush=True)
    return report(options)


def summary(out):
    """Every round of the plan, run or not, and the totals per model."""
    out = Path(out)
    plan = read_json(out / "plan.json")
    if not plan:
        raise EvalError(f"{out}: no plan.json")
    rows = []
    totals = {m: collections.Counter() for m in plan["models"]}
    for case in plan["cases"]:
        for model in plan["models"]:
            for rep in range(1, plan["reps"] + 1):
                record = read_json(attempt_dir(out, case, model, rep) / "attempt.json") or {
                    "case": case, "model": model, "rep": rep, "status": "missing", "failures": []}
                rows.append(record)
                total = totals[model]
                total[record["status"]] += 1
                for tried in record.get("earlier", []) + [record]:
                    agent = tried.get("agent") or {}
                    for key in ("cost", "priced_cost", "seconds", "input_tokens",
                                "cached_tokens", "output_tokens"):
                        total[key] += agent.get(key) or 0
    incomplete = [r for r in rows if r["status"] in ("missing", "unusable")]
    return {"plan": plan, "attempts": rows, "totals": totals,
            "incomplete": [{k: r[k] for k in ("case", "model", "rep", "status", "failures")}
                           for r in incomplete]}


def report(options):
    result = summary(options.out)
    write_json(Path(options.out) / "summary.json", result)
    print("| Case | Model | Rep | Status | Agent exit | Test exit | USD | Seconds | Failures |")
    print("|---|---|---|---|---|---|---|---|---|")
    for r in result["attempts"]:
        agent, test = r.get("agent") or {}, r.get("test") or {}
        cost = agent.get("priced_cost")
        cost = agent.get("cost") if cost is None else cost
        cells = [r["case"], r["model"], r["rep"], r["status"], agent.get("exit_code"),
                 test.get("exit_code"), None if cost is None else f"{cost:.4f}",
                 agent.get("seconds"), ", ".join(r["failures"])]
        print("| " + " | ".join("-" if c in (None, "") else str(c) for c in cells) + " |")
    print()
    for model, t in result["totals"].items():
        print(f"{model}: {t['passed']} passed, {t['failed']} failed, {t['unusable']} unusable, "
              f"{t['missing']} missing; USD {t['cost']:.4f} reported, {t['priced_cost']:.4f} at "
              f"--prices; tokens in {t['input_tokens']} (cached {t['cached_tokens']}) "
              f"out {t['output_tokens']}; {t['seconds']:.0f} s")
    if result["incomplete"]:
        print(f"INCOMPLETE: {len(result['incomplete'])} of {len(result['attempts'])} rounds are "
              "missing or unusable; do not compare these totals.")
        return 1
    return 0


def parser():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    mode = ap.add_mutually_exclusive_group(required=True)
    mode.add_argument("--list", action="store_true")
    mode.add_argument("--prove", action="store_true")
    mode.add_argument("--test", metavar="CASE")
    mode.add_argument("--run", action="store_true")
    mode.add_argument("--report", action="store_true")
    ap.add_argument("--cases", default=HERE / "repo-cases.json")
    ap.add_argument("--repo", default=ROOT)
    ap.add_argument("--case", action="append", help="only these cases (--prove, --run)")
    ap.add_argument("--tree", help="the changed checkout --test judges")
    ap.add_argument("--node-modules", help="default: the checkout's")
    ap.add_argument("--test-timeout", type=int, default=600)
    ap.add_argument("--rust", action="store_true", help="--prove builds the Rust cases too")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--model", action="append", help="an authorised model, once per model")
    ap.add_argument("--reps", type=int, default=2)
    ap.add_argument("--retry", action="store_true", help="run the unusable rounds again")
    ap.add_argument("--agent-bin", default="cortex-desktop")
    ap.add_argument("--agent", help="another agent's command line, with {repo} {task} {model} "
                                    "{out}; it edits {repo}")
    ap.add_argument("--time-limit", type=int, default=900)
    ap.add_argument("--grace", type=int, default=120, help=argparse.SUPPRESS)
    ap.add_argument("--max-turns", type=int, default=40)
    ap.add_argument("--max-price", type=float, default=0.5, help="US dollars per attempt")
    ap.add_argument("--prices", help="in,cached,out USD per million, for priced_cost")
    return ap


def main(argv=None):
    options = parser().parse_args(argv)
    # The agent runs inside its own repository, so a relative path to it must be made whole.
    if os.sep in options.agent_bin:
        options.agent_bin = str(Path(options.agent_bin).resolve())
    if options.node_modules is None:
        options.node_modules = Path(options.repo) / "node_modules"
    try:
        if options.report:
            if not options.out:
                raise EvalError("--report needs --out")
            return report(options)
        cases = load_cases(options.cases)
        if options.list:
            for c in cases:
                print(f"{c['id']:32} {c['needs']:7} {c.get('category', '')}")
            return 0
        with tempfile.TemporaryDirectory(prefix="repo-eval-") as scratch:
            store = Store(options.repo, scratch)
            if options.prove:
                return prove(pick(cases, options.case), store, options)
            if options.run:
                if not options.out:
                    raise EvalError("--run needs --out")
                return run(pick(cases, options.case), store, options)
            if not options.tree:
                raise EvalError("--test needs --tree")
            case = pick(cases, [options.test])[0]
            result = judge(store, case, store.candidate_tree(case["parent"], options.tree), options)
            print(result.pop("output"))
            print(json.dumps(result))
            return 0 if result["passed"] else 1
    except EvalError as e:
        print(f"repo_eval: {e}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
