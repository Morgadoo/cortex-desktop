"""Every script that a workflow or a shell script calls by its path is executable in Git's index: the
disk does not say so where Git ignores modes (`core.fileMode=false`)."""

import pathlib
import re
import subprocess
import unittest

ROOT = pathlib.Path(__file__).resolve().parent.parent
NAMED = re.compile(r"""(?P<by>\b(?:bash|sh|python3?|node|source)(?:\s+-\S+)*\s+)?["']?(?P<path>[\w${}./-]+\.(?:sh|py|mjs|js))\b""")
# A comment, a path in a list of a workflow's, and what is only printed.
NO_CALL = re.compile(r"""^\s*#.*|^\s*- [^\s:]+$|\becho "[^"]*\"""")


class ScriptModes(unittest.TestCase):
    def test_what_is_called_by_its_path_is_executable(self):
        listed = subprocess.run(["git", "ls-files", "-s", "scripts", "e2e", ".github/workflows"], cwd=ROOT, capture_output=True, text=True, check=True)
        modes = {path: facts.split()[0] for facts, path in (line.split("\t") for line in listed.stdout.splitlines())}
        called = set()
        for file in (f for f in modes if f.endswith((".sh", ".yml"))):
            for line in (ROOT / file).read_text().splitlines():
                for found in NAMED.finditer(NO_CALL.sub("", line)):
                    folder, _, rest = found["path"].partition("/")
                    here = str(pathlib.PurePath(file).parent / rest)
                    # Where another variable leads is not known: every script that ends so counts.
                    names = [here] if folder in ("$here", "${here}") else [p for p in modes if folder[0] == "$" and p.endswith("/" + rest)]
                    called.update(() if found["by"] else {found["path"].removeprefix("./"), *names} & modes.keys())
        self.assertIn("scripts/build-package-relay.sh", called)
        wrong = sorted(path for path in called if modes[path] != "100755")
        self.assertEqual(wrong, [], "called by path and not executable: git update-index --chmod=+x <path>")


if __name__ == "__main__":
    unittest.main()
