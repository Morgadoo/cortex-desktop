"""Exact one-dimensional motion sampled at integer ticks."""


def tasks():
    cases = [
        (5, [[[0, 2], [5, 17]]]),
        (9, [[[0, -4], [3, 8], [7, -4], [9, 0]]]),
        (10, [
            [[0, 6], [2, 6], [5, -3], [8, 3], [10, 3]],
            [[0, -2], [4, 6], [7, 6], [9, -4], [10, -1]],
        ]),
    ]
    prompt = (
        "Each track lists [tick, position] keyframes for a separate marker. "
        "One tick is one second. Positions are in centimetres, positive to the "
        "right of zero. Interpolate linearly between consecutive keyframes. "
        "Equal positions mean a hold. Return one flat JSON array of integers "
        "in centimetres. For each tick in ticks, append one position per track "
        "in input order before moving to the next tick. Include both endpoints. "
        "Every sample is integral and must match exactly, with no extras."
    )
    return [
        {"id": f"motion-{level}", "level": level, "domain": "motion",
         "prompt": prompt, "input": {"ticks": list(range(end + 1)), "tracks": tracks}}
        for level, (end, tracks) in enumerate(cases, 1)
    ]


def _position(track, tick):
    for (start, x), (end, y) in zip(track, track[1:]):
        if start <= tick <= end:
            offset, remainder = divmod((y - x) * (tick - start), end - start)
            if remainder:
                raise ValueError("Nonintegral fixture sample")
            return x + offset
    raise ValueError("Tick outside track")


def grade(task, answer):
    data = task["input"]
    count = len(data["ticks"]) * len(data["tracks"])
    metrics = {"samples": count}
    if type(answer) is not list or len(answer) != count:
        return {"passed": False, "reason": "Expected a complete array", "metrics": metrics}
    if any(type(x) is not int or x.bit_length() > 32 for x in answer):
        return {"passed": False, "reason": "Invalid integer sample", "metrics": metrics}
    expected = [_position(track, tick) for tick in data["ticks"] for track in data["tracks"]]
    matches = sum(x == y for x, y in zip(answer, expected))
    metrics["matches"] = matches
    passed = matches == count
    return {"passed": passed, "reason": "Correct" if passed else "Wrong position",
            "metrics": metrics}


def controls(task):
    correct, index, replacement = {
        1: ([2, 5, 8, 11, 14, 17], 2, 9),
        2: ([-4, 0, 4, 8, 5, 2, -1, -4, -2, 0], 4, 4),
        3: ([6, -2, 6, 0, 6, 2, 3, 4, 0, 6, -3, 6, -1, 6, 1, 6, 3, 1, 3, -4, 3, -1],
            13, 1),
    }[task["level"]]
    wrong = correct.copy()
    wrong[index] = replacement
    return correct, wrong
