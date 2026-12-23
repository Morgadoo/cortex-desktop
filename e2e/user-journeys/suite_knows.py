"""The everyday suite, part `knows`: what Cortex was told or made, where it keeps it and where it
sends it. One launch; the cases use their own chats and markers, and the test vault is made in the
run's throwaway home.

    python3 suite_knows.py OUT"""
import json
import os
import pathlib
import subprocess
import sys
import time

from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.by import By
from selenium.webdriver.common.keys import Keys

from common import click_text, invoke, text_of, until
from suite import Part, Ui, chat_file, config_dir, requests_with, saved_chat, turn_request

PROJECT = {"id": "cabin", "name": "Cabin", "instructions": "Answer about the cabin only. INSTR-7731",
           "tone": "", "icon": "", "libraryId": None, "shareChats": True}
# USD per million tokens, high enough that the test model's ten tokens make a visible cost.
PRICE = {"input": 1000.0, "output": 2000.0}
vault = pathlib.Path(os.environ["HOME"]).resolve() / "TestVault"

part = Part("knows", sys.argv[1])
d = part.start()
ui = Ui(d)
js = ui.js
invoke(d, "chat_save_project", {"project": PROJECT})
ui.reload()


def memories():
    return json.loads((config_dir() / "chat" / "memories.json").read_text(encoding="utf-8"))


def cost_saved(case):
    invoke(d, "chat_set_model_price", {"reference": "openai/test-model", "price": PRICE})
    before = invoke(d, "chat_usage_month")["cost"]
    ui.new_chat()
    ui.send("What does this cost? COST-5521")
    chat_id, _ = saved_chat("COST-5521")

    def counted():
        usage = json.loads(chat_file(chat_id).read_text(encoding="utf-8"))["usage"]
        return usage["output_tokens" if "output_tokens" in usage else "outputTokens"] and usage

    usage = case.keep("usage", until(counted, "the chat's tokens to be saved", 20))
    case.keep("chat.json", chat_file(chat_id))
    tokens = (usage.get("inputTokens", usage.get("input_tokens")), usage.get("outputTokens", usage.get("output_tokens")))
    expected = (tokens[0] * PRICE["input"] + tokens[1] * PRICE["output"]) / 1e6
    case.check(expected > 0 and abs(usage["cost"] - expected) < 1e-9,
               f"the saved chat to cost USD {expected:.4f} for {tokens} tokens", usage)
    month = case.keep("month", invoke(d, "chat_usage_month"))
    case.check(month["cost"] - before >= expected - 1e-9,
               f"the month's cost to grow by at least USD {expected:.4f} from {before:.4f}", month)


def result_origin(case):
    ui.new_chat()
    ui.send("Make me the list. ORIGIN-9012 [mock:document]", "packing list")
    chat_id, record = saved_chat("ORIGIN-9012")
    entry = until(lambda: next((c for c in invoke(d, "chat_list_canvases") if c["title"] == "Packing list"), None),
                  "the document in the store", 20)
    document = case.keep("document", invoke(d, "chat_get_canvas", {"id": entry["id"]}))
    case.keep("chat.json", chat_file(chat_id))
    case.check(document["conversationId"] == chat_id, f"the saved document to name its chat {chat_id}", document["conversationId"])
    case.check(document["versions"][0]["author"] == "assistant", "its first version to be the assistant's",
               document["versions"][0])
    case.check(record.get("model") == "openai/test-model", "that chat to say which model wrote", record.get("model"))


