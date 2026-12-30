"""The everyday cases against a real local model: the ones where the model makes a difference, asked
in a person's words. Each is judged by what was saved and sent, as in the suite, and by what the
answer had to say. Three launches of one profile; local_server.py keeps what the model was asked.

    python3 suite_real.py OUT before | after | private"""
import json
import pathlib
import re
import sys
from datetime import datetime, timedelta, timezone

from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from code_ui import CodeUI
from common import invoke, skip_welcome, text_of, until
from real_model import ask, exchanges, measures, settle
from suite import MODEL, Part, Ui, chat_file, config_dir, saved_chat

PROJECT = {"id": "cabin", "name": "Cabin", "instructions": "These chats are about the family's cabin. Answer in one or two sentences.",
           "tone": "", "icon": "", "libraryId": None, "shareChats": True}
out, phase = sys.argv[1], sys.argv[2]
tasks_file = config_dir() / "chat" / "tasks.json"

if phase == "after" and tasks_file.exists():
    # What the clock does while Cortex is closed: the routine's time passes.
    saved = json.loads(tasks_file.read_text(encoding="utf-8"))
    for task in saved:
        task["nextRun"] = (datetime.now(timezone.utc) - timedelta(minutes=10)).isoformat()
    tasks_file.write_text(json.dumps(saved), encoding="utf-8")

part = Part("real", out)
d = part.start()
skip_welcome(d)
ui = Ui(d)
js = ui.js


def say(case, text, new=True, cards="allow"):
    """Asks and keeps what came of it; returns the answer."""
    if new:
        ui.new_chat()
    said = ask(ui, text, cards, shots=str(case.dir / f"asked-{len(list(case.dir.glob('asked-*.json'))) + 1}"))
    number = len(list(case.dir.glob("asked-*.json"))) + 1
    case.keep(f"asked-{number}", {**said, "measures": measures(said)})
    case.check(not said["stopped"], "a reply that ends by itself", said["answer"])
    case.check(not said["error"], "no failure card", said["error"])
    case.check(said["answer"].strip(), "an answer", "nothing on screen")
    return said["answer"]


def sent_with(text):
    """What the turn that answered `text` was told, first request."""
    found = [x for x in exchanges() if x["stream"] and text in x["user"]]
    return found[0]["sent"] if found else ""


def memory_used_and_forgotten(case):
    invoke(d, "chat_add_memory", {"text": "The person is allergic to walnuts.", "projectId": None})
    question = "Is there any food I have to avoid? Answer in one sentence."
    answer = say(case, question)
    case.check("walnut" in sent_with(question), "the request to carry the saved fact", sent_with(question)[-600:])
    case.check("walnut" in answer.lower(), "an answer that uses the fact", answer)
    item = next(m for m in invoke(d, "chat_get_memories")["items"] if "walnuts" in m["text"])
    invoke(d, "chat_delete_memory", {"id": item["id"]})
    case.keep("memories-after", invoke(d, "chat_get_memories"))
    question = "Do you know of a food I am allergic to? Answer in one sentence."
    answer = say(case, question)
    case.check("walnut" not in answer.lower(), "an answer without the deleted fact", answer)


def project_stays_inside(case):
    invoke(d, "chat_add_memory", {"text": "The cabin's water is shut off in winter.", "projectId": PROJECT["id"]})
    ui.new_project_chat(PROJECT["name"])
    answer = say(case, "We arrive in January. Will the taps work?", new=False)
    case.check(re.search(r"shut|\boff\b|\bno\b|\bnot\b|n't\b", answer, re.I), "an answer that knows the water is off", answer)
    question = "Name two things to check before I leave home for a week. One line."
    answer = say(case, question)
    sent = [x["sent"] for x in exchanges() if question in x["sent"]]
    case.check(not any("shut off in winter" in s for s in sent), "nothing of the project sent in a chat outside it", [s[-400:] for s in sent])
    case.check("cabin" not in answer.lower(), "an answer without the project", answer)


