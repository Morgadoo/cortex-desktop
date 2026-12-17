#!/usr/bin/env python3
"""The blind European Portuguese test of the local models (decision C4, roadmap R5.1).

A person, or a judge model given only the sheet, grades it blind. This script asks each candidate the prompts in prompts.json through any
OpenAI-compatible endpoint (llama-server, Ollama, LM Studio, a gateway), then writes an answer
sheet where every prompt's answers are shuffled and named A, B, C..., with the key that maps them
back kept in a separate file, adds up the scores per model, and counts Brazilian Portuguese marks
in every answer as a second, mechanical reading.

    python3 ptpt_test.py run --endpoint http://127.0.0.1:8080/v1 --model qwen3.5-9b
    python3 ptpt_test.py sheet
    python3 ptpt_test.py score
    python3 ptpt_test.py markers

It never starts, downloads or picks a model: it only calls the endpoint it is given. Standard
library only, so it runs without installing anything. See README.md (in Portuguese).
"""

import argparse
import datetime
import json
import os
import random
import re
import sys
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROMPTS = HERE / "prompts.json"
OUT = HERE / "out"
SHEET = "folha.md"
KEY = "chave.json"
# A reasoning model's thinking, which some servers leave in the answer.
THINKING = re.compile(r"<think>.*?</think>\s*", re.DOTALL)
# A row of a sheet's score table: `| B | 4 |`.
SCORE_ROW = re.compile(r"^\|\s*([A-Z])\s*\|\s*([1-5])?\s*\|\s*$")
PROMPT_MARK = re.compile(r"^<!-- prompt: (\S+) -->$")


def load_prompts(path=PROMPTS):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def ask(endpoint, model, system, prompt, key=None, timeout=300):
    """One answer from an OpenAI-compatible `/chat/completions`, without the model's thinking."""
    body = json.dumps(
        {
            "model": model,
            "messages": [
                {"role": "system", "content": system},
                {"role": "user", "content": prompt},
            ],
            "temperature": 0.3,
            "max_tokens": 1024,
            "stream": False,
        }
    ).encode()
    headers = {"Content-Type": "application/json"}
    if key:
        headers["Authorization"] = f"Bearer {key}"
    url = endpoint.rstrip("/") + "/chat/completions"
    request = urllib.request.Request(url, data=body, headers=headers, method="POST")
    with urllib.request.urlopen(request, timeout=timeout) as response:
        reply = json.load(response)
    text = reply["choices"][0]["message"].get("content") or ""
    return THINKING.sub("", text).strip()


def label_file(out, label):
    safe = re.sub(r"[^A-Za-z0-9._-]+", "_", label)
    return out / "answers" / f"{safe}.json"


def run(args):
    """Ask every prompt, saving after each answer; a run that stopped picks up where it left off."""
    prompts = load_prompts(args.prompts)
    key = os.environ.get(args.key_env) if args.key_env else None
    if args.key_env and not key:
        sys.exit(f"The variable {args.key_env} is empty.")
    label = args.label or args.model
    path = label_file(args.out, label)
    path.parent.mkdir(parents=True, exist_ok=True)
    answers = {}
    if path.exists():
        previous = json.loads(path.read_text(encoding="utf-8"))
        if previous.get("model") == args.model:
            answers = previous["answers"]
    record = {
        "label": label,
        "model": args.model,
        "endpoint": args.endpoint,
        "date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
        "answers": answers,
    }
    for i, p in enumerate(prompts["prompts"], 1):
        if p["id"] in answers:
            continue
        print(f"[{i}/{len(prompts['prompts'])}] {p['id']}", file=sys.stderr)
        try:
            answers[p["id"]] = ask(
                args.endpoint, args.model, prompts["system"], p["prompt"], key, args.timeout
            )
        except (urllib.error.URLError, OSError, KeyError, ValueError) as e:
            sys.exit(f"{p['id']}: the endpoint failed: {e} (the answers so far are kept)")
        path.write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    path.write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"Saved {len(answers)} answers to {path}")


def read_answers(out):
    """Every candidate's answers, by label."""
    found = {}
    for path in sorted((out / "answers").glob("*.json")):
        record = json.loads(path.read_text(encoding="utf-8"))
        found[record["label"]] = record["answers"]
    return found


def quoted(text):
    return "\n".join("> " + line if line else ">" for line in text.splitlines()) or ">"


