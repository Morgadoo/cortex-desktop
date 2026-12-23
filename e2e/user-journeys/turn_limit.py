"""One cost stop across two Linux app processes, then one explicit Continue."""
import json
import os
import subprocess
import sys
from pathlib import Path

from code_ui import CodeUI
from common import click_text, connect, invoke, screenshot, text_of, until
from mock_model import COST_FOLLOW_UP, COST_REPLY

TITLE = "Review the travel checklist"
NOTICE = "Cost limit reached ($1.00; spent $1.50)"
PREVIEW = "Continue: up to 30 steps."
# This handoff lives in the disposable profile, never in the published screenshots/logs.
RECORD = Path.home() / "turn-limit.json"


def limits(d, cents, steps):
    settings = invoke(d, "chat_task_settings")
    settings["turnLimits"].update(maxCostCents=cents, maxSteps=steps, maxMinutes=0, onLimit="stop")
    saved = invoke(d, "chat_task_set_settings", {"settings": settings})
    assert saved["turnLimits"] == settings["turnLimits"], "turn limits were not saved"


def identity(task):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=task["worktree"], text=True, timeout=10).strip()

    assert not git("status", "--porcelain"), "the task changed the worktree"
    return {"task": task["id"], "chat": task["conversations"][0], "worktree": task["worktree"],
            "branch": task["branch"], "head": git("rev-parse", "HEAD")}


def conversation(d, chat):
    return invoke(d, "chat_get_conversation", {"id": chat, "before": None})


def stopped(ui, original, reopened=False):
    until(lambda: ui.badges().get(TITLE) == "Needs you", "the waiting task badge", 10)
    until(lambda: NOTICE in text_of(ui.d, "body"), "the original cost cap and spend", 10)
    if reopened:
        until(lambda: PREVIEW in text_of(ui.d, "body"), "the new step-only Continue preview", 10)
    task = ui.task(TITLE)
    assert identity(task) == original, "the task, chat, worktree or revision changed"
    assert task["lastRun"]["limit"] == "cost", "wrong task stop reason"
    view = conversation(ui.d, original["chat"])
    assert view["limitStop"]["limit"] == "cost" and view["stopKey"], "missing resumable cost stop"
    return task["lastRun"]


def first(ui, shot):
    ui.add_demo()
    limits(ui.d, 100, 20)
    ui.new_task(TITLE)
    ui.open_task(TITLE)
    # Creating the task started it: its description was answered before the message that stops.
    start = until(lambda: ui.task(TITLE).get("lastRun"), "the answer to the task's description", 35)
    assert start["runId"] and not start.get("limit"), "the description did not end as an ordinary run"
    original = identity(ui.task(TITLE))
    ui.send("[mock:cost] Review the checklist before making any changes.")
    until(lambda: ui.task(TITLE)["lastRun"]["runId"] != start["runId"], "the stopped task result", 35)
    last = stopped(ui, original)
    shot("before")
    # Change both settings before relaunch. Only the next turn should pick them up.
    limits(ui.d, 0, 30)
    RECORD.write_text(json.dumps({"original": original, "startId": start["runId"], "runId": last.get("runId"),
                                  "conversationId": last.get("conversationId")}))


