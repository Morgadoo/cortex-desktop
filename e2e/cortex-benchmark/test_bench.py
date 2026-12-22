"""Contract tests for the offline benchmark."""
import copy
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

import bench


def envelope(answers):
    return bench.encode(dict(version=bench.VERSION, answers=answers))


class Benchmark(unittest.TestCase):
    def setUp(self):
        self.tasks = bench.manifest()
        self.good, self.bad = {}, {}
        for task in self.tasks:
            module = bench.DOMAINS[task["domain"]]
            positive, negative = module.controls(copy.deepcopy(task))
            self.good[task["id"]] = positive
            self.bad[task["id"]] = negative

    def check_report(self, report, expected):
        self.assertEqual(report["version"], bench.VERSION)
        self.assertRegex(report["task_hash"], r"^[0-9a-f]{64}$")
        self.assertEqual((report["passed"], report["total"]), (expected, 18))
        self.assertEqual(report["failed"], 18 - expected)
        cases = report["cases"]
        self.assertEqual([c["id"] for c in cases], list(self.good))
        for case in cases:
            self.assertIs(type(case["passed"]), bool)
            self.assertIsInstance(case["metrics"], dict)
            self.assertRegex(case["reason"], "^[a-z_]+$")
        for field, keys in [("level", bench.LEVELS), ("domain", bench.DOMAINS)]:
            groups = report["by_" + field]
            self.assertEqual(set(groups), set(map(str, keys)))
            for key in keys:
                group = [c for c in cases if c[field] == key]
                self.assertEqual(len(group), 18 // len(keys))
                counts = groups[str(key)]
                self.assertEqual(counts["failed"], len(group) - counts["passed"])
                self.assertEqual(counts["total"], len(group))
                self.assertEqual(counts["passed"], sum(c["passed"] for c in group))
            self.assertEqual(sum(g["passed"] for g in groups.values()), expected)

    def test_cli(self):
        with tempfile.TemporaryDirectory(prefix="suite with spaces ") as cwd:
            def invoke(*args, data=b"", status=0):
                cmd = [sys.executable, "-B", str(Path(bench.__file__).resolve()), *args]
                run = subprocess.run(cmd, cwd=cwd, input=data, capture_output=True, timeout=15)
                self.assertEqual(run.returncode, status, run.stderr)
                self.assertEqual(run.stderr, b"")
                self.assertNotIn(b"\r", run.stdout)
                self.assertTrue(run.stdout.endswith(b"\n"))
                return run.stdout

            public = invoke("export")
            self.assertEqual(public, invoke("export"))
            self.assertEqual(json.loads(public), dict(version=bench.VERSION, tasks=self.tasks))
            for task in self.tasks:
                self.assertEqual(set(task), {"id", "domain", "level", "prompt", "input"})
            subset = json.loads(invoke("export", "--level", "2"))
            self.assertEqual(subset["tasks"], [t for t in self.tasks if t["level"] == 2])
            partial = envelope({**self.good, "robot-1": "Ω"})
            for data, status, count in [(envelope(self.good), 0, 18), (partial, 1, 17),
                                        (envelope(self.bad), 1, 0), (b"", 2, 0)]:
                report = invoke("grade", data=data, status=status)
                self.assertEqual(report, invoke("grade", data=data, status=status))
                self.check_report(json.loads(report), count)

    def test_robot_shortest_route_tie_break(self):
        # Both routes reach the goal in 22 moves. At move five U precedes R.
        for route, reason, status in [
            ("DDRRRUURRLLLDDLLDDRRRR", "wrong_tie_break", 1),
            ("DDRRURURRLLLDDLLDDRRRR", "pass", 0),
        ]:
            with self.subTest(route=route):
                answers = {**self.good, "robot-3": route}
                report, code = bench.grade(io.BytesIO(envelope(answers)), self.tasks)
                self.assertEqual(code, status)
                self.check_report(report, 18 - status)
                case = next(c for c in report["cases"] if c["id"] == "robot-3")
                self.assertEqual(case["metrics"]["shortest"], 22)
                self.assertEqual(case["reason"], reason)
                self.assertEqual(case["passed"], status == 0)

    def test_robot_four_checkpoints_outside_manifest(self):
        grid = ["S..B.#.A", ".#.#...#", "...#.#..", ".#.D..#.", "..##....", "C....#.G"]
        task = {"input": {"grid": grid, "checkpoints": "ABCD"}}
        route = "DDDDRDRRRUUUURRURLDLLULLDDLLDDDUUURRDRRDRRDR"
        result = bench.robot.grade(task, route)
        self.assertEqual(result["metrics"]["shortest"], 44)
        self.assertTrue(result["passed"])
        # Keep the length fixed but step onto B before visiting A.
        # This walk still reaches G via A, B, C and D after the early visit.
        walk = "RL" * 4 + "RRRRDRRUR" + route[17:]
        self.assertEqual(len(walk), len(route))
        early = bench.robot.grade(task, walk)
        self.assertFalse(early["passed"])
        self.assertEqual(early["reason"], "Illegal step")

    def test_invalid_fixtures(self):
        group = bench.pixels.tasks()
        for broken in [group[:-1], [group[0]] * 3,
                       [dict(group[0], level=True), *group[1:]],
                       [dict(group[0], solution=[]), *group[1:]]]:
            with patch.object(bench.pixels, "tasks", return_value=broken):
                with self.assertRaises(ValueError):
                    bench.manifest()

    def test_invalid_documents(self):
        base = envelope(dict(self.good, **{"pixels-1": "MARK"}))
        for token in [b'{"x":0,"\\u0078":1}', b"Infinity", b"-Infinity", b"NaN",
                      b"1e999", b"9" * 65, b"[" * 33 + b"]" * 33,
                      b"[" + b"0," * bench.MAX_ITEMS + b"0]", b'"\\ud800"']:
            self.check_invalid(base.replace(b'"MARK"', token))
        valid = envelope(self.good)
        for data in [b"", b"\xff", b"null", b"[]", b"{", valid + valid,
                     b'{"answers":{},' + valid[1:], valid + b" " * bench.MAX_BYTES,
                     bench.encode(self.good), envelope([]), envelope(dict(self.good, extra=0)),
                     bench.encode(dict(version="old", answers=self.good)),
                     bench.encode(dict(version=bench.VERSION, answers=self.good, extra=True))]:
            self.check_invalid(data)

    def check_invalid(self, data):
        report, status = bench.grade(io.BytesIO(data), self.tasks)
        self.assertEqual(status, 2)
        self.check_report(report, 0)

    def test_partial(self):
        answers = self.good.copy()
        del answers["ledger-1"]
        answers.update({"motion-2": {}, "robot-3": True})
        report, status = bench.grade(io.BytesIO(envelope(answers)), self.tasks)
        self.assertEqual(status, 1)
        self.check_report(report, 15)
        self.assertEqual({c["id"] for c in report["cases"] if not c["passed"]},
                         {"ledger-1", "motion-2", "robot-3"})

    def test_inert_values(self):
        marker = 'private-Ω " ' + "[" * 100
        for value in [None, True, False, [], {}, [None], marker, "../" + marker,
                      "https://invalid.example/" + marker, "print(" + marker + ")"]:
            answers = dict.fromkeys(self.good, value)
            report, status = bench.grade(io.BytesIO(envelope(answers)), self.tasks)
            self.assertEqual(status, 1)
            self.check_report(report, 0)
            self.assertNotIn("private", bench.encode(report).decode())

    def test_exact_values(self):
        def change(value, replacement):
            if isinstance(value, dict):
                key = next(iter(value))
                return {**value, key: change(value[key], replacement)}
            if isinstance(value, list):
                return [change(value[0], replacement), *value[1:]]
            if type(value) is int:
                return replacement(value)
            return value + "!"

        for task in self.tasks:
            if task["domain"] in ("pixels", "voxel"):
                continue
            answer = self.good[task["id"]]
            for replacement in [bool, float, lambda n: n + 1]:
                altered = change(answer, replacement)
                data = envelope({**self.good, task["id"]: altered})
                report, status = bench.grade(io.BytesIO(data), self.tasks)
                self.assertEqual(status, 1, task["id"])
                self.check_report(report, 17)

    def test_pixel_threshold_and_constraints(self):
        first, _, third = bench.pixels.tasks()
        rows = self.good["pixels-1"]["rows"]
        rows[1] = ".##.##."
        result = bench.pixels.grade(first, {"rows": rows})
        self.assertTrue(result["passed"])
        self.assertEqual(result["metrics"]["iou"], [0.9])
        rows[1] = ".#..##."
        self.assertFalse(bench.pixels.grade(first, {"rows": rows})["passed"])
        rows = self.good["pixels-3"]["rows"]
        rows[2] = ".##R...RR."
        result = bench.pixels.grade(third, {"rows": rows})
        self.assertFalse(result["passed"])
        self.assertTrue(result["metrics"]["critical"])
        self.assertGreater(sum(result["metrics"]["iou"]) / 2, 0.9)
        rows[2] = ".##RRRRRR."
        rows[5] = ".##RRRR.R."
        result = bench.pixels.grade(third, {"rows": rows})
        self.assertGreater(min(result["metrics"]["iou"]), 0.9)
        self.assertFalse(result["passed"])
        rows[:] = [row.replace("R", ".") for row in rows]
        self.assertFalse(bench.pixels.grade(third, {"rows": rows})["passed"])

    def test_voxel_threshold_and_constraints(self):
        first, _, third = bench.voxel.tasks()
        answer = self.good["voxel-1"]
        cubes = answer["stone"]
        cubes.remove([2, 0, 0])
        cubes.remove([2, 1, 0])
        result = bench.voxel.grade(first, answer)
        self.assertTrue(result["passed"])
        self.assertEqual(result["metrics"]["stone_volume_iou"], 0.9)
        self.assertEqual(result["metrics"]["stone_front_iou"], 0.9)
        cubes.remove([3, 0, 0])
        self.assertFalse(bench.voxel.grade(first, answer)["passed"])
        room = self.good["voxel-3"]
        self.assertFalse(bench.voxel.grade(third, {"wall": room["wall"]})["passed"])
        room["wall"].append([2, 0, 0])
        result = bench.voxel.grade(third, room)
        self.assertFalse(result["passed"])
        self.assertGreater(min(v for k, v in result["metrics"].items() if k.endswith("iou")), 0.9)

    def test_numeric_types_and_extra_fields(self):
        for key in ["motion-2", "ledger-2", "voxel-1"]:
            answer = self.good[key]
            if key == "motion-2":
                answer[1] = False
            elif key == "ledger-2":
                answer["rows"][1]["cents"] = False
            else:
                answer["stone"][0][0] = False
        self.good["sources-1"]["extra"] = 1
        report, status = bench.grade(io.BytesIO(envelope(self.good)), self.tasks)
        self.assertEqual(status, 1)
        self.check_report(report, 14)


if __name__ == "__main__":
    unittest.main()
