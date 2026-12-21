"""Reconcile synthetic signed amounts in integer cents."""


def tasks() -> list:
    grouped = (
        'Return only a JSON object {"rows":[{"group":"X","cents":12}, ...]}. '
        "Use exact integer cents, one row per qualifying group and no extra fields. "
    )
    return [
        {
            "id": "ledger-1", "domain": "ledger", "level": 1,
            "prompt": (
                "Sum all signed amounts in cents, counting repeated values separately. "
                'Return only {"cents":N} with N the exact JSON integer total.'
            ),
            "input": {"amounts": [125, -30, 45, 125, -5]},
        },
        {
            "id": "ledger-2", "domain": "ledger", "level": 2,
            "prompt": (
                "Each event is [group, status, signed cents]. Keep only posted events. "
                "Sum by group, including zero and negative totals for groups with "
                "posted events. Sort by group ascending (A to Z). " + grouped
            ),
            "input": {"events": [
                ["C", "posted", -15], ["B", "posted", 60],
                ["A", "pending", 90], ["D", "cancelled", 70],
                ["A", "posted", 95], ["C", "posted", 10],
                ["B", "posted", -60], ["A", "posted", -20],
                ["C", "cancelled", 15],
            ]},
        },
        {
            "id": "ledger-3", "domain": "ledger", "level": 3,
            "prompt": (
                "Each event is [id, revision, group, status, signed cents]. "
                "For each id use only the highest revision, even if it changes group "
                "or reinstates a cancelled event. Identical repeats count once. "
                "Discard ids whose winning status is cancelled. Sum remaining cents "
                "by group, keeping groups with at least minimum_ids surviving ids. Return the top "
                "distinct_limit distinct totals and all groups tied at those totals. "
                "Order by total descending, then group ascending (A to Z). " + grouped
            ),
            "input": {"minimum_ids": 2, "distinct_limit": 2, "events": [
                [1, 2, "D", "posted", 90], [2, 1, "B", "posted", 70],
                [3, 1, "A", "posted", 125], [4, 2, "E", "cancelled", 0],
                [5, 1, "D", "posted", -10], [6, 1, "C", "posted", 55],
                [1, 1, "A", "posted", 110], [7, 1, "B", "cancelled", 0],
                [8, 1, "F", "posted", 140], [3, 2, "A", "posted", 100],
                [4, 1, "E", "posted", 150], [7, 2, "B", "posted", 10],
                [2, 1, "B", "posted", 70], [9, 1, "C", "posted", 15],
                [10, 1, "A", "posted", 5],
            ]},
        },
    ]


def _reference(task):
    data = task["input"]
    if task["level"] == 1:
        return {"cents": sum(data["amounts"])}

    events = data["events"]
    if task["level"] == 3:
        latest = {}
        for key, revision, group, status, cents in events:
            if key not in latest or revision > latest[key][0]:
                latest[key] = (revision, group, status, cents)
        events = [entry[1:] for entry in latest.values()]

    totals = {}
    counts = {}
    for group, status, cents in events:
        if status == "posted":
            counts[group] = counts.get(group, 0) + 1
            totals[group] = totals.get(group, 0) + cents

    groups = sorted(totals)
    if task["level"] == 3:
        groups = [g for g in groups if counts[g] >= data["minimum_ids"]]
        eligible = {totals[g] for g in groups}
        top = sorted(eligible, reverse=True)[:data["distinct_limit"]]
        groups = [g for g in groups if totals[g] in top]
        groups.sort(key=lambda g: (-totals[g], g))
    return {"rows": [{"group": g, "cents": totals[g]} for g in groups]}


def _matches(answer, expected):
    if type(answer) is not dict or len(answer) != 1:
        return False
    if "cents" in expected:
        return type(answer.get("cents")) is int and answer == expected
    rows = answer.get("rows")
    if type(rows) is not list or len(rows) != len(expected["rows"]):
        return False
    return all(
        type(row) is dict and len(row) == 2
        and type(row.get("group")) is str and type(row.get("cents")) is int
        and row == target
        for row, target in zip(rows, expected["rows"])
    )


def grade(task, answer) -> dict:
    passed = _matches(answer, _reference(task))
    return {"passed": passed, "reason": "ok" if passed else "ledger_mismatch",
            "metrics": {"exact": passed}}


def controls(task) -> tuple:
    if task["level"] == 1:
        return {"cents": 260}, {"cents": 135}

    def rows(*pairs):
        return {"rows": [{"group": g, "cents": n} for g, n in pairs]}

    if task["level"] == 2:
        return rows(("A", 75), ("B", 0), ("C", -5)), rows(("A", 75), ("C", -5))
    return rows(("A", 105), ("B", 80), ("D", 80)), rows(("A", 105), ("D", 80), ("B", 80))
