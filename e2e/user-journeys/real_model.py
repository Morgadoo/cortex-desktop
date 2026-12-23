"""What the journeys against a real local model share: sending as a person does while measuring what
they wait for, and reading what local_server.py kept of each request."""
import json
import os
import pathlib
import time

LIMIT = float(os.environ.get("CORTEX_REAL_LIMIT", "600"))  # seconds for one reply

# Follows one reply from the key that sends it: the first sign of thinking, the first word of the
# answer and the end, as they are on the page.
WATCH = """
window.__watch?.stop();
const w = window.__watch = { sent: 0, sign: 0, word: 0, end: 0, was: document.querySelectorAll('.turn-assistant').length };
const key = (e) => { if (e.key === 'Enter' && !e.shiftKey && !w.sent) w.sent = performance.now(); };
document.addEventListener('keydown', key, true);
const timer = setInterval(() => {
  if (!w.sent) return;
  const now = performance.now(), turns = [...document.querySelectorAll('.turn-assistant')];
  const last = turns.length > w.was || document.querySelector('.turn-assistant.live') ? turns[turns.length - 1] : null;
  const busy = !!document.querySelector('.send-btn.stop');
  if (last && !w.sign && last.innerText.trim()) w.sign = now;
  if (last && !w.word && [...last.querySelectorAll('.markdown')].some((m) => m.innerText.trim())) w.word = now;
  if (busy) { w.busy = true; w.end = 0; } else if (w.busy && !w.end) w.end = now;
}, 50);
w.stop = () => { clearInterval(timer); document.removeEventListener('keydown', key, true); };
"""
STATE = """const v = (e) => e && e.offsetParent !== null, w = window.__watch, s = (t) => t ? (t - w.sent) / 1000 : null;
const last = [...document.querySelectorAll('.turn-assistant')].pop();
return { ended: w.end ? (performance.now() - w.end) / 1000 : 0, sign: s(w.sign), word: s(w.word), seconds: s(w.end),
  card: [...document.querySelectorAll('.approval-card')].filter(v).map((e) => e.innerText).join(' | '),
  question: [...document.querySelectorAll('.question-card')].filter(v).map((e) => e.innerText).join(' | '),
  error: [...document.querySelectorAll('.error-card')].filter(v).map((e) => e.innerText).join(' | '),
  answer: last ? [...last.querySelectorAll('.markdown')].map((m) => m.innerText).join('\\n') : '' };"""


def lines():
    """The log as it is, one record per started or ended request."""
    path = pathlib.Path(os.environ["CORTEX_REAL_LOG"])
    if not path.is_file():
        return []
    found = []
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            found.append(json.loads(line))
        except ValueError:
            pass  # being written
    return found


def exchanges(since=0.0):
    """Each completion asked from `since`, with its answer under `reply` (None while it runs)."""
    asked, records = {}, lines()
    for r in records:
        if r.get("path", "").endswith("/chat/completions") and r["at"] >= since:
            asked[(r["pid"], r["n"])] = {**r, "reply": None}
    for r in records:
        if "ended" in r and (r["pid"], r["n"]) in asked:
            asked[(r["pid"], r["n"])]["reply"] = r
    return list(asked.values())


def settle(quiet=2.0, limit=180):
    """Waits until the model has had nothing to do for `quiet` seconds: what the app asks after a
    reply (the title, the next questions) is over. Returns how long that took."""
    start, still = time.time(), None
    while time.time() - start < limit:
        now = time.time()
        busy = any(x["reply"] is None and now - x["at"] < limit for x in exchanges())
        still = None if busy else still or now
        if still and now - still >= quiet:
            break
        time.sleep(0.25)
    return max(0.0, time.time() - start - quiet)


def ask(ui, text, cards="allow", shots=None, limit=LIMIT):
    """Types `text`, sends it and waits for the reply to end. An approval card gets `cards`
    ("allow" or "decline"), a question is closed; both are counted."""
    from selenium.webdriver.common.keys import Keys

    from common import screenshot, until
    d, js = ui.d, ui.js
    waited = settle()
    until(lambda: ui.box().is_displayed(), "the message box", 20)
    js(WATCH)
    start = time.time()
    ui.box().send_keys(text, Keys.RETURN)
    answered, state = [], {}
    while time.time() - start < limit:
        state = js(STATE)
        if state["card"] or state["question"]:
            kind = "card" if state["card"] else "question"
            if shots:
                screenshot(d, f"{shots}-{kind}-{len(answered) + 1}.png")
            answered.append({"kind": kind, "at": round(time.time() - start, 1), "text": state[kind]})
            if kind == "question":
                js("document.querySelector('.question-card .question-head .icon-btn')?.click()")
            else:
                js("""const all = [...document.querySelectorAll('.approval-card button')].filter((b) => b.offsetParent);
                      (arguments[0] ? all.find((b) => /^(Decline|Recusar)$/.test(b.textContent.trim())) : all.find((b) => b.classList.contains('btn-primary')))?.click()""", cards == "decline")
            time.sleep(1)
        elif state["ended"] > 1.5:
            break
        time.sleep(0.25)
    stopped = not state.get("ended")
    if stopped:
        js("document.querySelector('.send-btn.stop')?.click()")
        time.sleep(2)
        state = js(STATE)
    if shots:
        screenshot(d, f"{shots}.png")
    said = {k: state.get(k) if not isinstance(state.get(k), float) else round(state[k], 2) for k in ("sign", "word", "seconds", "answer", "error")}
    return {"asked": text, "at": start, "until": time.time(), "waited_before": round(waited, 1), **said, "answered": answered, "stopped": stopped}


