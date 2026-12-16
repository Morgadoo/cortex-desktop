"""Tests for ptpt_test.py against a fake OpenAI-compatible endpoint on 127.0.0.1.

    python3 -m unittest discover -s scripts/pt-pt-test
"""

import json
import re
import sys
import tempfile
import threading
import unittest
import unittest.mock
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ptpt_test  # noqa: E402


class FakeEndpoint(BaseHTTPRequestHandler):
    """Answers every chat request with the model's name and the prompt's first word, after a
    `<think>` block, and records what it was sent."""

    requests = []

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        FakeEndpoint.requests.append((self.path, self.headers.get("Authorization"), body))
        first = body["messages"][-1]["content"].split()[0]
        reply = {
            "choices": [
                {"message": {"role": "assistant", "content": f"<think>hmm</think>\n{body['model']} {first}"}}
            ]
        }
        data = json.dumps(reply).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


class KitTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server = HTTPServer(("127.0.0.1", 0), FakeEndpoint)
        threading.Thread(target=cls.server.serve_forever, daemon=True).start()
        cls.endpoint = f"http://127.0.0.1:{cls.server.server_port}/v1"

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()

    def setUp(self):
        FakeEndpoint.requests.clear()
        self.dir = tempfile.TemporaryDirectory()
        self.out = Path(self.dir.name)
        self.prompts = ptpt_test.load_prompts()

    def tearDown(self):
        self.dir.cleanup()

    def run_models(self, *models):
        for model in models:
            ptpt_test.main(["--out", str(self.out), "run", "--endpoint", self.endpoint, "--model", model])

    def test_the_prompt_set(self):
        prompts = self.prompts["prompts"]
        self.assertTrue(12 <= len(prompts) <= 20)
        self.assertEqual(len({p["id"] for p in prompts}), len(prompts))
        groups = {p["group"] for p in prompts}
        self.assertEqual(len(groups), 5)
        for p in prompts:
            self.assertTrue(p["prompt"] and p["look_for"], p["id"])

    def test_run_records_every_answer_without_the_thinking(self):
        with unittest.mock.patch.dict("os.environ", {"PTPT_KEY": "sk-test"}):
            ptpt_test.main(
                ["--out", str(self.out), "run", "--endpoint", self.endpoint,
                 "--model", "qwen3.5-9b", "--label", "Qwen 9B", "--key-env", "PTPT_KEY"]
            )
        record = json.loads((self.out / "answers" / "Qwen_9B.json").read_text(encoding="utf-8"))
        self.assertEqual(record["label"], "Qwen 9B")
        self.assertEqual(set(record["answers"]), {p["id"] for p in self.prompts["prompts"]})
        first = self.prompts["prompts"][0]
        self.assertEqual(record["answers"][first["id"]], f"qwen3.5-9b {first['prompt'].split()[0]}")
        path, auth, body = FakeEndpoint.requests[0]
        self.assertEqual(path, "/v1/chat/completions")
        self.assertEqual(auth, "Bearer sk-test")
        self.assertEqual(body["messages"][0], {"role": "system", "content": self.prompts["system"]})
        self.assertNotIn("sk-test", json.dumps(record))

    def test_the_sheet_hides_the_models_and_the_key_maps_back(self):
        models = ["qwen3.5-9b", "gemma-4-12b", "amalia-9b"]
        self.run_models(*models)
        ptpt_test.main(["--out", str(self.out), "sheet", "--seed", "7"])
        sheet = (self.out / "folha.md").read_text(encoding="utf-8")
        key = json.loads((self.out / "chave.json").read_text(encoding="utf-8"))
        for model in models:
            self.assertNotIn(model, re.sub(r"> .*", "", sheet))  # outside the answers themselves
        # Every answer under a letter is the one the key names for it.
        for p in self.prompts["prompts"]:
            letters = key["prompts"][p["id"]]
            self.assertEqual(sorted(letters), ["A", "B", "C"])
            self.assertEqual(sorted(letters.values()), sorted(models))
            section = sheet.split(f"<!-- prompt: {p['id']} -->")[1].split("<!-- prompt:")[0]
            for letter, model in letters.items():
                answer = section.split(f"### Resposta {letter}")[1].split("###")[0]
                self.assertIn(model, answer)
        # The order changes between prompts, so a position does not give a model away.
        orders = {tuple(key["prompts"][p["id"]].values()) for p in self.prompts["prompts"]}
        self.assertGreater(len(orders), 1)

    def test_a_seed_reproduces_the_shuffle(self):
        answers = {m: {p["id"]: m for p in self.prompts["prompts"]} for m in ["a", "b", "c", "d"]}
        first = ptpt_test.build_sheet(self.prompts, answers, 42)
        self.assertEqual(first, ptpt_test.build_sheet(self.prompts, answers, 42))
        self.assertNotEqual(first[1]["prompts"], ptpt_test.build_sheet(self.prompts, answers, 43)[1]["prompts"])

    def test_scores_add_up_per_model(self):
        self.run_models("one", "two")
        ptpt_test.main(["--out", str(self.out), "sheet", "--seed", "1"])
        key = json.loads((self.out / "chave.json").read_text(encoding="utf-8"))
        sheet = (self.out / "folha.md").read_text(encoding="utf-8")
        # The owner gives "one" a 5 and "two" a 2 everywhere, and leaves the last prompt blank.
        last = self.prompts["prompts"][-1]["id"]
        filled, current = [], None
        for line in sheet.splitlines():
            mark = ptpt_test.PROMPT_MARK.match(line)
            if mark:
                current = mark.group(1)
            row = re.match(r"^\| ([A-Z]) \|  \|$", line)
            if row and current != last:
                model = key["prompts"][current][row.group(1)]
                line = f"| {row.group(1)} | {5 if model == 'one' else 2} |"
            filled.append(line)
        totals = ptpt_test.tally(ptpt_test.read_scores("\n".join(filled)), key)
        n = len(self.prompts["prompts"]) - 1
        self.assertEqual(totals["one"], {"scored": n, "total": 5 * n, "blank": 1})
        self.assertEqual(totals["two"], {"scored": n, "total": 2 * n, "blank": 1})

    def test_one_model_is_not_a_blind_test(self):
        self.run_models("only")
        with self.assertRaises(SystemExit):
            ptpt_test.main(["--out", str(self.out), "sheet"])


if __name__ == "__main__":
    unittest.main()
