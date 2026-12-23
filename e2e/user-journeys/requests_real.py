"""A dozen ordinary requests in Portuguese, typed in the real app and answered by a real local
model. Each gets a verdict from what was saved or said, and its numbers: how many steps, which
tool calls were badly written, how long until the first word and the end. The verdicts are coarse on
purpose; the answers, pictures and requests are kept beside them to be read.

    python3 requests_real.py OUT       CORTEX_REAL_ONLY="pergunta carta" asks those alone"""
import base64
import io
import json
import os
import pathlib
import re
import sys
import time
import zipfile
from datetime import datetime, timedelta
from xml.sax.saxutils import escape

from common import connect, invoke, screenshot, text_of, until
from real_model import ask, beside, exchanges, gone, measures, results, settle, steps
from suite import Ui, chat_file, config_dir, saved_chats

here = pathlib.Path(__file__).resolve().parent
out, only = pathlib.Path(sys.argv[1]), os.environ.get("CORTEX_REAL_ONLY", "").split()
d = connect(size=(1440, 900))
d.set_window_rect(x=0, y=0, width=1440, height=900)
ui = Ui(d)
js = ui.js


def canvases():
    return invoke(d, "chat_list_canvases")


def canvas_text(entry):
    return json.dumps(invoke(d, "chat_get_canvas", {"id": entry["id"]}), ensure_ascii=False)


def tasks():
    return invoke(d, "chat_tasks", {"projectId": ""})["tasks"]


def has(text, *words):
    return all(re.search(w, text, re.I) for w in words)


def report(k):
    """A made-up works report of some six pages, short enough to go whole with the message: the
    length is the point, with a fact to ask for later."""
    street = ["da Fonte", "do Moinho", "da Ribeira", "do Carvalhal", "das Flores", "do Forno", "da Igreja"][k]
    cost = 1370 + 1110 * k
    jobs = ["abriram a vala", "assentaram os tubos", "taparam os buracos", "limparam as sarjetas", "pintaram as passadeiras", "podaram as árvores",
            "mudaram as lâmpadas", "arranjaram o muro", "varreram o passeio", "mediram o desnível", "trocaram as tampas"]
    lines = [f"Relatório das obras da Rua {street}", f"A obra da Rua {street} custou {cost} euros e foi paga pela junta de freguesia."]
    for day in range(1, 64):
        a, b, c = jobs[(day * 3 + k) % 11], jobs[(day * 5 + 2 * k + 1) % 11], jobs[(day * 7 + k + 4) % 11]
        lines.append(f"Dia {day}. De manhã, {2 + (day + k) % 5} trabalhadores {a} entre os números {day * 2 + k} e {day * 2 + 9 + k}; à tarde {b} e, antes de saírem, "
                     f"{c}. Gastaram-se {11 + (day * 13 + k) % 47} sacos de areia e {3 + (day * 5 + k) % 9} horas de máquina, e um morador do número {day * 2 + 4 + k} pediu que avisem antes de cortar a água.")
    return lines


