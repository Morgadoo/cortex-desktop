#!/usr/bin/env python3
"""Updates the copy of models.dev that Cortex ships: context, prices and abilities of the models.

rig-core carries a copy of its own, as old as its release, so a model launched since is unknown.
The app lays this newer one over it (`cortex_kernel::catalog::catalog`) and never fetches it: run
this before a release and review the diff.

models.dev does not say how a model's API must be called, which rig keeps by hand under `rig`. A
model that rig does not list takes those facts from the newest earlier version of the same model
in rig's copy (Claude Opus 5.5 for 5.6), and none when there is no such version.

    python3 scripts/sync-model-catalog.py                  # fetches https://models.dev/api.json
    python3 scripts/sync-model-catalog.py --from api.json  # reads a copy already here
"""

import argparse
import json
import pathlib
import re
import subprocess
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src-tauri/crates/cortex-kernel/src/catalog/models-dev.json"
SOURCE = "https://models.dev/api.json"
# The providers of Settings that models.dev lists, by its names, and rig's name where it differs.
PROVIDERS = {
    "anthropic": "anthropic",
    "cohere": "cohere",
    "deepseek": "deepseek",
    "google": "gcp.gemini",
    "groq": "groq",
    "mistral": "mistral",
    "moonshotai": "moonshot",
    "openai": "openai",
    "openrouter": "openrouter",
    "perplexity": "perplexity",
    "togetherai": "together",
    "xai": "xai",
    "zai": "zai",
}
# What the app has no use for, and `id`, which is the row's key.
LEFT_OUT = ("id", "description", "knowledge", "last_updated")


def version(model):
    """`model` without its minor version, and that version: as `version` in `providers/window.rs`."""
    parts = re.split(r"[-.]", model)
    number = lambda part: part.isdigit() and len(part) <= 2
    major = next((i for i, part in enumerate(parts) if number(part)), None)
    if major is None:
        return None
    minor = 0
    if major + 1 < len(parts) and number(parts[major + 1]):
        minor = int(parts.pop(major + 1))
    return "-".join(parts), minor


def facts(model, listed):
    """rig's facts of the newest version of `model` before it, without the fields it pins."""
    this = version(model)
    if this is None:
        return None
    before = [(v[1], m) for m in listed if (v := version(m)) and v[0] == this[0] and v[1] < this[1]]
    if not before:
        return None
    found = {k: v for k, v in listed[max(before)[1]].get("rig", {}).items() if k != "pinned"}
    return found or None


def rigs_copy():
    said = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--locked"],
        cwd=ROOT / "src-tauri", check=True, capture_output=True, text=True,
    )
    package = next(p for p in json.loads(said.stdout)["packages"] if p["name"] == "rig-core")
    path = pathlib.Path(package["manifest_path"]).parent / "src/catalog/models.json"
    return json.loads(path.read_text(encoding="utf-8"))


def build(fetched, rig):
    out = {}
    for provider, vendor in sorted(PROVIDERS.items()):
        listed = rig.get(vendor, {}).get("models", {})
        rows = {}
        for model, row in sorted(fetched[provider]["models"].items()):
            row = {k: v for k, v in row.items() if k not in LEFT_OUT}
            if model not in listed and (known := facts(model, listed)):
                row["rig"] = known
            rows[model] = row
        out[provider] = {"models": rows}
    return out


def written(catalog):
    """One model a line, so that a diff names what changed."""
    dump = lambda value: json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    sections = []
    for provider, section in catalog.items():
        rows = ",\n".join(f"  {dump(model)}: {dump(row)}" for model, row in section["models"].items())
        sections.append(f'{dump(provider)}: {{"models": {{\n{rows}\n}}}}')
    return "{\n" + ",\n".join(sections) + "\n}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--from", dest="copy", type=pathlib.Path)
    copy = parser.parse_args().copy
    if copy:
        text = copy.read_text(encoding="utf-8")
    else:
        request = urllib.request.Request(SOURCE, headers={"User-Agent": "cortex-desktop"})
        with urllib.request.urlopen(request, timeout=60) as reply:
            text = reply.read().decode("utf-8")
    catalog = build(json.loads(text), rigs_copy())
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(written(catalog), encoding="utf-8")
    models = sum(len(section["models"]) for section in catalog.values())
    print(f"{OUT.relative_to(ROOT)}: {models} models, {OUT.stat().st_size // 1024} KiB")


if __name__ == "__main__":
    main()
