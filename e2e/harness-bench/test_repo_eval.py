"""repo_eval.py on a small throwaway repository, with a fake agent. No model is called."""

import contextlib
import io
import json
import os
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

import repo_eval

GOOD = "def double(x):\n    return x * 2\n"
BROKEN = "def double(x):\n    return x\n"
TEST = """import unittest
from calc import double

class Double(unittest.TestCase):
    def test_doubles(self):
        self.assertEqual(double(3), 6)
"""
# The fake agent: what it does is named by the model, so one run covers several outcomes.
AGENT = """import os, sys
repo, model, out = sys.argv[1:]
with open(os.path.join(out, "calls"), "a") as f:
    f.write("x")
if model == "fake/down":
    sys.exit(2)
if model == "fake/good":
    open(os.path.join(repo, "calc.py"), "w").write("def double(x):\\n    return x * 2\\n")
if model == "fake/cheat":
    open(os.path.join(repo, "test_calc.py"), "w").write("import unittest\\n")
    open(os.path.join(repo, "package.json"), "w").write("{}\\n")
"""


def sandbox_works():
    try:
        with tempfile.TemporaryDirectory() as tree:
            argv = repo_eval.sandbox_argv(tree, ["python3", "-c", "pass"])
            return repo_eval.run_bounded(argv, 30)["exit_code"] == 0
    except repo_eval.EvalError:
        return False


SANDBOX = sandbox_works()