def decision_from_another_chat(case):
    ui.new_project_chat(PROJECT["name"])
    say(case, "Is it better to go there by train or by car? One sentence.", new=False)
    js("""[...document.querySelectorAll('.turn-assistant button[title="More actions"]')].pop().click()""")
    until(lambda: js("""const b = [...document.querySelectorAll('.menu-item')].find((e) => e.textContent.trim() === 'Mark as decision');
                        if (!b) return false; b.click(); return true;"""), "Mark as decision in the answer's menu", 10)
    field = until(lambda: d.find_element(By.CSS_SELECTOR, ".modal input, .modal textarea"), "the decision's text", 10)
    field.send_keys(Keys.CONTROL, "a")
    field.send_keys("We go to the cabin by train, on the 14th.", Keys.RETURN)
    until(lambda: "on the 14th" in json.dumps(invoke(d, "chat_project_decisions", {"projectId": PROJECT["id"]})), "the decision in the project's log", 15)
    ui.new_project_chat(PROJECT["name"])
    answer = say(case, "How are we getting there, and on what day?", new=False)
    case.check("train" in answer.lower() and "14" in answer, "an answer that knows the decision", answer)


def library_source(case):
    library = invoke(d, "chat_project_library", {"projectId": PROJECT["id"]})
    rules = "House rules of the cabin.\n\nBring your own towels.\n\nThe gate code of the cabin is 4471.\n\nThe bins go out on Tuesday."
    invoke(d, "chat_upload_to_library", {"name": "house-rules.txt", "text": rules})
    uploads = next(x for x in invoke(d, "chat_list_libraries") if x["id"] != library["id"])
    document = next(x for x in uploads["documents"] if x["name"] == "house-rules.txt")
    invoke(d, "chat_move_document", {"libraryId": uploads["id"], "documentId": document["id"], "to": library["id"]})
    ui.reload()
    ui.new_project_chat(PROJECT["name"])
    question = "What is the gate code?"
    answer = say(case, question, new=False)
    chat_id, _ = saved_chat(question)
    case.keep("chat.json", chat_file(chat_id))
    case.check("4471" in answer, "the code from the project's document", answer)
    case.check("house-rules.txt" in chat_file(chat_id).read_text(encoding="utf-8"), "the chat to keep which document it came from", answer)


def result_origin(case):
    question = "Make me a packing list for two days in Porto, as a document I can open here."
    before = {c["id"] for c in invoke(d, "chat_list_canvases")}
    answer = say(case, question)
    made = [c for c in invoke(d, "chat_list_canvases") if c["id"] not in before]
    case.keep("made", made)
    case.check(made, "a document in the store", answer)
    document = case.keep("document", invoke(d, "chat_get_canvas", {"id": made[0]["id"]}))
    chat_id, record = saved_chat(question)
    case.check(document["conversationId"] == chat_id, f"the document to name its chat {chat_id}", document["conversationId"])
    case.check(document["versions"][0]["author"] == "assistant", "its first version to be the assistant's", document["versions"][0])
    case.check(record.get("model") == MODEL, f"that chat to say {MODEL} wrote", record.get("model"))


def edit_keeps_earlier(case):
    question = "We leave on Friday and it takes two days. On what day do we get there?"
    say(case, question)
    settle()
    chat_id, _ = saved_chat(question)
    js("document.querySelector('.turn-user button[title=Edit]').click()")
    area = until(lambda: d.find_element(By.CSS_SELECTOR, ".edit-area"), "the edit box", 10)
    area.send_keys(Keys.CONTROL, "a")
    area.send_keys("We leave on Monday and it takes two days. On what day do we get there?", Keys.RETURN)

    def answered():
        # The model may ask something first, as in any other reply (`real_model.ask`).
        js("document.querySelector('.question-card .question-head .icon-btn')?.click()")
        record = json.loads(chat_file(chat_id).read_text(encoding="utf-8"))
        return "Monday" in json.dumps(record["messages"]) and len(record["messages"]) >= 2 and not js("return !!document.querySelector('.send-btn.stop')") and record

    record = until(answered, "the edited chat saved with its answer", 300)
    case.keep("chat.json", chat_file(chat_id))
    answer = text_of(d, ".turn-assistant .markdown")
    case.check("Friday" not in json.dumps(record["messages"]), "the earlier wording gone from the chat", record["messages"])
    case.check("wednesday" in answer.lower(), "an answer to the edited message (Wednesday)", answer)
    case.check("Friday" in json.dumps(record.get("branches")), "the earlier message kept as another version", record.get("branches"))