def memory_used_and_forgotten(case):
    fact = "The person is allergic to walnuts. MEM-3318"
    invoke(d, "chat_add_memory", {"text": fact, "projectId": None})
    ui.new_chat()
    ui.send("What could I bake? ASK-BAKE-1")
    case.keep("memories-before", memories())
    sent = case.keep("sent-before", turn_request("ASK-BAKE-1"))
    case.check("MEM-3318" in sent, "a new chat's request to carry the saved fact", sent)
    item = next(m for m in invoke(d, "chat_get_memories")["items"] if "MEM-3318" in m["text"])
    invoke(d, "chat_delete_memory", {"id": item["id"]})
    saved = case.keep("memories-after", memories())
    case.check("MEM-3318" not in json.dumps(saved), "the deleted fact to be gone from the memory file", saved)
    ui.new_chat()
    ui.send("And for dinner? ASK-DINNER-2")
    sent = case.keep("sent-after", turn_request("ASK-DINNER-2"))
    case.check("MEM-3318" not in sent, "a new chat's request without the deleted fact", sent)


def project_stays_inside(case):
    invoke(d, "chat_add_memory", {"text": "The cabin's water is shut in winter. FACT-6604", "projectId": PROJECT["id"]})
    ui.new_project_chat(PROJECT["name"])
    ui.send("What should I check there? ASK-IN-1")
    inside = case.keep("sent-inside", turn_request("ASK-IN-1"))
    case.check("INSTR-7731" in inside and "FACT-6604" in inside,
               "the project chat's request to carry the project's instructions and fact", inside)
    ui.new_chat()
    ui.send("What should I check today? ASK-OUT-2")
    turn_request("ASK-OUT-2")
    outside = case.keep("sent-outside", [r["sent"] for r in requests_with("ASK-OUT-2")])
    case.check(not any("INSTR-7731" in s or "FACT-6604" in s for s in outside),
               "nothing of the project in the requests of a chat outside it", outside)


def decision_from_another_chat(case):
    ui.new_project_chat(PROJECT["name"])
    ui.send("Train or car? ASK-TRAVEL-1")
    first, _ = saved_chat("ASK-TRAVEL-1")
    js("""[...document.querySelectorAll('.turn-assistant button[title="More actions"]')].pop().click()""")
    until(lambda: js("""const b = [...document.querySelectorAll('.menu-item')].find((e) => e.textContent.trim() === 'Mark as decision');
                        if (!b) return false; b.click(); return true;"""), "Mark as decision in the answer's menu", 10)
    field = until(lambda: d.find_element(By.CSS_SELECTOR, ".modal input, .modal textarea"), "the decision's text", 10)
    field.send_keys(Keys.CONTROL, "a")
    field.send_keys("We go to the cabin by train. DEC-4402", Keys.RETURN)
    view = until(lambda: (v := invoke(d, "chat_project_decisions", {"projectId": PROJECT["id"]})) and "DEC-4402" in json.dumps(v) and v,
                 "the decision in the project's log", 15)
    case.keep("decisions", view)
    decision = next(x for x in view["decisions"] if "DEC-4402" in x["text"])
    case.check(first in json.dumps(decision), f"the decision to keep the chat it was taken in ({first})", decision)
    ui.new_project_chat(PROJECT["name"])
    ui.send("What do I still need to book? ASK-BOOK-2")
    sent = case.keep("sent-next-chat", turn_request("ASK-BOOK-2"))
    case.check("DEC-4402" in sent, "the project's next chat to be told the decision", sent)


def library_source(case):
    library = invoke(d, "chat_project_library", {"projectId": PROJECT["id"]})
    invoke(d, "chat_upload_to_library", {"name": "house-rules.txt", "text": "The gate code of the cabin is 4471-GATE."})
    uploads = next(x for x in invoke(d, "chat_list_libraries") if x["id"] != library["id"])
    document = next(x for x in uploads["documents"] if x["name"] == "house-rules.txt")
    invoke(d, "chat_move_document", {"libraryId": uploads["id"], "documentId": document["id"], "to": library["id"]})
    ui.reload()
    ui.new_project_chat(PROJECT["name"])
    ui.send("What is the gate code of the cabin? [mock:library]", "I looked in the library")
    chat_id, record = saved_chat("What is the gate code of the cabin?")
    case.keep("chat.json", chat_file(chat_id))
    text = json.dumps(record["messages"], ensure_ascii=False)
    case.check("4471-GATE" in text and "house-rules.txt" in text,
               "the saved chat to hold the passage it read and the document's name", text)