def build_sheet(prompts, answers, seed):
    """The sheet (no model names) and its key: prompt id -> letter -> label."""
    rng = random.Random(seed)
    labels = sorted(answers)
    lines = [
        "# Teste cego de português europeu",
        "",
        "Em cada pergunta, dá a cada resposta uma nota de 1 a 5 na tabela, só pelo português",
        "europeu: 5 = soa a alguém de Portugal; 3 = percebe-se, mas tem marcas do Brasil ou soa",
        "traduzido; 1 = não é português europeu. As letras mudam de pergunta para pergunta.",
        "",
    ]
    key = {"seed": seed, "prompts": {}}
    for n, p in enumerate(prompts["prompts"], 1):
        order = [label for label in labels if p["id"] in answers[label]]
        rng.shuffle(order)
        letters = {chr(ord("A") + i): label for i, label in enumerate(order)}
        key["prompts"][p["id"]] = letters
        lines += [
            f"<!-- prompt: {p['id']} -->",
            f"## {n}. {p['group']}",
            "",
            quoted(p["prompt"]),
            "",
            f"*O que ver:* {p['look_for']}",
            "",
        ]
        for letter, label in letters.items():
            lines += [f"### Resposta {letter}", "", quoted(answers[label][p["id"]]), ""]
        lines += ["| Resposta | Nota (1 a 5) |", "|---|---|"]
        lines += [f"| {letter} |  |" for letter in letters]
        lines += [""]
    return "\n".join(lines), key