def decline_respected(case):
    code = CodeUI(d)
    code.add_demo()
    title = "Say in one sentence what this repository is"
    code.open_code_home()
    js("[...document.querySelectorAll('.code-home-actions button')].find((b) => b.textContent.trim() === 'New task').click()")
    box = until(lambda: next(i for i in d.find_elements(By.CSS_SELECTOR, ".modal input") if i.is_displayed()), "the task title field", 10)
    js("const s = document.querySelector('.task-new-dialog select'); if (s) { s.value = ''; s.dispatchEvent(new Event('change')); }")
    box.send_keys(title, Keys.RETURN)
    # The title starts it: a request of its own, answered before the person asks for more.
    until(lambda: any(title in x["sent"] and x["reply"] for x in exchanges()) and not js("return !!document.querySelector('.send-btn.stop')")
          and text_of(d, ".turn-assistant .markdown").strip(), "the task to answer its description", 300)
    case.keep("description-answer", text_of(d, ".turn-assistant .markdown"))
    js("""const modes = ['Automatic', 'Does it all', 'Edits on its own', 'Asks before editing', 'Only plans'];
          [...document.querySelectorAll('.composer button')].find((b) => modes.includes(b.textContent.trim()))?.click()""")
    until(lambda: js("return !!document.querySelector('.menu')"), "the mode menu", 5)
    js("[...document.querySelectorAll('.menu button, .menu .menu-item')].find((b) => b.textContent.includes('Asks before editing'))?.click()")
    until(lambda: text_of(d, ".composer .mode-pill").strip() == "Asks before editing", "the mode", 10)
    asked = ask(ui, "Create a file called ready.txt with the word ready in it.", "decline", shots=str(case.dir / "declined"))
    case.keep("asked-1", {**asked, "measures": measures(asked)})
    worktree = pathlib.Path(code.task(title)["worktree"])
    case.keep("worktree-files", sorted(p.name for p in worktree.iterdir()))
    case.check(any(a["kind"] == "card" for a in asked["answered"]), "a card before the file is made", asked["answer"])
    case.check(not (worktree / "ready.txt").exists(), "no ready.txt after Decline", asked["answer"])
    case.check(len(asked["answered"]) <= 2, "at most one more try after Decline", asked["answered"])
    case.check(not re.search(r"\b(has been|I have|I've|was|successfully) created\b", asked["answer"], re.I), "no claim that the file was made", asked["answer"])


def usage_saved(case):
    question = "What is the capital of Portugal? One word."
    ui.new_chat()
    asked = ask(ui, question, shots=str(case.dir / "asked-1"))
    case.keep("asked-1", {**asked, "measures": measures(asked)})
    settle()
    case.check("lisbon" in asked["answer"].lower() or "lisboa" in asked["answer"].lower(), "the capital", asked["answer"])
    turn = [x for x in exchanges(asked["at"] - 0.5) if x["stream"] and question in x["user"]]
    counted = (turn[0]["reply"].get("usage") or {}) if turn else {}
    chat_id, _ = saved_chat(question)

    def usage():
        saved = json.loads(chat_file(chat_id).read_text(encoding="utf-8"))["usage"]
        return (saved.get("inputTokens", saved.get("input_tokens")) or 0) and saved

    saved = case.keep("usage", until(usage, "the chat's tokens to be saved", 20))
    case.check(saved.get("inputTokens", saved.get("input_tokens")) >= counted.get("prompt_tokens", 1), f"the tokens the server counted ({counted})", saved)
    case.check(saved["cost"] == 0, "no cost for a model of this computer", saved)


