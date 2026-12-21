"""Select evidence from fixed fictional beacon archives."""


def tasks() -> list:
    base = (
        "Use only these fictional records [id, beacon, published, authority, "
        "colour]. Keep only the requested beacon and publication dates on or "
        "before cutoff (YYYY-MM-DD). "
    )
    output = (
        'Return only {"ids":["ID", ...]} with exactly the selected string IDs '
        "in the specified order, no duplicates or extra fields."
    )
    return [
        {
            "id": "sources-1", "domain": "sources", "level": 1,
            "prompt": base + "Select the single record reporting the requested colour. " + output,
            "input": {"beacon": "Vexil", "colour": "blue", "cutoff": "2140-05-12",
                      "records": [
                          ["R1", "Ulo", "2140-05-11", "primary", "blue"],
                          ["R2", "Vexil", "2140-05-12", "primary", "blue"],
                          ["R3", "Vexil", "2140-05-13", "primary", "blue"],
                      ]},
        },
        {
            "id": "sources-2", "domain": "sources", "level": 2,
            "prompt": (
                base + "Select one record. Primary outranks secondary regardless of "
                "date. Within an authority the newest publication supersedes older "
                "claims. Break date ties by smallest ID alphabetically. " + output
            ),
            "input": {"beacon": "Ulo", "cutoff": "2141-03-20", "records": [
                ["S1", "Ulo", "2141-03-03", "primary", "red"],
                ["S2", "Ulo", "2141-03-20", "secondary", "red"],
                ["S3", "Ulo", "2141-03-22", "primary", "white"],
                ["S4", "Ulo", "2141-03-14", "primary", "green"],
                ["S5", "Vexil", "2141-03-19", "primary", "blue"],
            ]},
        },
        {
            "id": "sources-3", "domain": "sources", "level": 3,
            "prompt": (
                base + "Keep primary records only from the latest eligible primary "
                "date. Resolve conflicting colours by counting distinct secondary "
                "record IDs supporting each primary colour on or after that date "
                "through cutoff. Select the primary with most support, breaking "
                "ties by smallest primary ID alphabetically. List that primary ID "
                "first, then every counted supporter of its colour, newest first "
                "and by ascending ID for equal dates. " + output
            ),
            "input": {"beacon": "Qiri", "cutoff": "2142-08-10", "records": [
                ["T1", "Qiri", "2142-08-07", "primary", "red"],
                ["T2", "Qiri", "2142-08-06", "secondary", "red"],
                ["T3", "Qiri", "2142-08-11", "primary", "red"],
                ["T8", "Qiri", "2142-08-10", "secondary", "gold"],
                ["T5", "Qiri", "2142-08-07", "secondary", "gold"],
                ["T6", "Qiri", "2142-08-07", "primary", "gold"],
                ["T7", "Qiri", "2142-08-10", "secondary", "red"],
                ["T4", "Qiri", "2142-08-10", "secondary", "gold"],
            ]},
        },
    ]


def _reference(task):
    data = task["input"]
    records = [
        (key, date, authority, colour)
        for key, beacon, date, authority, colour in data["records"]
        if beacon == data["beacon"] and date <= data["cutoff"]
    ]
    if task["level"] == 1:
        return [key for key, _, _, colour in records if colour == data["colour"]]

    primary = [r for r in records if r[2] == "primary"]
    pool = primary or records
    latest = max(r[1] for r in pool)
    claims = [(key, colour) for key, date, _, colour in pool if date == latest]
    if task["level"] == 2:
        return [min(claims)[0]]

    support = {colour: {} for _, colour in claims}
    for key, date, authority, colour in records:
        if authority == "secondary" and date >= latest and colour in support:
            support[colour][key] = date
    winner, colour = min(claims, key=lambda pair: (-len(support[pair[1]]), pair[0]))
    dates = support[colour]
    # Stable date sort preserves ascending ID order within each day.
    return [winner] + sorted(sorted(dates), key=dates.get, reverse=True)


def grade(task, answer) -> dict:
    expected = _reference(task)
    ids = answer.get("ids") if type(answer) is dict and len(answer) == 1 else None
    passed = (
        type(ids) is list and len(ids) == len(expected)
        and all(type(key) is str for key in ids) and ids == expected
    )
    return {"passed": passed, "reason": "ok" if passed else "sources_mismatch",
            "metrics": {"exact": passed}}


def controls(task) -> tuple:
    if task["level"] == 1:
        return {"ids": ["R2"]}, {"ids": ["R3"]}
    if task["level"] == 2:
        return {"ids": ["S4"]}, {"ids": ["S2"]}
    return {"ids": ["T6", "T4", "T8", "T5"]}, {"ids": ["T6", "T8", "T4", "T5"]}
