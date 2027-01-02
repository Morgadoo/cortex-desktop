#!/usr/bin/env python3
"""The one verdict of a CI run, for the rule that protects master: fails unless every job that should
run passed. A job may be skipped only when the sorted files did not ask for it. Reads the workflow's
`needs`, as JSON, from NEEDS."""

import json
import os
import sys

needs = json.loads(os.environ["NEEDS"])
asked = needs["changes"].get("outputs", {})
wrong = [] if needs["changes"]["result"] == "success" else ["changes: " + needs["changes"]["result"]]
for job, found in needs.items():
    # A job has the name of the output that asks for it; `platforms` has none and may be skipped.
    fine = ("success",) if asked.get(job) == "true" else ("success", "skipped")
    if job != "changes" and found["result"] not in fine:
        wrong.append(f"{job}: {found['result']}")
print("\n".join(wrong) or "Every job that should run passed.")
sys.exit(bool(wrong))
