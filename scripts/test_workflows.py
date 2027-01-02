"""What a workflow may run: every action by its full commit, which nobody can move, and the key that
signs updates only in the release's own job, which compiles nothing. CI runs this in the job that
always runs, as a change to one workflow alone can bring the fault."""

import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import textwrap
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
WORKFLOWS = sorted((ROOT / ".github/workflows").glob("*.yml"))
CI = (ROOT / ".github/workflows/ci.yml").read_text()
JOBS = re.findall(r"^  ([\w-]+):$", CI.split("\njobs:\n")[1], re.M)


def sorted_files(*changed):
    """What CI's own step says of a pull request that changes these files."""
    script = textwrap.dedent(re.search(r"id: sort\n.*?run: \|\n(.*?)\n\n  \w", CI, re.S)[1])
    with tempfile.TemporaryDirectory() as folder:
        out = pathlib.Path(folder, "out")
        env = {"PATH": os.environ["PATH"], "HOME": folder, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
               "GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t"}
        git = lambda *args: subprocess.run(["git", *args], cwd=folder, env=env, check=True, capture_output=True, text=True).stdout.strip()
        git("init", "-q")
        git("commit", "-qm", "base", "--allow-empty")
        base = git("rev-parse", "HEAD")
        for name in changed:
            path = pathlib.Path(folder, name)
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("x")
            git("add", name)
        git("commit", "-qm", "change")
        env |= {"EVENT": "pull_request", "BASE": base, "HEAD": git("rev-parse", "HEAD"), "GITHUB_OUTPUT": str(out)}
        subprocess.run(["bash", "-e", "-c", script], cwd=folder, env=env, check=True, capture_output=True)
        return dict(line.split("=") for line in out.read_text().split())


def verdict(outputs, **results):
    """Whether "All checks" is green when the jobs asked for pass, but for `results`."""
    needs = {job: {"result": "success" if outputs.get(job) == "true" else "skipped", "outputs": {}} for job in JOBS if job != "all-checks"}
    needs["changes"] = {"result": "success", "outputs": outputs}
    for job, result in results.items():
        needs[job]["result"] = result
    return subprocess.run([sys.executable, "-B", ROOT / "scripts/all-checks.py"], env={**os.environ, "NEEDS": json.dumps(needs)}, capture_output=True).returncode == 0


class Workflows(unittest.TestCase):
    def test_every_action_is_pinned_with_its_version_beside(self):
        uses = [(f.name, line.strip()) for f in WORKFLOWS for line in f.read_text().splitlines() if re.match(r"\s*(- )?uses:", line)]
        self.assertGreater(len(uses), 40)
        wrong = [u for u in uses if not re.search(r"uses: (\./|[\w./-]+@[0-9a-f]{40} # \S)", u[1])]
        self.assertEqual(wrong, [], "name the action's full commit, with its version in a comment")

    def test_the_signing_key_is_only_in_the_job_that_waits_for_a_person(self):
        holders = []
        for f in WORKFLOWS:
            for name, job in re.findall(r"^  ([\w-]+):\n((?:    .*\n|\n|  #.*\n)+)", f.read_text().split("\njobs:\n")[1] + "\n", re.M):
                if "secrets.TAURI_SIGNING" in job or "secrets: inherit" in job:
                    holders.append((f.name, name))
                    self.assertIn("\n    environment: release\n", "\n" + job)
                    self.assertNotRegex(job, r"cargo |tauri build|npm run|contents: write")
        self.assertEqual(holders, [("release.yml", "sign")])

    def test_a_candidate_checks_the_downloads_that_a_release_checks(self):
        checked = {}
        for name in ("release.yml", "smoke.yml"):
            before = (ROOT / ".github/workflows" / name).read_text().split("npx tauri build")[0]
            checked[name] = re.findall(r"^ .*?(scripts/fetch-[\w-]+\.(?:sh|mjs))", before, re.M)
            self.assertNotIn("rust-cache@", before, f"{name}: a saved build can hold what nothing checked")
        self.assertIn("scripts/fetch-sherpa-libs.sh", checked["release.yml"])
        self.assertEqual(checked["smoke.yml"], checked["release.yml"])

    def test_all_checks_waits_for_every_job_and_always_runs(self):
        job = CI.split("\n  all-checks:\n")[1]
        self.assertEqual(re.search(r"needs: \[(.*)\]", job)[1].split(", "), [j for j in JOBS if j != "all-checks"])
        self.assertIn("\n    if: always()\n", job)

    def test_documentation_alone_is_green_with_its_jobs_skipped(self):
        outputs = sorted_files("docs/network.md", "openspec/changes/x/design.md")
        self.assertEqual(set(outputs.values()), {"false"})
        self.assertTrue(verdict(outputs))

    def test_a_job_that_failed_was_cancelled_or_never_ran_is_red(self):
        outputs = sorted_files("src-tauri/src/app.rs")
        self.assertEqual((outputs["rust"], outputs["e2e"], outputs["webview"]), ("true", "true", "false"))
        self.assertTrue(verdict(outputs))
        for result in ("failure", "cancelled", "skipped"):
            self.assertFalse(verdict(outputs, rust=result), result)
        self.assertFalse(verdict(outputs, platforms="failure"))

    def test_a_change_of_libraries_looks_for_their_licences(self):
        job = CI.split("\n  webview:\n")[1].split("\n  rust:\n")[0]
        self.assertIn("node scripts/third-party-licences.mjs", job)
        for name in ("src-tauri/Cargo.lock", "package-lock.json", "src-tauri/crates/cortex-sandbox/wasm/js-runtime/Cargo.lock", "scripts/licences/list.json"):
            outputs = sorted_files(name)
            self.assertEqual(outputs["webview"], "true", name)
            self.assertFalse(verdict(outputs, webview="failure"))

    def test_nothing_is_green_when_the_files_were_not_sorted(self):
        for result in ("failure", "cancelled"):
            self.assertFalse(verdict({}, changes=result), result)


if __name__ == "__main__":
    unittest.main()
