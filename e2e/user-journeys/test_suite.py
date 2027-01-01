"""The suite's own bookkeeping, with no app: `python3 -B -m unittest discover -s e2e/user-journeys`."""
import contextlib
import io
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

import real_model
import suite

HEADLESS = pathlib.Path(__file__).resolve().parents[2] / "src-tauri/src/chat/cli/headless_code.rs"


SMOKE = pathlib.Path(__file__).resolve().parents[1] / "release-smoke/smoke.py"


class SmokeTest(unittest.TestCase):
    def test_it_starts_only_where_the_profile_and_the_keychain_are_throwaway_ones(self):
        def said(**given):
            env = {k: v for k, v in os.environ.items() if k != "CI" and not k.startswith("CORTEX_SMOKE_")}
            run = [sys.executable, "-B", str(SMOKE)]
            return subprocess.run(run, env={**env, **given}, capture_output=True, text=True).stderr

        home, keychain = {"CORTEX_SMOKE_THROWAWAY_HOME": "1"}, {"CORTEX_SMOKE_THROWAWAY_KEYCHAIN": "1"}
        self.assertIn("replaces Cortex's profile", said(**keychain))
        self.assertIn("saves a test key", said(**home))
        # Allowed to start, it asks for its arguments.
        for given in ({**home, **keychain}, {"CI": "true"}):
            self.assertIn("arguments are required", said(**given))


class SuiteTest(unittest.TestCase):
    def test_a_report_has_the_fields_of_the_headless_run(self):
        body = HEADLESS.read_text(encoding="utf-8").split("pub struct Report {", 1)[1].split("\n}", 1)[0]
        self.assertEqual(tuple(re.findall(r"^\s*pub (\w+):", body, re.M)), suite.FIELDS)

    def test_there_are_nineteen_cases(self):
        names = [n for part in suite.CASES.values() for n in part]
        self.assertEqual((len(names), len(set(names))), (19, 19))

    def test_the_runs_on_a_real_model_are_counted_case_by_case(self):
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder)
            first, second, *_ = suite.REAL["real"]
            for n, failure in enumerate(["", "expected a; found b", ""], 1):
                suite.write_report(out / f"run-{n}", first, 2.0, failure)
            suite.write_report(out / "run-1", second, 1.0)
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                self.assertEqual(suite.tally(out, ["run-1", "run-2", "run-3"]), 1)
            self.assertIn(f"| {first} | 2 of 3 | 2.0, 2.0, 2.0 |", said.getvalue())
            self.assertIn(f"| {second} | 1 of 3 | 1.0, -, - |", said.getvalue())
            self.assertIn(f"FAIL run-2 {first}: expected a; found b", said.getvalue())
            self.assertIn(f"3 of {3 * len(suite.REAL['real'])} passed", said.getvalue())

    def test_a_badly_written_tool_call_is_told_from_a_good_one(self):
        tool = {"function": {"name": "add_todo", "parameters": {
            "type": "object", "required": ["title"], "properties": {"title": {"type": "string"}, "minutes": {"type": "integer"}}}}}
        wrong = lambda name, arguments: real_model.faults(  # noqa: E731
            [{"body": {"tools": [tool]}, "reply": {"calls": [{"name": name, "arguments": arguments}]}}])[0]["wrong"]
        self.assertEqual(wrong("add_todo", '{"title": "Ring", "minutes": 5}'), [])
        self.assertEqual(wrong("add_todo", '{"minutes": "5"}'), ["missing title", "minutes is not integer"])
        self.assertEqual(wrong("add_todo", '{"title": "Ring"'), ["arguments are not an object"])
        self.assertEqual(wrong("todo", '{"when": 1}'), ["not offered"])
        self.assertEqual(wrong("add_todo", '{"title": "Ring", "when": "now"}'), ["unknown when"])

    def test_a_failed_or_missing_case_fails_the_run_and_says_why(self):
        with tempfile.TemporaryDirectory() as folder:
            out = pathlib.Path(folder)
            first, second, *_ = suite.CASES["hands"]
            suite.write_report(out / "hands", first, 1.0)
            suite.write_report(out / "hands", second, 1.0, "expected a; found b; evidence: there/")
            said = io.StringIO()
            with contextlib.redirect_stdout(said):
                self.assertEqual(suite.summary(out, ["hands"]), 1)
            self.assertIn("expected a; found b", said.getvalue())
            self.assertIn("expected a report; found none", said.getvalue())
            self.assertIn(f"1 of {len(suite.CASES['hands'])} cases passed", said.getvalue())
            report = json.loads((out / "hands/report" / second / "report.json").read_text(encoding="utf-8"))
            self.assertEqual((report["ending"], report["exit_code"]), ("unverified", 4))


if __name__ == "__main__":
    unittest.main()
