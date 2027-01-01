import contextlib
import importlib.util
import io
import json
import pathlib
import re
import tempfile
import unittest
import unittest.mock

here = pathlib.Path(__file__).resolve()
spec = importlib.util.spec_from_file_location("build_package_list", here.with_name("build-package-list.py"))
lists = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lists)
FIXTURES = here.parent.parent / "src-tauri/crates/cortex-packages/tests/fixtures"


def used():
    return lists.attacks((FIXTURES / "attacks.json").read_text(encoding="utf-8"), least=1)


def ranges(ecosystem, *events):
    entry = {"ranges": [{"type": "ECOSYSTEM", "events": [dict([e]) for e in events]}]}
    return sorted(lists.versions(ecosystem, entry))


class BuildPackageList(unittest.TestCase):
    def setUp(self):
        self.records = json.loads((FIXTURES / "osv-records.json").read_text(encoding="utf-8"))

    def test_the_sample_the_app_reads_is_what_this_script_writes(self):
        """The crate's tests compare packages with this sample. To write it again, after a
        change to the format: python3 scripts/test_build_package_list.py --write"""
        sample = (FIXTURES / "package-list.txt").read_text(encoding="utf-8")
        self.assertEqual(lists.build(self.records.items(), used=used()), sample)

    def test_the_order_of_the_records_changes_nothing(self):
        forwards = lists.build(self.records.items())
        backwards = lists.build([(e, r[::-1]) for e, r in reversed(self.records.items())])
        self.assertEqual(lists.compressed(forwards), lists.compressed(backwards))

    def test_without_vulnerabilities_only_malicious_code_is_left(self):
        text = lists.build(self.records.items(), vulnerabilities=False)
        self.assertEqual(text.splitlines()[1:], ["nevil-pad\tM|MAL-2026-1|*", "nleft\tM|MAL-2026-2|=1.3.1 =1.3.2"])

    def test_what_is_used_in_attacks_is_marked_with_who_lists_it(self):
        self.assertEqual(used(), {"CVE-2026-1001": "c", "CVE-2026-2002": "ec", "CVE-2026-9999": "e"})
        text = lists.build(self.records.items(), used=used())
        self.assertTrue(text.split("\n", 1)[0].endswith("\tattacks"))
        self.assertIn("\tVm!c|GHSA-aaaa-aaaa-aaaa|", text)
        self.assertIn("\tVh!ec|GHSA-dddd-dddd-dddd|", text)
        self.assertIn("\tVc|GHSA-bbbb-bbbb-bbbb|", text)

    def test_without_the_file_the_list_is_the_same_but_for_the_marks_and_says_so(self):
        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stderr(io.StringIO()) as said:
            folder = pathlib.Path(folder)
            for bad in (None, "<html>", "{}", "[]", '[{"cveId": 1}]', '[{"cveId": "CVE-2026-1001", "sources": ["cisa_kev"]}]'):
                if bad is not None:
                    (folder / "attacks.json").write_text(bad)
                self.assertIsNone(lists.kept_attacks(folder), bad)
        self.assertEqual(said.getvalue().count("no marks of what is used in attacks"), 6)
        without = lists.build(self.records.items())
        self.assertTrue(without.split("\n", 1)[0].endswith("\tno-attacks"))
        marked = lists.build(self.records.items(), used=used())
        self.assertEqual(without.split("\n")[1:], re.sub(r"!e?c?\|", "|", marked).split("\n")[1:])

    def test_a_fetch_that_fails_leaves_no_old_file(self):
        def fails(*_, **__):
            raise OSError("no network")

        with tempfile.TemporaryDirectory() as folder, contextlib.redirect_stderr(io.StringIO()) as said:
            old = pathlib.Path(folder) / "attacks.json"
            old.write_text("[]")
            with unittest.mock.patch.object(lists.urllib.request, "urlopen", fails):
                lists.download_attacks(old.parent)
            self.assertFalse(old.exists())
        self.assertIn("could not be fetched", said.getvalue())

    def test_events_are_taken_in_the_order_of_their_versions(self):
        zero = ("introduced", "0")
        self.assertEqual(ranges("npm", zero), ["*"])
        self.assertEqual(ranges("npm", ("fixed", "1.10.0"), ("introduced", "1.9.0")), [">=1.9.0<1.10.0"])
        self.assertEqual(
            ranges("npm", zero, ("fixed", "1.0.0"), ("introduced", "2.0.0"), ("last_affected", "2.1.0")),
            ["<1.0.0", ">=2.0.0<=2.1.0"],
        )
        # The first end counts, and a version may end one range and begin the next.
        self.assertEqual(ranges("PyPI", zero, ("fixed", "1.0"), ("fixed", "2.0")), ["<1.0"])
        self.assertEqual(ranges("PyPI", zero, ("fixed", "1.0"), ("introduced", "1.0")), ["<1.0", ">=1.0"])
        self.assertEqual(ranges("npm", ("introduced", "1.0.0"), ("last_affected", "1.0.0")), [">=1.0.0<=1.0.0"])

    def test_what_is_not_understood_is_marked(self):
        self.assertEqual(ranges("npm", ("introduced", "0"), ("fixed", "soon")), ["?"])
        self.assertEqual(ranges("npm", ("introduced", "0"), ("limit", "1.0.0")), ["?"])
        self.assertEqual(lists.versions("npm", {"versions": ["1.0.0 or so"]}), {"?"})


if __name__ == "__main__":
    import sys

    if "--write" in sys.argv:
        records = json.loads((FIXTURES / "osv-records.json").read_text(encoding="utf-8"))
        (FIXTURES / "package-list.txt").write_text(lists.build(records.items(), used=used()), encoding="utf-8")
    else:
        unittest.main()
