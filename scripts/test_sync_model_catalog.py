import importlib.util
import json
import pathlib
import unittest

path = pathlib.Path(__file__).with_name("sync-model-catalog.py")
spec = importlib.util.spec_from_file_location("sync_model_catalog", path)
sync = importlib.util.module_from_spec(spec)
spec.loader.exec_module(sync)


class SyncModelCatalog(unittest.TestCase):
    def test_a_newer_version_takes_the_call_facts_of_the_one_before(self):
        listed = {
            "claude-opus-5": {"rig": {"sampling": "old"}},
            "claude-opus-5-5": {"rig": {"adaptive_thinking": True, "pinned": ["name"]}},
            "claude-opus-4-8": {"rig": {"prefill": True}},
        }
        self.assertEqual(sync.facts("claude-opus-5-6", listed), {"adaptive_thinking": True})
        for unknown in ("claude-opus-6", "claude-tiny-5-6", "house-model"):
            self.assertIsNone(sync.facts(unknown, listed))

    def test_the_file_is_json_with_one_model_a_line(self):
        fetched = {p: {"models": {}} for p in sync.PROVIDERS}
        fetched["zai"]["models"] = {"b-2": {"id": "b-2", "name": "B"}, "a-1": {"name": "A"}}
        text = sync.written(sync.build(fetched, {}))
        self.assertEqual(json.loads(text)["zai"]["models"], {"a-1": {"name": "A"}, "b-2": {"name": "B"}})
        self.assertIn('  "a-1": {"name":"A"},\n  "b-2": {"name":"B"}\n', text)


if __name__ == "__main__":
    unittest.main()
