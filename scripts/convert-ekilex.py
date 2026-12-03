#!/usr/bin/env python3
# SPDX-License-Identifier: LGPL-2.1-or-later
"""Convert EKI ühendsõnastik export files into data/eki/eki.jsonl.

EKI sends the dictionary as JSON arrays with one row per word meaning. This
keeps what Sõnaveeb shows and writes one word per line, so `grep` can find it:

  {"w":"kass","hom":1,"m":[{"pos":["s"],"d":["…"],"ex":["…"],"rel":{"sarnane":["kiisu"]}}]}

Usage: scripts/convert-ekilex.py [RAW.json ...] [-o OUT]
Default input is data/eki/raw/*.json, default output data/eki/eki.jsonl.
"""

import argparse
import glob
import json
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def nested(value):
    """EKI stores lists as JSON text inside strings."""
    return json.loads(value) if isinstance(value, str) and value else (value or [])


def pg_array(value):
    """PostgreSQL array text such as {s} or {kõnek,hrv} becomes a list."""
    if not value:
        return []
    return [x.strip().strip('"') for x in value.strip("{}").split(",") if x.strip()]


def shown(items, key="text"):
    """Estonian items that Sõnaveeb shows, in order, without duplicates."""
    out = []
    for it in nested(items):
        text = (it.get(key) or "").strip()
        if text and it.get("lang", "est") == "est" and it.get("in_ww_unif", True) and text not in out:
            out.append(text)
    return out


def meaning(row):
    m = {
        "pos": pg_array(row.get("pos")),
        "reg": pg_array(row.get("registers")),
        "state": row.get("value_state"),
        "lvl": row.get("proficiency_level"),
        "d": shown(row.get("definitions")),
        "ex": shown(row.get("usages")),
        "syn": [s["word"] for s in nested(row.get("synonyms")) if s.get("word")],
        "note": shown(row.get("lexeme_notes")),
        "mnote": shown(row.get("meaning_notes")),
        "rel": {},
    }
    for r in nested(row.get("meaning_relations")):
        m["rel"].setdefault(r.get("relation_type") or "määramata", []).extend(r.get("words") or [])
    return m


def convert(paths):
    words = {}  # word_id -> entry; a word can span two export files
    for path in paths:
        print(f"reading {path}", file=sys.stderr)
        with open(path, encoding="utf-8") as f:
            rows = json.load(f)
        for row in rows:
            if row.get("lang") != "est" or not row.get("in_ww_unif", True):
                continue
            e = words.setdefault(row["word_id"], {
                "w": row["word"],
                "hom": row.get("homonym_nr") or 1,
                "type": pg_array(row.get("word_types")),
                "m": [],
            })
            e["m"].append(((row.get("level1") or 0, row.get("level2") or 0), meaning(row)))
        del rows

    # Keep related words only when they are Estonian headwords: drops translations.
    headwords = {e["w"] for e in words.values()}
    for e in words.values():
        e["m"] = [m for _, m in sorted(e["m"], key=lambda pair: pair[0])]
        for m in e["m"]:
            rel = {}
            for kind, ws in m["rel"].items():
                keep = [w for w in dict.fromkeys(ws) if w in headwords and w != e["w"]]
                if keep:
                    rel[kind] = keep
            m["rel"] = rel
        if not e["type"]:
            del e["type"]
        e["m"] = [{k: v for k, v in m.items() if v} for m in e["m"]]
    return list(words.values())


def main():
    p = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    p.add_argument("raw", nargs="*", help="EKI export files (default: data/eki/raw/*.json)")
    p.add_argument("-o", "--out", default=os.path.join(ROOT, "data", "eki", "eki.jsonl"))
    args = p.parse_args()
    paths = args.raw or sorted(glob.glob(os.path.join(ROOT, "data", "eki", "raw", "*.json")))
    if not paths:
        sys.exit("convert-ekilex: no input. Put the EKI files in data/eki/raw/ or pass them as arguments.")
    entries = convert(paths)
    os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
    with open(args.out, "w", encoding="utf-8") as f:
        for e in entries:
            f.write(json.dumps(e, ensure_ascii=False, separators=(",", ":")) + "\n")
    print(f"wrote {len(entries)} words to {args.out}", file=sys.stderr)


if __name__ == "__main__":
    main()