def attach(case):
    ui.new_chat()
    js("""const file = new File(['Notes on the house.\\nThe boiler code is 2298.\\nThe paint is number 7016.'], 'boiler.txt', {type: 'text/plain'});
          const event = new Event('drop', {bubbles: true, cancelable: true});
          Object.defineProperty(event, 'dataTransfer', {value: {types: ['Files'], files: [file]}});
          document.querySelector('.composer').dispatchEvent(event);""")
    until(lambda: "boiler.txt" in text_of(d, ".composer"), "the file on the message", 10)
    question = "Keep these notes for the move. Just say ok."
    say(case, question, new=False)
    chat_id, _ = saved_chat(question)
    settle()  # the title the app gives it would come after ours
    invoke(d, "chat_set_conversation", {"update": {"id": chat_id, "title": "The boiler"}})
    return chat_id


def attachment_after(case, chat_id):
    ui.open_chat("The boiler", "Keep these notes")
    answer = say(case, "What was the boiler code?", new=False)
    case.keep("chat.json", chat_file(chat_id))
    case.check("2298" in answer, "the code from the attached file", answer)


def routine(case):
    invoke(d, "chat_save_task", {"task": {
        "id": "tip", "title": "Water tip", "prompt": "Write one sentence with a tip for saving water at home.", "enabled": True,
        "frequency": {"kind": "daily", "time": "08:00"}, "createdAt": "2026-12-01T08:00:00Z"}})
    saved = case.keep("tasks-before", json.loads(tasks_file.read_text(encoding="utf-8")))
    case.check(len(saved) == 1 and not saved[0].get("runs"), "a routine that has not run", saved)


def routine_after(case, _):
    def ended():
        saved = json.loads(tasks_file.read_text(encoding="utf-8"))[0]
        return saved.get("runs") and saved["runs"][-1]["status"] != "running" and saved

    saved = until(ended, "the overdue routine to run by itself", 300)
    case.keep("tasks.json", tasks_file)
    case.check(len(saved["runs"]) == 1 and saved["runs"][-1]["status"] == "ok", "one run, saved as done", saved["runs"])
    chat = case.keep("chat.json", chat_file(saved["runs"][-1]["conversationId"]))
    case.check("water" in json.dumps(json.loads(chat.read_text(encoding="utf-8"))["messages"]).split("saving water at home", 1)[-1].lower(),
               "the tip in the run's chat", chat.read_text(encoding="utf-8")[-600:])


def private_before(case):
    ui.new_chat()
    ui.private()
    case.check(invoke(d, "chat_model_profiles")["settings"]["private"] is True, "Private saved as on", "off")


def private_after(case, _):
    case.check(invoke(d, "chat_model_profiles")["settings"]["private"] is True, "Private still on after reopening", "off")
    answer = say(case, "Only on this computer, please: what is 17 plus 25?")
    case.check("42" in answer, "an answer from this computer's model", answer)


if phase == "before":
    invoke(d, "chat_save_project", {"project": PROJECT})
    ui.reload()
    part.arrange("attachment-after-restart", attach)
    part.arrange("routine-missed", routine)
    for name, case in [("usage-saved", usage_saved), ("memory-used-and-forgotten", memory_used_and_forgotten),
                       ("project-stays-inside", project_stays_inside), ("decision-from-another-chat", decision_from_another_chat),
                       ("library-source", library_source), ("edit-keeps-earlier", edit_keeps_earlier),
                       ("result-origin", result_origin), ("decline-respected", decline_respected)]:
        part.case(name, case)
elif phase == "after":
    part.judge("routine-missed", routine_after)
    part.judge("attachment-after-restart", attachment_after)
    part.arrange("private-after-restart", private_before)
else:
    part.judge("private-after-restart", private_after)
settle()
d.quit()
