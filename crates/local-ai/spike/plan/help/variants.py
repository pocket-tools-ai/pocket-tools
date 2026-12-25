"""Writes one test set per kind of help a query can carry, by adding it to
the query's description: the model is the same and so are the questions.

python help/variants.py <set letter>
"""

import json
import sys

sys.path.insert(0, ".")
import build

VARIANTS = {
    "unit": ["unit"],
    "fields": ["unit", "fields"],
    "when": ["unit", "when"],
    "asks": ["unit", "asks"],
    "all": ["unit", "fields", "when", "asks"],
}


def said(kind, help_, records):
    if kind == "unit":
        return help_["unit"]
    if kind == "when":
        return help_["when"]
    if kind == "fields":
        # Texts and dates already say what they are by their values.
        counted = [k for k in help_["fields"] if any(isinstance(r.get(k), (int, float, bool)) for r in records)]
        return "Camps: " + "; ".join(f"{k}: {help_['fields'][k]}" for k in counted) + "." if counted else ""
    return "Exemples: " + "; ".join(f"«{a['q']}» → {a['do']}" for a in help_["asks"]) + "."


def main():
    letter = sys.argv[1]
    data = json.load(open(f"final_{letter}.json"))
    help_ = json.load(open(f"help/help_{letter}.json"))
    for variant, kinds in VARIANTS.items():
        changed = json.loads(json.dumps(data))
        for name, read in changed["reads"].items():
            parts = [read["description"]] + [said(kind, help_[name], read["result"]) for kind in kinds]
            read["description"] = " ".join(part.strip() for part in parts if part)
        path = f"help/final_{letter}_{variant}.json"
        json.dump(changed, open(path, "w"), ensure_ascii=False)
        build.test(f"final_{letter}_{variant}.jsonl", path)


main()