def steps(asked):
    """The turn's own requests: streamed, with tools, while the reply ran."""
    return [x for x in exchanges(asked["at"] - 0.5) if x["stream"] and x["body"].get("tools") and x["at"] <= asked["until"]]


def beside(asked, until_time=None):
    """What else the app asked the model for from that message on: its title, the next questions."""
    turn = {(x["pid"], x["n"]) for x in steps(asked)}
    return [x for x in exchanges(asked["at"] - 0.5) if (x["pid"], x["n"]) not in turn and x["at"] <= (until_time or time.time())]


def gone(turn):
    """Whether the server behind local_server.py stopped under this turn: nothing to learn from it."""
    return any(x["reply"] and x["reply"]["status"] in (502, 503) or "shutting down" in str((x["reply"] or {}).get("error")) for x in turn)


def faults(turn):
    """The tool calls of a turn and what is wrong with each as it was written: a tool that was not
    offered, arguments that are not an object, a required one missing or one of another type."""
    kinds = {"string": str, "boolean": bool, "array": list, "object": dict, "integer": int, "number": (int, float)}
    found = []
    for x in turn:
        offered = {t["function"]["name"]: t["function"].get("parameters") or {} for t in x["body"]["tools"]}
        for call in (x["reply"] or {}).get("calls") or []:
            wrong = []
            schema = offered.get(call["name"])
            if schema is None:
                wrong.append("not offered")
            try:
                given = json.loads(call["arguments"] or "{}")
            except ValueError:
                given = None
            if not isinstance(given, dict):
                wrong.append("arguments are not an object")
            elif schema:
                wrong += [f"missing {name}" for name in schema.get("required") or [] if name not in given]
                for name, value in given.items():
                    want = (schema.get("properties") or {}).get(name)
                    if want is None:
                        wrong.append(f"unknown {name}")
                    elif isinstance(want.get("type"), str) and want["type"] in kinds and not isinstance(value, kinds[want["type"]]):
                        wrong.append(f"{name} is not {want['type']}")
            found.append({"tool": call["name"], "arguments": call["arguments"][:2000], "wrong": wrong})
    return found


def results(turn):
    """What each tool of the turn answered, as the next request carried it."""
    said = {}
    for x in turn:
        for m in x["body"].get("messages") or []:
            if m.get("role") == "tool":
                said[m.get("tool_call_id")] = m["content"] if isinstance(m["content"], str) else json.dumps(m["content"], ensure_ascii=False)
    return [v[:1500] for v in said.values()]


def measures(asked):
    """One reply in numbers."""
    turn = steps(asked)
    calls = faults(turn)
    done = [x["reply"] for x in turn if x["reply"]]
    timing = [r["timings"] or {} for r in done]
    total = lambda key: sum(t.get(key) or 0 for t in timing)  # noqa: E731
    return {"first_word": asked["word"], "first_sign": asked["sign"], "seconds": asked["seconds"], "steps": len(turn),
            "calls": [c["tool"] for c in calls], "malformed": [c for c in calls if c["wrong"]],
            "failed_requests": [{"status": r["status"], "error": r["error"]} for r in done if r["status"] != 200 or r["error"]],
            "first_prompt_tokens": ((done[0].get("usage") or {}).get("prompt_tokens") if done else None),
            "last_prompt_tokens": ((done[-1].get("usage") or {}).get("prompt_tokens") if done else None),
            "read_tokens": total("prompt_n"), "read_seconds": round(total("prompt_ms") / 1000, 1), "kept_tokens": total("cache_n"),
            "written_tokens": total("predicted_n"), "written_seconds": round(total("predicted_ms") / 1000, 1),
            "thinking_characters": sum(len(r["thinking"]) for r in done), "tools_offered": len(turn[0]["body"]["tools"]) if turn else 0,
            "interventions": [a["kind"] for a in asked["answered"]], "stopped": asked["stopped"], "error": asked["error"]}
