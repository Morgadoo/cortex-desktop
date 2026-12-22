"""Grade material volumes and orthographic silhouettes on a bounded lattice."""


def tasks():
    common = (
        'Return only a JSON object with exactly the listed material names as '
        'keys, each mapping to a nonempty array of unit cube coordinates '
        '[[x,y,z],...], in any order. Use at most 45 cubes, no repeated '
        'coordinates even across materials. Integer indices start at zero '
        'and are strictly below size [width,depth,height]. From the front, '
        'x increases right, y away from you, z up from ground. All ranges '
        'are inclusive. For each material separately, require at least 90% '
        'intersection/union for each of its 3D volume, front (x,z) and side '
        '(y,z) masks. Project all cubes of that material, ignoring occlusion. '
    )
    cases = [
        ("Fill the entire box with stone. Both listed opposite corners must "
         "be occupied.", {
             "size": [5, 2, 2], "materials": ["stone"],
             "corners": [[0, 0, 0], [4, 1, 1]],
         }),
        ("Make a stepped tower. For each z starting at 0, fill its x range "
         "at every y with brick. Each elevated cube must have a cube directly "
         "below. The entire summit at z=2 and both ends of each x range at "
         "y=1 are mandatory.", {
             "size": [5, 3, 3], "materials": ["brick"],
             "x_ranges": [[0, 4], [1, 3], [2, 2]],
         }),
        ("Build a hollow room. At z=0 and 1 fill the outer perimeter of the "
         "xy footprint with wall except for the doorway. Cover the entire "
         "footprint at z=2 with roof, bridging the opening. The doorway at "
         "both wall levels and all interior cells below the roof must stay "
         "empty. Both jambs must be wall at both levels. Every wall cube at "
         "z=1 needs wall directly below. The full front roof row (y=0) must "
         "be roof.", {
             "size": [5, 3, 3], "materials": ["wall", "roof"],
             "doorway_xy": [2, 0], "jambs_xy": [[1, 0], [3, 0]],
         }),
    ]
    return [dict(id=f"voxel-{level}", domain="voxel", level=level,
                 prompt=common + instruction, input=data)
            for level, (instruction, data) in enumerate(cases, 1)]


def _target(data):
    width, depth, height = data["size"]
    box = {(x, y, z) for x in range(width) for y in range(depth) for z in range(height)}
    if "corners" in data:
        return {"stone": box}
    if "x_ranges" in data:
        ranges = data["x_ranges"]
        return {"brick": {(x, y, z) for x, y, z in box
                          if ranges[z][0] <= x <= ranges[z][1]}}
    walls = {(x, y, z) for x, y, z in box if z < 2 and [x, y] != data["doorway_xy"]
             and (x in (0, width - 1) or y in (0, depth - 1))}
    return {"wall": walls, "roof": {point for point in box if point[2] == 2}}


def _read(data, answer):
    materials = data["materials"]
    if type(answer) is not dict or len(answer) != len(materials):
        raise ValueError
    seen = set()
    result = {}
    for name in materials:
        cubes = answer.get(name)
        if type(cubes) is not list or not 1 <= len(cubes) <= 45 - len(seen):
            raise ValueError
        result[name] = set()
        for point in cubes:
            if type(point) is not list or len(point) != 3:
                raise ValueError
            if any(type(n) is not int or not 0 <= n < limit
                   for n, limit in zip(point, data["size"])):
                raise ValueError
            cell = tuple(point)
            if cell in seen:
                raise ValueError
            seen.add(cell)
            result[name].add(cell)
    return result


def _project(cells, axis):
    return {(point[axis], point[2]) for point in cells}


def masks(task, answer):
    """Front then side per material, increasing horizontal index, highest z first."""
    data = task["input"]
    views = []
    for cells in _read(data, answer).values():
        for axis, width in enumerate(data["size"][:2]):
            occupied = _project(cells, axis)
            views.append(["".join("#" if (u, z) in occupied else "." for u in range(width))
                          for z in reversed(range(data["size"][2]))])
    return views


def _critical(data, actual):
    if "stone" in actual:
        return all(tuple(point) in actual["stone"] for point in data["corners"])
    if "brick" in actual:
        cubes = actual["brick"]
        ends = {(x, 1, z) for z, pair in enumerate(data["x_ranges"]) for x in pair}
        summit = {(2, y, 2) for y in range(3)}
        return ends | summit <= cubes and all(
            z == 0 or (x, y, z - 1) in cubes for x, y, z in cubes)

    wall, roof = actual["wall"], actual["roof"]
    occupied = wall | roof
    clear = [data["doorway_xy"]] + [[x, 1] for x in range(1, 4)]
    return (all((x, y, z) not in occupied for x, y in clear for z in range(2))
            and all((x, y, z) in wall for x, y in data["jambs_xy"] for z in range(2))
            and all(z != 1 or (x, y, 0) in wall for x, y, z in wall)
            and all((x, 0, 2) in roof for x in range(5)))


def iou(actual, target):
    """Return the numeric score and an exact inclusive threshold decision."""
    hits, total = len(actual & target), len(actual | target)
    return (hits / total, 10 * hits >= 9 * total) if total else (0.0, False)


def grade(task, answer):
    data = task["input"]
    try:
        actual = _read(data, answer)
    except ValueError:
        return dict(passed=False, reason="invalid_cubes", metrics={})
    metrics = {}
    covered = True
    for name, target in _target(data).items():
        cells = actual[name]
        score, ok = iou(cells, target)
        metrics[name + "_volume_iou"] = score
        covered &= ok
        for axis, view in enumerate(("front", "side")):
            score, ok = iou(_project(cells, axis), _project(target, axis))
            metrics[f"{name}_{view}_iou"] = score
            covered &= ok
    critical = _critical(data, actual)
    metrics["critical"] = critical
    reason = "critical_cube" if not critical else "ok" if covered else "low_iou"
    return dict(passed=critical and covered, reason=reason, metrics=metrics)


def controls(task):
    """Encode independent examples as horizontal slices, bottom first."""
    layers, mistake = {
        1: ([["sssss", "sssss"]] * 2, [0, 0, 0]),
        2: ([["bbbbb"] * 3, [".bbb."] * 3, ["..b.."] * 3], [2, 0, 1]),
        3: ([["ww.ww", "w...w", "wwwww"]] * 2 + [["rrrrr"] * 3], [2, 0, 2]),
    }[task["level"]]
    valid = {name: [[x, y, z] for z, layer in enumerate(layers)
                    for y, row in enumerate(layer) for x, ch in enumerate(row)
                    if ch == name[0]] for name in task["input"]["materials"]}
    invalid = {name: [p.copy() for p in points if p != mistake] for name, points in valid.items()}
    return valid, invalid