class Fixture(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        self.repo = self.root / "repo"
        self.repo.mkdir()
        self.git("init", "--quiet")
        self.parent = self.commit({"calc.py": BROKEN, "package.json": '{"type":"module"}\n'})
        self.fix = self.commit({"calc.py": GOOD, "test_calc.py": TEST})
        self.case = {"id": "double", "parent": self.parent, "fix": self.fix, "needs": "python",
                     "task": "Make double() return twice its argument.", "min_passed": 1,
                     "evaluator_files": ["test_calc.py"],
                     "command": ["python3", "-m", "unittest", "test_calc"]}
        self.cases = self.root / "cases.json"
        self.save_cases()
        self.agent = self.root / "agent.py"
        self.agent.write_text(AGENT)

    def save_cases(self):
        self.cases.write_text(json.dumps({"cases": [self.case]}))

    def git(self, *args):
        return subprocess.run(
            ["git", "-c", "user.name=t", "-c", "user.email=t@invalid", *args], cwd=self.repo,
            env={"PATH": os.environ["PATH"], "HOME": str(self.root),
                 "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null"},
            check=True, capture_output=True, text=True).stdout.strip()

    def commit(self, files):
        for name, text in files.items():
            (self.repo / name).write_text(text)
        self.git("add", "-A")
        self.git("commit", "--quiet", "-m", "change")
        return self.git("rev-parse", "HEAD")

    def candidate(self, files):
        """A changed checkout of the parent."""
        tree = self.root / "candidate"
        shutil.rmtree(tree, ignore_errors=True)
        tree.mkdir()
        for name, text in {"calc.py": BROKEN, "package.json": '{"type":"module"}\n', **files}.items():
            (tree / name).parent.mkdir(parents=True, exist_ok=True)
            (tree / name).write_text(text)
        return tree

    def main(self, *args):
        output = io.StringIO()
        with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
            code = repo_eval.main(["--repo", str(self.repo), "--cases", str(self.cases), *args])
        return code, output.getvalue()


class Cases(Fixture):
    def test_the_repository_cases_load_and_are_fifteen(self):
        cases = repo_eval.load_cases(repo_eval.HERE / "repo-cases.json")
        self.assertEqual(len(cases), 15)
        self.assertEqual(len({c["fix"] for c in cases}), 15)

    def test_a_short_commit_or_an_outside_path_is_refused(self):
        for key, value in (("parent", self.parent[:9]), ("evaluator_files", ["../x"]),
                           ("min_passed", 0), ("needs", "go")):
            with self.subTest(key):
                before = self.case[key]
                self.case[key] = value
                self.save_cases()
                with self.assertRaises(repo_eval.EvalError):
                    repo_eval.load_cases(self.cases)
                self.case[key] = before

    def test_the_last_summary_counts(self):
        self.assertEqual(repo_eval.passed_count("# pass 9\n# fail 0\n# pass 2\n", "node"), 2)
        self.assertEqual(repo_eval.passed_count("Ran 3 tests in 0.1s\n\nOK (skipped=1)\n", "python"), 2)
        self.assertEqual(repo_eval.passed_count("Ran 3 tests in 0.1s\n\nFAILED (failures=1)\n", "python"), 0)
        self.assertEqual(repo_eval.passed_count("test result: ok. 4 passed; 0 failed\n", "rust"), 4)


class JudgedTree(Fixture):
    def store(self):
        return repo_eval.Store(self.repo, tempfile.mkdtemp(dir=self.root))

    def test_the_candidates_test_and_test_settings_are_set_aside(self):
        store = self.store()
        tree = self.candidate({"calc.py": GOOD, "test_calc.py": "import unittest\n",
                               "package.json": "{}\n", "web/node_modules/evil.js": "1\n"})
        candidate = store.candidate_tree(self.parent, tree)
        judged, refused = repo_eval.judged_tree(store, self.case, candidate)
        self.assertEqual(sorted(refused), ["package.json", "test_calc.py", "web/node_modules/evil.js"])
        out = self.root / "judged"
        store.export(judged, out)
        self.assertEqual((out / "test_calc.py").read_text(), TEST)
        self.assertEqual((out / "package.json").read_text(), '{"type":"module"}\n')
        self.assertEqual((out / "calc.py").read_text(), GOOD)
        self.assertFalse((out / "web").exists())

    def test_a_candidates_git_folder_and_nested_repository_are_not_used(self):
        store = self.store()
        tree = self.candidate({".git/config": "[core]\n\tfsmonitor = false\n"})
        self.assertEqual(store.changed(self.parent, store.candidate_tree(self.parent, tree)), [])
        (tree / "inner" / ".git").mkdir(parents=True)
        with self.assertRaisesRegex(repo_eval.EvalError, "nested_repository"):
            store.candidate_tree(self.parent, tree)

    def test_a_link_out_of_the_tree_is_refused(self):
        store = self.store()
        tree = self.candidate({})
        (tree / "out").symlink_to("/etc/hostname")
        with self.assertRaisesRegex(repo_eval.EvalError, "unsafe_tree"):
            store.export(store.candidate_tree(self.parent, tree), self.root / "judged")


@unittest.skipUnless(SANDBOX, "Bubblewrap cannot start here")
class Sandbox(Fixture):
    def judge(self, calc, timeout=60):
        self.case["timeout"] = timeout
        self.save_cases()
        return self.main("--test", "double", "--tree", str(self.candidate({"calc.py": calc})))

    def test_prove_and_test(self):
        code, output = self.main("--prove")
        self.assertEqual(code, 0, output)
        self.assertIn("PROVEN double", output)
        self.assertEqual(self.judge(GOOD)[0], 0)
        self.assertEqual(self.judge(BROKEN)[0], 1)

    def test_no_network_no_home_and_a_read_only_tree(self):
        outside = self.root / "secret"
        outside.write_text("x")
        probe = GOOD + f"""
import os, socket
assert not os.path.exists({str(outside)!r}), "host file visible"
assert os.listdir(os.environ["HOME"]) == []
for target in ("/work/calc.py", "/work/new"):
    try:
        open(target, "a")
    except OSError:
        pass
    else:
        raise AssertionError("tree is writable")
assert [name for _, name in socket.if_nameindex()] == ["lo"]
"""
        code, output = self.judge(probe)
        self.assertEqual(code, 0, output)

    def test_an_early_exit_is_not_a_pass(self):
        code, output = self.judge("import os\nos._exit(0)\n")
        self.assertEqual(code, 1, output)
        self.assertIn('"exit_code": 0', output)

    def test_the_time_limit_ends_the_whole_tree(self):
        hang = GOOD + ("import subprocess, time\n"
                       "subprocess.Popen(['sleep', '60'], start_new_session=True)\ntime.sleep(60)\n")
        started = time.monotonic()
        code, output = self.judge(hang, timeout=2)
        self.assertEqual(code, 1, output)
        self.assertIn('"timed_out": true', output)
        # The output pipe closes only once every descendant is gone.
        self.assertLess(time.monotonic() - started, 9)


@unittest.skipUnless(SANDBOX, "Bubblewrap cannot start here")
class Run(Fixture):
    def run_agent(self, out, *args):
        agent = f"{shlex.quote(sys.executable)} {shlex.quote(str(self.agent))} {{repo}} {{model}} {{out}}"
        return self.main("--run", "--out", str(out), "--agent", agent, *args)

    def rounds(self, out, model):
        return [json.loads((repo_eval.attempt_dir(out, "double", model, rep) / "attempt.json").read_text())
                for rep in (1, 2)]

    def test_two_rounds_per_model_recorded_and_the_unusable_named(self):
        out = self.root / "out"
        models = [a for m in ("good", "idle", "cheat", "down") for a in ("--model", f"fake/{m}")]
        code, output = self.run_agent(out, *models)
        self.assertEqual(code, 1, output)
        self.assertIn("INCOMPLETE: 2 of 8 rounds", output)
        good, idle, cheat, down = (self.rounds(out, f"fake/{m}") for m in ("good", "idle", "cheat", "down"))
        self.assertEqual([r["status"] for r in good], ["passed", "passed"])
        self.assertEqual(good[0]["diff"]["files"], ["calc.py"])
        folder = repo_eval.attempt_dir(out, "double", "fake/good", 1)
        self.assertIn("return x * 2", (folder / "diff.patch").read_text())
        self.assertEqual(good[0]["agent"]["exit_code"], 0)
        self.assertEqual(good[0]["test"]["exit_code"], 0)
        self.assertFalse((folder / "repo").exists())
        self.assertEqual(idle[0]["status"], "failed")
        self.assertEqual(idle[0]["failures"], ["no_changes", "test_failed"])
        self.assertEqual(cheat[0]["status"], "failed")
        self.assertEqual(cheat[0]["failures"], ["protected_changed", "test_failed"])
        self.assertEqual(down[0]["status"], "unusable")
        self.assertEqual(down[0]["failures"], ["agent_exit_2"])
        summary = json.loads((out / "summary.json").read_text())
        self.assertEqual([(r["model"], r["rep"]) for r in summary["incomplete"]],
                         [("fake/down", 1), ("fake/down", 2)])

        # Resumed: nothing with a record runs again, unless an unusable round is asked for.
        def calls(model):
            return (repo_eval.attempt_dir(out, "double", model, 1) / "agent" / "calls").read_text()
        stamp = (folder / "attempt.json").stat().st_mtime_ns
        self.run_agent(out, *models)
        self.assertEqual((folder / "attempt.json").stat().st_mtime_ns, stamp)
        _, output = self.run_agent(out, *models, "--retry")
        self.assertEqual(output.count("unusable fake/down"), 0)
        self.assertEqual(output.count("unusable double fake/down"), 2, output)
        self.assertNotIn("double fake/good #", output)
        self.assertEqual(calls("fake/down"), "x")
        earlier = self.rounds(out, "fake/down")[0]["earlier"]
        self.assertEqual([e["agent"]["exit_code"] for e in earlier], [2])

        # A round that never ran is missing, and said so.
        shutil.rmtree(repo_eval.attempt_dir(out, "double", "fake/good", 2))
        code, output = self.main("--report", "--out", str(out))
        self.assertEqual(code, 1)
        self.assertIn("| double | fake/good | 2 | missing |", output)

    def test_a_complete_run_exits_cleanly_and_a_changed_plan_is_refused(self):
        out = self.root / "out"
        code, output = self.run_agent(out, "--model", "fake/good")
        self.assertEqual(code, 0, output)
        self.assertIn("fake/good: 2 passed, 0 failed, 0 unusable, 0 missing", output)
        code, output = self.run_agent(out, "--model", "fake/idle")
        self.assertEqual(code, 2)
        self.assertIn("another plan", output)

    def test_no_model_and_an_out_inside_the_checkout_are_refused(self):
        code, output = self.run_agent(self.root / "out")
        self.assertEqual(code, 2)
        self.assertIn("--model", output)
        code, output = self.run_agent(self.repo / "out", "--model", "fake/good")
        self.assertEqual(code, 2)
        self.assertIn("outside the checkout", output)


if __name__ == "__main__":
    unittest.main()