def overviews(ui, shot):
    today = until(lambda: ui.js("""return [...document.querySelectorAll('.today-section')]
        .find(s => s.innerText.toLowerCase().includes('needs you') && s.innerText.includes(arguments[0]))?.innerText""",
        TITLE), "the task waiting on Today", 15)
    shot("today")
    ui.open_code_home()
    until(lambda: TITLE in ui.badges(), "the task after restart", 15)
    columns = ui.board()
    board = text_of(ui.d, ".board-column.needsYou")
    shot("board")
    ui.open_activity()
    until(lambda: TITLE in text_of(ui.d, ".activity-page"), "the task in Activity", 10)
    # Capture the regression even on a build that predates the new attempt fields.
    shot("activity")
    rows = ui.js("""return [...document.querySelectorAll('.activity-page .activity-row')].map(r => [
        r.closest('.activity-group').querySelector('.activity-heading span').textContent,
        r.querySelector('.activity-title strong').textContent, r.innerText]);""")
    # This profile has one task with two attempts: the stop, and its description, which ended. The task
    # is one row and the earlier attempt is inside it. A duplicate may use the prompt as its title.
    assert [r[:2] for r in rows] == [["Needs you", TITLE]], f"rows: {[r[:2] for r in rows]}"
    activity = rows[0][2]
    assert "Completed" not in activity and "1 earlier reply" in activity, activity
    ui.js("document.querySelector('.activity-page .activity-earlier summary').click()")
    earlier = until(lambda: ui.js("return [...document.querySelectorAll('.activity-page .activity-earlier-row')].filter(r => r.offsetHeight).map(r => r.innerText)"),
                    "the earlier attempt", 5)
    assert len(earlier) == 1 and "Completed" in earlier[0], earlier
    shot("activity-earlier")
    assert columns.get("needsYou") == [TITLE] and sum(c.count(TITLE) for c in columns.values()) == 1
    for surface, text in (("Today", today), ("board", board), ("Activity", activity)):
        assert "cost" in text.lower(), f"{surface} did not explain the cost stop"


def attempts(chat):
    # chat_live_runs excludes the current process. Count both launches in the disposable
    # registry, not HTTP requests: one turn can issue several requests.
    root = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.morgadoo.cortex-desktop" / "chat" / "live-runs"
    records = (json.loads(path.read_text()) for path in root.glob("*/run.json"))
    return [(r["id"], r["state"]) for r in records
            if r["origin"] == "app" and r.get("conversationId") == chat]


def reopened(ui, shot):
    record = json.loads(RECORD.read_text())
    original, start_id, first_id = record["original"], record["startId"], record["runId"]
    chat = original["chat"]
    overviews(ui, shot)
    ui.open_code_home()
    until(lambda: TITLE in ui.badges(), "the task in Code", 10)
    ui.open_task(TITLE)
    last = stopped(ui, original, reopened=True)
    shot("reopened")
    assert first_id and last["runId"] == first_id, "the stopped attempt changed on restart"
    assert record["conversationId"] == last["conversationId"] == chat, "wrong saved conversation"
    before = [(start_id, "done"), (first_id, "stopped")]
    assert sorted(attempts(chat)) == sorted(before), "expected only the description's run and the stopped one"

    click_text(ui.d, "Continue", ".error-card")
    until(lambda: COST_REPLY in text_of(ui.d, ".turn-assistant .markdown") and
          ui.badges().get(TITLE) == "Completed", "the continued task to finish", 30)
    task = ui.task(TITLE)
    assert identity(task) == original, "Continue changed the task, chat, worktree or revision"
    last = task["lastRun"]
    saved = conversation(ui.d, chat)
    assert not last.get("limit") and not saved.get("limitStop"), "stop still active"
    replies = [part["text"] for turn in saved["turns"] if turn["role"] == "assistant"
               for part in turn["parts"] if part["kind"] == "text"]
    assert sum(text.count(COST_REPLY) for text in replies) == 1, "expected one saved answer"
    until(lambda: COST_FOLLOW_UP in text_of(ui.d, ".follow-ups"), "a separate follow-up suggestion", 10)
    assert text_of(ui.d, "body").count(COST_REPLY) == 1, "expected one visible answer"
    assert last["conversationId"] == chat and last["runId"] and last["runId"] != first_id
    expected = [*before, (last["runId"], "done")]
    until(lambda: sorted(attempts(chat)) == sorted(expected), "one new completed app run beside the earlier two", 10)
    shot("continued")


def main(out, phase):
    d = connect()

    def shot(name):
        screenshot(d, out / f"turn-limit-{name}.png")

    try:
        {"first": first, "reopened": reopened}[phase](CodeUI(d), shot)
        print(f"pass  turn-limit: {phase}", flush=True)
    except Exception:
        print(f"FAIL  turn-limit: {phase}", flush=True)
        shot(f"failure-{phase}")
        raise
    finally:
        d.quit()


if __name__ == "__main__":
    main(Path(sys.argv[1]), sys.argv[2])
