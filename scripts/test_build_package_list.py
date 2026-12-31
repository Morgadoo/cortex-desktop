import importlib.util
import json
import pathlib
import unittest

here = pathlib.Path(__file__).resolve()
spec = importlib.util.spec_from_file_location("build_package_list", here.with_name("build-package-list.py"))
lists = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lists)
FIXTURES = here.parent.parent / "src-tauri/crates/cortex-packages/tests/fixtures"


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
        self.assertEqual(lists.build(self.records.items()), sample)

    def test_the_order_of_the_records_changes_nothing(self):
        forwards = lists.build(self.records.items())
        backwards = lists.build([(e, r[::-1]) for e, r in reversed(self.records.items())])
        self.assertEqual(lists.compressed(forwards), lists.compressed(backwards))

    def test_without_vulnerabilities_only_malicious_code_is_left(self):
        text = lists.build(self.records.items(), vulnerabilities=False)
        self.assertEqual(text.splitlines()[1:], ["nevil-pad\tM|MAL-2026-1|*", "nleft\tM|MAL-2026-2|=1.3.1 =1.3.2"])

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
        (FIXTURES / "package-list.txt").write_text(lists.build(records.items()), encoding="utf-8")
    else:
        unittest.main()
