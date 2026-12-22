# Cortex offline benchmark R13.38a

Python 3.10+ and its standard library are sufficient. Run from the repository root in a terminal with UTF-8 byte stream redirection.

```sh
python3 -B e2e/cortex-benchmark/bench.py export > tasks.json
python3 -B e2e/cortex-benchmark/bench.py export --level 1 > practice.json
python3 -B e2e/cortex-benchmark/bench.py grade < answers.json > report.json
python3 -B -m unittest discover -s e2e/cortex-benchmark -p 'test_*.py' -v
```

For a blind run, give the solver only the full export. Keep the source, tests and controls separate. Collect the solver's answers independently and grade them in a fresh process. The harness never invokes a model, the app or a network service. Use synthetic data only and keep submissions and reports local.

## Contract

Export produces one UTF-8 JSON object with `version` and an ordered `tasks` array. Each task contains `id`, `domain`, `level`, `prompt` and `input`. The prompt defines the answer shape and constraints. The optional export filter selects six practice tasks. Grading always covers all 18.

Submit one object on stdin. Replace the empty mapping below with task IDs mapped directly to raw JSON answers.

```json
{"version":"R13.38a","answers":{}}
```

| Domain | Raw answer | Progression |
| --- | --- | --- |
| pixels | Object with a rows array of strings | Rectangle, reflection, layered cutouts |
| voxel | Material names mapped to arrays of integer coordinate triples | Block, steps, hollow room |
| robot | Move string | Open grid, detour, ordered checkpoints |
| motion | Integer array | Linear motion, segments, tracks with holds |
| ledger | Object with cents or rows | Sum, grouped filtering, ranking with ties |
| sources | Object with an ids array | Match, supersession, conflicting records |

Each visible colour and each material's volume, front and side projection must independently satisfy `10 × intersection >= 9 × union`. Mandatory constraints still apply. Other domains require exact types, values and array order, including published tie rules. Object key order is irrelevant.

## Reports and limits

The report includes the version, `task_hash` (SHA-256 of the full compact, key-sorted UTF-8 tasks array with a final LF), ordered `cases`, and `passed`, `failed` and `total` counts overall and under `by_domain` and `by_level`. Cases include ID, domain, level, pass boolean, fixed reason code and numeric or boolean metrics. Reports omit raw submissions.

- Exit 0 means all 18 passed.
- Exit 1 means a valid envelope had missing or failing answers. Each affects only its own case.
- Exit 2 for invalid submissions means 0/18. This includes malformed UTF-8 or JSON, duplicate keys, nonfinite numbers, extra envelope fields, unknown IDs, version mismatch or document limits exceeded. Limits are 1 MiB, 32 nested containers, 4096 entries per container and 64 characters per number.

Tests run positive and negative controls through the CLI, expecting 18/18 and 0/18. These are verifier checks. A blind model result measures correctness only on this fixed version. Public tasks can be memorized. The suite provides no official score or ranking and measures neither cost nor latency. Change the version when fixtures or grading semantics change.