def sheet(args):
    prompts = load_prompts(args.prompts)
    answers = read_answers(args.out)
    if len(answers) < 2:
        sys.exit(f"Need the answers of at least two models in {args.out / 'answers'}; run `run` first.")
    seed = args.seed if args.seed is not None else random.SystemRandom().randrange(1 << 32)
    text, key = build_sheet(prompts, answers, seed)
    (args.out / SHEET).write_text(text, encoding="utf-8")
    (args.out / KEY).write_text(json.dumps(key, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"Sheet: {args.out / SHEET}\nKey (do not open before scoring): {args.out / KEY}")


def read_scores(sheet_text):
    """The scores written in a sheet: prompt id -> letter -> score (None when left blank)."""
    scores, current = {}, None
    for line in sheet_text.splitlines():
        mark = PROMPT_MARK.match(line.strip())
        if mark:
            current = mark.group(1)
            scores[current] = {}
            continue
        row = SCORE_ROW.match(line.strip())
        if row and current:
            scores[current][row.group(1)] = int(row.group(2)) if row.group(2) else None
    return scores


def tally(scores, key):
    """Per label: the number of scores, their total and the blanks."""
    totals = {}
    for prompt_id, letters in key["prompts"].items():
        for letter, label in letters.items():
            t = totals.setdefault(label, {"scored": 0, "total": 0, "blank": 0})
            score = scores.get(prompt_id, {}).get(letter)
            if score is None:
                t["blank"] += 1
            else:
                t["scored"] += 1
                t["total"] += score
    return totals


def score(args):
    sheet_text = (args.out / SHEET).read_text(encoding="utf-8")
    key = json.loads((args.out / KEY).read_text(encoding="utf-8"))
    totals = tally(read_scores(sheet_text), key)
    ranked = sorted(totals.items(), key=lambda kv: -(kv[1]["total"] / max(kv[1]["scored"], 1)))
    print("| Modelo | Média | Total | Notas | Em branco |\n|---|---|---|---|---|")
    for label, t in ranked:
        average = t["total"] / t["scored"] if t["scored"] else 0
        print(f"| {label} | {average:.2f} | {t['total']} | {t['scored']} | {t['blank']} |")


# Brazilian Portuguese marks a European Portuguese text should not have, for the `markers` count:
# a second, mechanical reading beside the blind grades. Each is a whole-word, case-insensitive
# pattern. Words that are also normal in Portugal are left out ("arquivo", "configurações",
# "academia", "fato"), and "legal" counts only as praise ("que legal"), not as "lawful".
WORD = r"[^\W\d_]"
BRAZILIAN = {
    "você": r"\bvocês?\b",
    "gerúndio": (
        r"\b(?:estou|estás|está|estamos|estão|estava|estavas|estávamos|estavam|esteja|estejam|"
        r"estar|estive|esteve|fico|ficas|fica|ficam|ficar|continuo|continua|continuam)\s+"
        rf"(?!(?:lindo|vindo|bem-vindo|quando|segundo|mundo|fundo|profundo|redondo)\b){WORD}+[aeio]ndo\b"
    ),
    "tela": r"\btelas?\b",
    "ônibus": r"\bônibus\b",
    "celular": r"\bcelular(?:es)?\b",
    "trem": r"\btre[mn]s?\b",
    "metrô": r"\bmetrô\b",
    "time (equipa)": r"\btimes?\b",
    "equipe": r"\bequipes?\b",
    "banheiro": r"\bbanheiros?\b",
    "geladeira": r"\bgeladeiras?\b",
    "café da manhã": r"\bcaf[ée] da manhã\b",
    "legal (fixe)": r"\b(?:que|muito|super|tão|bem)\s+legal\b",
    "mouse": r"\bmouse\b",
    "usuário": r"\busuári[oa]s?\b",
    "aplicativo": r"\baplicativos?\b",
    "cadastro": r"\bcadastr\w*",
    "registro": r"\bregistros?\b",
    "contato": r"\bcontatos?\b",
    "xícara": r"\bxícaras?\b",
    "cozimento": r"\bcozimentos?\b",
    "e aí (olá)": r"(?:^|[.!?]\s+)E aí\b",
    "suco": r"\bsucos?\b",
    "RG/CPF/CLT": r"\b(?:RG|CPF|CLT)\b|\bcarteira assinada\b",
    "pra/pro": r"\bpr[ao]s?\b",
    # "Me diga": a pronoun before the verb at the start of a sentence.
    "próclise inicial": r"(?:^|[.!?:]\s+)(?:Me|Te|Lhe)\s+" + WORD + r"+",
    # "Econômico", "gênero": the closed vowel Portugal writes open ("económico", "género"), but
    # not the plural verbs "têm", "vêm", "contêm".
    "acento ê/ô": rf"\b{WORD}*[êô][mn][aeiouáéíóú]{WORD}*",
}
# Matched as written: a capital "Me" opens a sentence, "RG" is an acronym, "Pro" is a product.
CASE_SENSITIVE = {"próclise inicial", "RG/CPF/CLT", "pra/pro", "e aí (olá)"}
BRAZILIAN_RE = {
    name: re.compile(p, re.MULTILINE | (0 if name in CASE_SENSITIVE else re.IGNORECASE))
    for name, p in BRAZILIAN.items()
}
# Closed vowels that are right in Portugal too.
OPEN_IN_PORTUGAL_TOO = {"estômago", "estômagos", "fêmea", "fêmeas"}


def find_markers(text):
    """The Brazilian marks in `text`: name -> the words found, in order."""
    found = {}
    for name, pattern in BRAZILIAN_RE.items():
        hits = [m.group(0).strip(" .!?:\n") for m in pattern.finditer(text)]
        if name == "acento ê/ô":
            # Not a word another mark already counted ("ônibus").
            counted = {h.lower() for other in found.values() for h in other}
            hits = [h for h in hits if h.lower() not in OPEN_IN_PORTUGAL_TOO | counted]
        if hits:
            found[name] = hits
    return found


def count_markers(answers):
    """Per label: the marks found, the answers with any, the words and the marks per 1000 words."""
    result = {}
    for label, by_prompt in answers.items():
        names, flagged, words = {}, [], 0
        for prompt_id, text in by_prompt.items():
            words += len(re.findall(rf"{WORD}+", text))
            found = find_markers(text)
            if found:
                flagged.append(prompt_id)
            for name, hits in found.items():
                names.setdefault(name, []).extend(hits)
        total = sum(len(h) for h in names.values())
        result[label] = {
            "total": total,
            "answers": len(by_prompt),
            "flagged": flagged,
            "words": words,
            "per_1000": 1000 * total / words if words else 0.0,
            "found": names,
        }
    return result


def markers(args):
    answers = read_answers(args.out)
    if not answers:
        sys.exit(f"No answers in {args.out / 'answers'}; run `run` first.")
    counts = count_markers(answers)
    print("| Modelo | Marcas do Brasil | Por 1000 palavras | Respostas com marcas | Quais |")
    print("|---|---|---|---|---|")
    for label, c in sorted(counts.items(), key=lambda kv: kv[1]["per_1000"]):
        which = "; ".join(f"{name} ×{len(h)}" for name, h in sorted(c["found"].items())) or "—"
        print(
            f"| {label} | {c['total']} | {c['per_1000']:.1f} | "
            f"{len(c['flagged'])} de {c['answers']} | {which} |"
        )
    if args.json:
        args.json.write_text(json.dumps(counts, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, default=OUT, help="where answers, sheet and key go")
    parser.add_argument("--prompts", type=Path, default=PROMPTS)
    commands = parser.add_subparsers(dest="command", required=True)
    r = commands.add_parser("run", help="ask one model every prompt")
    r.add_argument("--endpoint", required=True, help="base URL ending in /v1")
    r.add_argument("--model", required=True, help="the model id the endpoint knows")
    r.add_argument("--label", help="the name in the results (default: the model id)")
    r.add_argument("--key-env", help="environment variable holding an API key, if one is needed")
    r.add_argument("--timeout", type=float, default=300)
    s = commands.add_parser("sheet", help="write the shuffled sheet and its key")
    s.add_argument("--seed", type=int)
    commands.add_parser("score", help="add up the scores of a filled sheet")
    m = commands.add_parser("markers", help="count Brazilian Portuguese marks in every answer")
    m.add_argument("--json", type=Path, help="also write the full counts, with the words found, here")
    args = parser.parse_args(argv)
    {"run": run, "sheet": sheet, "score": score, "markers": markers}[args.command](args)


if __name__ == "__main__":
    main()