def press(*keys):
    ActionChains(d).send_keys(*keys).perform()
    time.sleep(0.2)


def xdo(*args):
    return subprocess.run(["xdotool", *args], capture_output=True, text=True).stdout.strip()


def accept_folder():
    """The system's folder dialog, accepted with X events: it opens on the home folder, and
    "Open" takes the folder shown."""
    until(lambda: xdo("search", "--onlyvisible", "--name", "^Select Folder$"), "the folder dialog", 15)
    time.sleep(1)
    xdo("key", "alt+Home")
    time.sleep(1)
    xdo("key", "alt+o")
    until(lambda: not xdo("search", "--onlyvisible", "--name", "^Select Folder$"), "the folder dialog to close", 10)


def vault_note(case):
    ui.nav("library")
    until(lambda: js("return !!document.querySelector(\".library-tabs [data-tab='notes']\")"), "the Library", 20)
    js("document.querySelector(\".library-tabs [data-tab='notes']\").click()")
    until(lambda: "Create vault" in text_of(d, ".notes-page"), "Notes", 20)
    click_text(d, "Create vault", ".notes-page")
    name = until(lambda: d.find_element(By.CSS_SELECTOR, ".modal input"), "the vault's name", 10)
    name.send_keys(vault.name, Keys.RETURN)
    accept_folder()
    until(vault.is_dir, "the vault's folder made", 10)
    note = vault / "Garden.md"
    note.write_text("# Garden\n\nTomatoes go by the wall.\n", encoding="utf-8")
    until(lambda: "Garden" in text_of(d, ".notes-files"), "the vault's note listed", 20)
    js("[...document.querySelectorAll('.notes-files button')].find((b) => b.textContent.trim() === 'Garden').click()")
    editor = until(lambda: d.find_element(By.CSS_SELECTOR, ".notes-page .cm-content"), "the note's editor", 10)
    editor.click()
    ActionChains(d).key_down(Keys.CONTROL).send_keys(Keys.END).key_up(Keys.CONTROL).perform()
    press("Beans by the fence. NOTE-1")
    click_text(d, "Save", ".notes-page")
    until(lambda: "NOTE-1" in note.read_text(encoding="utf-8"), "what was typed in the file", 10)
    case.keep("Garden-saved.md", note)
    case.check("Tomatoes go by the wall." in note.read_text(encoding="utf-8"), "the rest of the note kept",
               note.read_text(encoding="utf-8"))
    note.write_text(note.read_text(encoding="utf-8") + "\nWritten outside. OUTSIDE-2\n", encoding="utf-8")
    time.sleep(1)
    editor = d.find_element(By.CSS_SELECTOR, ".notes-page .cm-content")
    editor.click()
    ActionChains(d).key_down(Keys.CONTROL).send_keys(Keys.HOME).key_up(Keys.CONTROL).perform()
    press(Keys.END, " and herbs. NOTE-3")
    js("[...document.querySelectorAll('.notes-page button')].find((b) => b.textContent.trim() === 'Save' && !b.disabled)?.click()")
    time.sleep(1.5)
    case.keep("Garden-after.md", note)
    case.check("OUTSIDE-2" in note.read_text(encoding="utf-8"), "the change made outside still in the file",
               note.read_text(encoding="utf-8"))


part.case("cost-saved", cost_saved)
part.case("result-origin", result_origin)
part.case("memory-used-and-forgotten", memory_used_and_forgotten)
part.case("project-stays-inside", project_stays_inside)
part.case("decision-from-another-chat", decision_from_another_chat)
part.case("library-source", library_source)
part.case("vault-note", vault_note)
d.quit()
