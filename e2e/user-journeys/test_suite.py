"""The suite's own bookkeeping, with no app: `python3 -B -m unittest discover -s e2e/user-journeys`."""
import contextlib
import io
import json
import pathlib
import re
import tempfile
import unittest

import suite

HEADLESS = pathlib.Path(__file__).resolve().parents[2] / "src-tauri/src/chat/cli/headless_code.rs"


class SuiteTest(unittest.TestCase):
    def test_a_report_has_the_fields_of_the_headless_run(self):
        body = HEADLESS.read_text(encoding="utf-8").split("pub struct Report {", 1)[1].split("\n}", 1)[0]
        self.assertEqual(tuple(re.findall(r"^\s*pub (\w+):", body, re.M)), suite.FIELDS)

    def test_there_are_sixteen_cases(self):
        names = [n for part in suite.CASES.values() for n in part]
        self.assertEqual((len(names), len(set(names))), (16, 16))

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
