"""Export public tasks or grade one offline JSON submission."""
import argparse
import hashlib
import json
import math
import re
import sys

import ledger
import motion
import pixels
import robot
import sources
import voxel

VERSION = "R13.38a"
DOMAINS = dict(pixels=pixels, voxel=voxel, robot=robot, motion=motion,
               ledger=ledger, sources=sources)
LEVELS = (1, 2, 3)
MAX_BYTES = 1_048_576
MAX_DEPTH = 32
MAX_ITEMS = 4096
MAX_NUMBER = 64


def encode(value):
    return json.dumps(value, ensure_ascii=False, allow_nan=False, sort_keys=True,
                      separators=(",", ":")).encode("utf-8") + b"\n"


def manifest():
    cases = []
    for name, module in DOMAINS.items():
        group = module.tasks()
        if type(group) is not list or len(group) != len(LEVELS):
            raise ValueError("Invalid fixture count")
        for level, task in zip(LEVELS, group):
            if (type(task) is not dict
                    or set(task) != {"id", "domain", "level", "prompt", "input"}
                    or task["domain"] != name or task["id"] != f"{name}-{level}"
                    or type(task["level"]) is not int or task["level"] != level
                    or type(task["prompt"]) is not str or not task["prompt"].strip()
                    or type(task["input"]) is not dict
                    or json.loads(encode(task)) != task):
                raise ValueError("Invalid public fixture")
            cases.append(task)
    return cases


def unique_object(pairs):
    result = dict(pairs)
    if len(result) != len(pairs) or len(result) > MAX_ITEMS:
        raise ValueError
    return result


def number(token):
    if len(token) > MAX_NUMBER:
        raise ValueError
    if token.lstrip("-").isdigit():
        return int(token)
    value = float(token)
    if not math.isfinite(value):
        raise ValueError
    return value


def check_depth(document):
    # Bound recursion before decoding, ignoring delimiters inside JSON strings.
    depth = 0
    quoted = escaped = False
    for char in document:
        if escaped:
            escaped = False
        elif quoted and char == "\\":
            escaped = True
        elif char == '"':
            quoted = not quoted
        elif not quoted:
            depth += int(char in "[{") - int(char in "]}")
            if not 0 <= depth <= MAX_DEPTH:
                raise ValueError


def check_values(value):
    if isinstance(value, str):
        value.encode("utf-8")  # Reject unpaired surrogate escapes.
    elif isinstance(value, list):
        if len(value) > MAX_ITEMS:
            raise ValueError
        for item in value:
            check_values(item)
    elif isinstance(value, dict):
        for key, item in value.items():
            check_values(key)
            check_values(item)


def read_answers(stream, cases):
    try:
        data = stream.read(MAX_BYTES + 1)
        if len(data) > MAX_BYTES:
            return {}, "too_large"
        document = data.decode("utf-8")
        check_depth(document)
        obj = json.loads(document, object_pairs_hook=unique_object,
                         parse_constant=number, parse_int=number, parse_float=number)
        check_values(obj)
    except (ValueError, OSError, RecursionError):
        return {}, "invalid_document"
    if (type(obj) is not dict or set(obj) != {"version", "answers"}
            or type(obj["answers"]) is not dict):
        return {}, "invalid_envelope"
    if obj["version"] != VERSION:
        return {}, "wrong_version"
    if obj["answers"].keys() - {task["id"] for task in cases}:
        return {}, "unknown_id"
    return obj["answers"], None


def evaluate(task, answers, error):
    case = {key: task[key] for key in ("id", "domain", "level")}
    case.update(passed=False, reason=error or "missing", metrics={})
    if error or task["id"] not in answers:
        return case
    try:
        result = DOMAINS[task["domain"]].grade(task, answers[task["id"]])
    except (TypeError, ValueError):
        case["reason"] = "invalid_answer"
        return case
    passed = result["passed"] is True
    code = re.sub("[^a-z0-9]+", "_", result["reason"].lower()).strip("_")
    case.update(passed=passed, reason="pass" if passed else code,
                metrics=result["metrics"])
    return case


def grade(stream, tasks):
    digest = hashlib.sha256(encode(tasks)).hexdigest()
    answers, error = read_answers(stream, tasks)
    cases = [evaluate(task, answers, error) for task in tasks]

    def counts(field, values):
        groups = {}
        for value in values:
            group = [case for case in cases if case[field] == value]
            passed = sum(case["passed"] for case in group)
            groups[str(value)] = dict(total=len(group), passed=passed, failed=len(group) - passed)
        return groups

    passed = sum(case["passed"] for case in cases)
    report = dict(version=VERSION, task_hash=digest, cases=cases,
                  passed=passed, failed=len(cases) - passed, total=len(cases),
                  by_domain=counts("domain", DOMAINS),
                  by_level=counts("level", LEVELS))
    return report, 2 if error else int(passed != len(cases))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("export").add_argument("--level", type=int, choices=LEVELS)
    commands.add_parser("grade")
    args = parser.parse_args()
    tasks = manifest()
    if args.command == "export":
        if args.level:
            tasks = [task for task in tasks if task["level"] == args.level]
        output, status = dict(version=VERSION, tasks=tasks), 0
    else:
        output, status = grade(sys.stdin.buffer, tasks)
    sys.stdout.buffer.write(encode(output))
    return status


if __name__ == "__main__":
    sys.exit(main())
