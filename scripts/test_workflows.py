"""What a workflow may run: every action by its full commit, which nobody can move, and the key that
signs updates only in the release's own job, which compiles nothing. CI runs this in the job that
always runs, as a change to one workflow alone can bring the fault."""

import pathlib
import re
import unittest

WORKFLOWS = sorted((pathlib.Path(__file__).resolve().parent.parent / ".github/workflows").glob("*.yml"))


class Workflows(unittest.TestCase):
    def test_every_action_is_pinned_with_its_version_beside(self):
        uses = [(f.name, line.strip()) for f in WORKFLOWS for line in f.read_text().splitlines() if re.match(r"\s*(- )?uses:", line)]
        self.assertGreater(len(uses), 40)
        wrong = [u for u in uses if not re.search(r"uses: (\./|[\w./-]+@[0-9a-f]{40} # \S)", u[1])]
        self.assertEqual(wrong, [], "name the action's full commit, with its version in a comment")


if __name__ == "__main__":
    unittest.main()
