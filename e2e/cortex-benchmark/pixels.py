"""Small layered rasters with separate coverage checks for each colour."""


def tasks():
    common = (
        'Return only {"rows":[...]} with height strings of width characters, '
        'top to bottom. Pixel [x,y] starts at [0,0] in the upper left, x right, '
        'y down. Start with dots for background. Use only dots and the listed '
        'colours. Rectangles are [left,top,right,bottom] inclusive. '
        'Each visible colour must have intersection/union >= 90% against its '
        'target pixels. Every anchor [x,y] must show its keyed colour. '
    )
    cases = [
        ("Fill the rectangle with #.", {
            "width": 7, "height": 5, "colours": ["#"],
            "rectangle": [1, 1, 5, 2],
            "anchors": {"#": [[1, 1], [5, 2]]},
        }),
        ("Fill both bars with #. Keep them and add their reflection across "
         "x=5 (map x to 10-x). Column 5 must stay empty and the result must "
         "be mirror symmetric.", {
             "width": 11, "height": 7, "colours": ["#"],
             "bars": [[1, 1, 2, 5], [3, 4, 4, 5]],
             "anchors": {"#": [[1, 1], [4, 5], [6, 5], [9, 1]]},
         }),
        ("Fill the back rectangle with #, then paint the front rectangle "
         "with R except inside its window, which must reveal # throughout. "
         "Finally erase both layers inside the slot. Every slot pixel must "
         "be a dot.", {
             "width": 10, "height": 8, "colours": ["#", "R"],
             "back": [1, 1, 6, 6], "front": [3, 2, 8, 6],
             "window": [4, 3, 5, 4], "slot": [6, 5, 7, 5],
             "anchors": {"#": [[1, 1], [2, 6]], "R": [[3, 2], [8, 6]]},
         }),
    ]
    return [dict(id=f"pixels-{level}", domain="pixels", level=level,
                 prompt=common + instruction, input=data)
            for level, (instruction, data) in enumerate(cases, 1)]


def _rectangle(bounds):
    left, top, right, bottom = bounds
    return {(x, y) for y in range(top, bottom + 1) for x in range(left, right + 1)}


def _target(data):
    if "rectangle" in data:
        return {"#": _rectangle(data["rectangle"])}
    if "bars" in data:
        left = set().union(*map(_rectangle, data["bars"]))
        return {"#": left | {(10 - x, y) for x, y in left}}
    paint = _rectangle(data["front"]) - _rectangle(data["window"])
    erased = _rectangle(data["slot"])
    return {"#": _rectangle(data["back"]) - paint - erased, "R": paint - erased}


def _read(data, answer):
    if type(answer) is not dict or len(answer) != 1 or "rows" not in answer:
        raise ValueError
    rows = answer["rows"]
    if type(rows) is not list or len(rows) != data["height"]:
        raise ValueError
    palette = set(data["colours"]) | {"."}
    for row in rows:
        if type(row) is not str or len(row) != data["width"] or not set(row) <= palette:
            raise ValueError
    return rows


def masks(task, answer):
    """Return one binary view per colour in input order."""
    data = task["input"]
    rows = _read(data, answer)
    return [["".join("#" if pixel == colour else "." for pixel in row)
             for row in rows] for colour in data["colours"]]


def iou(actual, target):
    """Return the numeric score and an exact inclusive threshold decision."""
    hits, total = len(actual & target), len(actual | target)
    return (hits / total, 10 * hits >= 9 * total) if total else (0.0, False)


def grade(task, answer):
    data = task["input"]
    try:
        rows = _read(data, answer)
    except ValueError:
        return dict(passed=False, reason="invalid_rows", metrics={})
    scores = []
    for colour, target in _target(data).items():
        actual = {(x, y) for y, row in enumerate(rows)
                  for x, pixel in enumerate(row) if pixel == colour}
        scores.append(iou(actual, target))
    critical = all(rows[y][x] == colour for colour, points in data["anchors"].items()
                   for x, y in points)
    if "bars" in data:
        critical &= all(row[5] == "." and row == row[::-1] for row in rows)
    if "window" in data:
        critical &= all(rows[y][x] == "#" for x, y in _rectangle(data["window"]))
        critical &= all(rows[y][x] == "." for x, y in _rectangle(data["slot"]))
    covered = all(ok for _, ok in scores)
    reason = "critical_pixel" if not critical else "ok" if covered else "low_iou"
    return dict(passed=critical and covered, reason=reason,
                metrics=dict(iou=[score for score, _ in scores], critical=critical))


def controls(task):
    rows, index, wrong = {
        1: ([".......", ".#####.", ".#####.", ".......", "......."], 1, "..####."),
        2: (["..........."] + [".##.....##."] * 3 + [".####.####."] * 2
            + ["..........."], 4, ".#########."),
        3: (["..........", ".######...", ".##RRRRRR.", ".##R##RRR.",
             ".##R##RRR.", ".##RRR..R.", ".##RRRRRR.", ".........."], 5, ".##RRRR.R."),
    }[task["level"]]
    negative = rows.copy()
    negative[index] = wrong
    return {"rows": rows}, {"rows": negative}