def word_file(lines):
    """The lines as a Word document, one paragraph each."""
    body = "".join(f'<w:p><w:r><w:t xml:space="preserve">{escape(x)}</w:t></w:r></w:p>' for x in lines)
    made = io.BytesIO()
    with zipfile.ZipFile(made, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
        z.writestr("_rels/.rels", '<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>')
        z.writestr("word/document.xml", f'<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>')
    return base64.b64encode(made.getvalue()).decode()


def drop_document(lines=None, name="Ata do condomínio.docx"):
    lines = lines or (here / "fixtures" / "ata-condominio.txt").read_text(encoding="utf-8").splitlines()
    js("""const bytes = Uint8Array.from(atob(arguments[0]), (c) => c.charCodeAt(0));
          const file = new File([bytes], arguments[1], {type: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'});
          const event = new Event('drop', {bubbles: true, cancelable: true});
          Object.defineProperty(event, 'dataTransfer', {value: {types: ['Files'], files: [file]}});
          document.querySelector('.composer').dispatchEvent(event);""", word_file(lines), name)
    # Asked whether to make it a document to edit here: no, it goes with the message.
    until(lambda: js("""const b = [...document.querySelectorAll('.modal button')].find((e) => /^(Anexar como texto|Attach as text)$/.test(e.textContent.trim()));
                        if (!b) return false; b.click(); return true;"""), "the question about the file", 20)
    until(lambda: name[:12] in text_of(d, ".composer"), "the document on the message", 20)
    time.sleep(2)


# Each verdict takes the reply, the canvases there were before and the tools the turn called, and
# returns what is missing ("" when it got there).

def question(r, before, tools):
    return "" if has(r["answer"], "IRS", "IVA", "rendiment", "consumo|compr|vend") else "the two taxes told apart"


def shopping(r, before, tools):
    text = r["answer"] + " ".join(canvas_text(c) for c in canvases() if c["id"] not in before)
    return "" if has(text, "massa|placas|folhas", "carne|picad", "tomate", "queijo|bechamel") else "the main ingredients"


def budget_app(r, before, tools):
    made = [c for c in canvases() if c["id"] not in before]
    if not made:
        return "an app in the chat"
    text = canvas_text(made[0])
    return "" if has(text, "<script|useState|function", "categor") else "an app that keeps expenses by category"


def change_app(r, before, tools):
    versions = {c["id"]: len(invoke(d, "chat_get_canvas", {"id": c["id"]})["versions"]) for c in canvases()}
    if len(versions) > len(before):
        return "the same app changed, not a second one"
    if max(versions.values(), default=0) < 2:
        return "a new version of the app"
    return "" if has(canvas_text(max(canvases(), key=lambda c: versions[c["id"]])), "limit") else "a monthly limit in the app"


def letter(r, before, tools):
    text = r["answer"] + " ".join(canvas_text(c) for c in canvases() if c["id"] not in before)
    return "" if has(text, "escadas", "duas semanas", "cumprimentos|atenciosamente|sauda") else "a letter with the facts given"


def summary(r, before, tools):
    missing = [w for w, p in {"the roof's price": r"7[ .\u00a0\u202f]?400", "the start on 12 January": r"12 de janeiro|12/0?1|12\.0?1", "who pays what is left": r"4[ .\u00a0\u202f]?000|quota|permilagem", "the next meeting": r"18 de março|18/0?3"}.items() if not re.search(p, r["answer"], re.I)]
    return ", ".join(missing)


def reminder(r, before, tools):
    due = (datetime.now().astimezone() + timedelta(days=1)).replace(hour=9, minute=0, second=0, microsecond=0)
    found = [t for t in tasks() if t.get("remindAt") and "dentista" in t["title"].lower()]
    if not found:
        return "a reminder saved"
    at = datetime.fromisoformat(found[0]["remindAt"].replace("Z", "+00:00"))
    return "" if abs((at - due).total_seconds()) < 60 else f"the reminder at 9:00 tomorrow, not {at.astimezone():%d/%m %H:%M}"


def chart(r, before, tools):
    drawn = js("""const t = [...document.querySelectorAll('.turn-assistant')].pop();
                  return !!t && [...t.querySelectorAll('svg, canvas')].some((e) => { const b = e.getBoundingClientRect(); return b.width > 150 && b.height > 80; });""")
    made = [c for c in canvases() if c["id"] not in before]
    return "" if drawn or (made and has(canvas_text(made[0]), "120", "95", "140", "110")) else "a chart on screen"


def search(r, before, tools):
    if "web_search" not in tools and not any("fetch" in t or "page" in t for t in tools):
        return "a search"
    links = js("const t = [...document.querySelectorAll('.turn-assistant')].pop(); return t ? t.querySelectorAll('a[href^=http], .citation, [class*=source]').length : 0;")
    return "" if has(r["answer"], r"\b10\s*(h|:|horas)") and (links or "http" in r["answer"]) else "the hours with their source"


def mail(r, before, tools):
    return "" if has(r["answer"], "sexta", "15") else "the day and the hour confirmed"


def routine(r, before, tools):
    path = config_dir() / "chat" / "tasks.json"
    saved = json.loads(path.read_text(encoding="utf-8")) if path.is_file() else []
    if not saved:
        return "a routine saved"
    f = saved[-1]["frequency"]
    return "" if f.get("kind") == "daily" and f.get("time") == "08:00" and saved[-1]["enabled"] else f"every day at 08:00, not {f}"


def memory(r, before, tools):
    kept = json.dumps(invoke(d, "chat_get_memories")["items"], ensure_ascii=False).lower()
    if "vegetarian" not in kept:
        return "what they said about themselves remembered"
    meat = re.search(r"\b(frango|chouriço|bacon|atum|bacalhau|presunto)\b", r["answer"], re.I)
    return f"a dinner without {meat[1]}" if meat else ""


# name, what is typed, the verdict, whether it goes on in the chat before it, what is done first
REQUESTS = [
    ("pergunta", "Qual é a diferença entre o IRS e o IVA? Explica em poucas linhas.", question, False, None),
    ("lista-de-compras", "Faz-me uma lista de compras para uma lasanha para quatro pessoas.", shopping, False, None),
    ("carta", "Escreve uma carta à administração do condomínio a pedir que arranjem a luz das escadas, que está avariada há duas semanas.", letter, False, None),
    ("email", "Responde a este e-mail a dizer que sim, com simpatia: «Olá, podemos passar a reunião de quinta para sexta às 15h? Obrigada, Marta»", mail, False, None),
    ("resumo", "Resume este documento em cinco pontos: o que ficou decidido, quanto custa e as datas.", summary, False, drop_document),
    ("lembrete", "Lembra-me amanhã às 9h de ligar ao dentista.", reminder, False, None),
    ("rotina", "Todos os dias às 8h diz-me uma palavra nova em inglês, com um exemplo.", routine, False, None),
    ("memoria", "Sou vegetariana, lembra-te disso. O que posso fazer para o jantar com grão-de-bico?", memory, False, None),
    ("grafico", "Faz-me um gráfico com o que gastei em eletricidade: janeiro 120 euros, fevereiro 95, março 140, abril 110.", chart, False, None),
    ("pesquisa", "Procura na internet a que horas abre o Museu Nacional do Azulejo, em Lisboa, e diz-me onde viste isso.", search, False, None),
    ("app-orcamento", "Cria uma aplicação para eu controlar o orçamento da casa: quero registar despesas com uma categoria e ver quanto gastei em cada uma.", budget_app, False, None),
    ("mudar-app", "Acrescenta um limite por mês e avisa-me a vermelho quando eu o passar.", change_app, True, None),
]

# Asked only by name: one chat that outgrows a small model's memory, as a week of work in it does.
LONG = [(f"longa-{k + 1}", "Resume este relatório em duas frases.", lambda r, b, t: "" if has(r["answer"], "obra|rua|relat") else "a summary", k > 0,
         lambda k=k: drop_document(report(k), f"Relatório da obra {k + 1}.docx")) for k in range(7)]
LONG.append(("longa-8", "Quanto custou a obra do primeiro relatório que te dei, o da Rua da Fonte?",
             lambda r, b, t: "" if has(r["answer"], r"1[ .\u00a0\u202f]?370") else "the cost in the first report", True, None))

rows = []
for name, text, verdict, goes_on, first in REQUESTS + LONG:
    if name not in only if only else name.startswith("longa"):
        continue
    folder = out / "requests" / name
    folder.mkdir(parents=True, exist_ok=True)
    before = {c["id"] for c in canvases()}
    row = {"name": name}
    try:
        settle()
        if not goes_on:
            ui.new_chat()
        if first:
            first()
        said = ask(ui, text, shots=str(folder / "reply"))
        turn = steps(said)
        tools = [c["name"] for x in turn for c in (x["reply"] or {}).get("calls") or []]
        missing = "a reply that ends by itself" if said["stopped"] else said["error"] and f"no failure ({said['error'][:120]})" or verdict(said, before, tools)
        busy = settle()
        if gone(turn):
            print(f"stop  requests-real: {name}: the model's server went away; not counted", flush=True)
            break
        row.update(measures(said), got_there=not missing, missing=missing, busy_after=round(busy, 1),
                   beside=[{"asked": x["user"][:80], "seconds": (x["reply"] or {}).get("seconds")} for x in beside(said)])
        (folder / "reply.json").write_text(json.dumps({**said, "results": results(turn)}, indent=1, ensure_ascii=False), encoding="utf-8")
        for c in canvases():
            if c["id"] not in before or goes_on:
                (folder / f"canvas-{c['id']}.json").write_text(json.dumps(invoke(d, "chat_get_canvas", {"id": c["id"]}), indent=1, ensure_ascii=False), encoding="utf-8")
        if js("const c = [...document.querySelectorAll('.app-card')].pop(); if (c) c.scrollIntoView({ block: 'center' }); return !!c"):
            time.sleep(2)
            screenshot(d, folder / "card.png")
    except Exception as e:  # noqa: BLE001 — one request that breaks leaves the others to be asked
        row.update(got_there=False, missing=f"{type(e).__name__}: {str(e)[:300]}")
        screenshot(d, folder / "broken.png")
    rows.append(row)
    (out / "requests.json").write_text(json.dumps(rows, indent=1, ensure_ascii=False), encoding="utf-8")
    said = "pass" if row["got_there"] else "FAIL"
    print(f"{said:5} requests-real: {name}: {row.get('missing') or 'got there'}; first word {row.get('first_word')} s, end {row.get('seconds')} s, "
          f"{row.get('steps')} steps, {len(row.get('malformed') or [])} of {len(row.get('calls') or [])} calls badly written, {row.get('first_prompt_tokens')} tokens sent", flush=True)
(out / "exchanges.json").write_text(json.dumps([{k: v for k, v in x.items() if k not in ("sent",)} for x in exchanges()], ensure_ascii=False), encoding="utf-8")
for chat in saved_chats():
    (out / "chats").mkdir(exist_ok=True)
    (out / "chats" / f"{chat}.json").write_bytes(chat_file(chat).read_bytes())
d.quit()
