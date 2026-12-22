"""Canonical routes on small four-neighbour grids."""

from collections import deque


_MOVES = {"U": (-1, 0), "D": (1, 0), "L": (0, -1), "R": (0, 1)}


def tasks():
    cases = [
        (["...G", "....", "S..."], ""),
        (["..#..", "S.#.G", "..#..", "....."], ""),
        (["S.B..A", ".#..#.", "......", ".##.#.", "C...G."], "ABC"),
    ]
    prompt = (
        "Return one JSON string containing only U, D, L, R moves. Start at S. "
        "Each move goes one cell up, down, left or right respectively. Rows run "
        "top to bottom and columns left to right. Stay inside the grid and avoid "
        "# walls. Dots are open. Visit the letters in checkpoints in order before "
        "entering G. Entering a later checkpoint early is forbidden. You may "
        "revisit any cleared checkpoint or open cell, including S. Stop on first "
        "entry to G. Only the shortest legal route passes. Break ties at the "
        "first differing move, preferring U, then D, then L, then R."
    )
    return [
        {"id": f"robot-{level}", "level": level, "domain": "robot",
         "prompt": prompt, "input": {"grid": grid, "checkpoints": order}}
        for level, (grid, order) in enumerate(cases, 1)
    ]


def _step(data, state, move):
    grid, order = data["grid"], data["checkpoints"]
    row, col, cleared = state
    dr, dc = _MOVES[move]
    row, col = row + dr, col + dc
    if not (0 <= row < len(grid) and 0 <= col < len(grid[0])):
        return None
    cell = grid[row][col]
    if cell == "#" or (cell == "G" and cleared < len(order)):
        return None
    if cell in order:
        index = order.index(cell)
        if index > cleared:
            return None
        if index == cleared:
            cleared += 1
    return row, col, cleared


def _shortest(data, start):
    # FIFO expansion in priority order keeps the first shortest prefix per state.
    queue = deque([(start, "")])
    seen = {start}
    while queue:
        state, path = queue.popleft()
        if data["grid"][state[0]][state[1]] == "G":
            return path
        for move in _MOVES:
            target = _step(data, state, move)
            if target is not None and target not in seen:
                seen.add(target)
                queue.append((target, path + move))
    raise ValueError("Unreachable goal")


def grade(task, answer):
    data = task["input"]
    grid = data["grid"]
    start = next((r, row.index("S"), 0) for r, row in enumerate(grid) if "S" in row)
    route = _shortest(data, start)
    metrics = {"shortest": len(route)}

    def fail(reason):
        return {"passed": False, "reason": reason, "metrics": metrics}

    if type(answer) is not str or len(answer) != len(route):
        return fail("Expected a shortest-length move string")
    state = start
    for move in answer:
        if move not in _MOVES or grid[state[0]][state[1]] == "G":
            return fail("Invalid move")
        state = _step(data, state, move)
        if state is None:
            return fail("Illegal step")
    if grid[state[0]][state[1]] != "G":
        return fail("Goal missed")
    if answer != route:
        return fail("Wrong tie break")
    return {"passed": True, "reason": "Correct", "metrics": metrics}


def controls(task):
    return {
        1: ("UURRR", "RRRUU"),
        2: ("DDRRRUUR", "DDRRUURR"),
        3: ("DDRRURURRLLLDDLLDDRRRR", "RRDDRRRUULLLDDLLDDRRRR"),
    }[task["level"]]
