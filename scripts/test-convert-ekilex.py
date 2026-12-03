#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Check convert-ekilex.py on two tiny export files. Run: python3 scripts/test-convert-ekilex.py"""

import importlib.util
import json
import os
import tempfile

here = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("convert", os.path.join(here, "convert-ekilex.py"))
convert = importlib.util.module_from_spec(spec)
spec.loader.exec_module(convert)


def row(word_id, word, level1, **fields):
    base = {"word_id": word_id, "word": word, "lang": "est", "homonym_nr": 1, "in_ww_unif": True,
            "level1": level1, "level2": 1, "pos": "{s}", "registers": None, "word_types": None,
            "value_state": None, "proficiency_level": None, "definitions": None, "usages": None,
            "synonyms": None, "lexeme_notes": None, "meaning_notes": None, "meaning_relations": None}
    base.update({k: json.dumps(v, ensure_ascii=False) if isinstance(v, list) else v for k, v in fields.items()})
    return base


def text(t, shown=True, lang="est"):
    return {"text": t, "lang": lang, "in_ww_unif": shown}


first = [
    row(1, "kass", 2, definitions=[text("teine tähendus")]),
    row(2, "kiisu", 1, definitions=[text("kass")]),
]
second = [  # kass continues in the next file, with its first meaning
    row(1, "kass", 1, registers="{kõnek,hrv}", value_state="mööndav",
        definitions=[text("koduloom"), text("koduloom"), text("peidetud", shown=False), text("кошка", lang="rus")],
        usages=[text("Kass magab.")],
        synonyms=[{"word": "kiisu"}],
        meaning_relations=[{"relation_type": "sarnane", "words": ["kiisu", "kitty", "киса", "kass"]}]),
]

with tempfile.TemporaryDirectory() as tmp:
    paths = []
    for i, rows in enumerate((first, second)):
        paths.append(os.path.join(tmp, f"{i}.json"))
        with open(paths[-1], "w", encoding="utf-8") as f:
            json.dump(rows, f, ensure_ascii=False)
    entries = {e["w"]: e for e in convert.convert(paths)}

kass = entries["kass"]
assert [m["d"] for m in kass["m"]] == [["koduloom"], ["teine tähendus"]], kass  # merged, ordered, filtered
first_meaning = kass["m"][0]
assert first_meaning["pos"] == ["s"] and first_meaning["reg"] == ["kõnek", "hrv"], first_meaning
assert first_meaning["state"] == "mööndav" and first_meaning["ex"] == ["Kass magab."], first_meaning
assert first_meaning["syn"] == ["kiisu"], first_meaning
assert first_meaning["rel"] == {"sarnane": ["kiisu"]}, first_meaning  # translations and itself dropped
assert "rel" not in kass["m"][1] and "type" not in kass, kass  # empty fields left out
print("test-convert-ekilex: ok")
