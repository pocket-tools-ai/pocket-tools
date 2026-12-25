"""Turns what the teachers and the test authors wrote into plan examples,
one JSON object per line: {ask, gold?, expected?, needs, kind}.

python build.py train <out.jsonl> t*.json     teacher files, with distractors
python build.py test <out.jsonl> <test.json>  a test file (today, reads, cases)
"""

import json
import random
import sys


def offered(name, tool, description, records):
    return {"name": name, "tool": tool, "description": description, "records": records}


def train(out, paths):
    rnd = random.Random(17)
    files = []
    for path in paths:
        try:
            files.append((path, json.load(open(path))))
        except Exception as error:
            print(f"skipped {path}: {error}", file=sys.stderr)
    everything = []
    for path, data in files:
        mine = [offered(q["name"], t["name"], q["description"], q["records"]) for t in data["tools"] for q in t["queries"]]
        everything.append(mine)
    written = 0
    with open(out, "w") as f:
        for (path, data), mine in zip(files, everything):
            by_name = {q["name"]: q for q in mine}
            for e in data["examples"]:
                needed = e.get("queries") or []
                if any(n not in by_name for n in needed) or not isinstance(e.get("schema"), dict):
                    continue
                # As the router leaves them: the needed queries among those of
                # a few other tools, often the same tool's other query.
                queries = [by_name[n] for n in needed]
                tools = {q["tool"] for q in queries}
                queries += [q for q in mine if q["tool"] in tools and q["name"] not in needed]
                others = [q for q in mine if q["tool"] not in tools]
                foreign = [q for other in everything if other is not mine for q in other if q["name"] not in by_name]
                rnd.shuffle(others)
                rnd.shuffle(foreign)
                more = rnd.choice([1, 2, 3, 3, 4, 5]) if needed else rnd.choice([3, 4, 5])
                pool = others[: rnd.randint(0, more)]
                pool += foreign[: more - len(pool)]
                queries += pool
                rnd.shuffle(queries)
                f.write(json.dumps({
                    "ask": {"date": data["date"], "instruction": e["question"], "schema": e["schema"], "queries": queries},
                    "gold": {"consultes": needed, "filtre": e.get("filter")},
                    "needs": needed,
                    "kind": path.split("/")[-1],
                }, ensure_ascii=False) + "\n")
                written += 1
    print(f"{written} examples from {len(files)} files", file=sys.stderr)


def test(out, path):
    data = json.load(open(path))
    queries = [offered(name, read["tool"], read["description"], read["result"]) for name, read in data["reads"].items()]
    with open(out, "w") as f:
        for case in data["cases"]:
            f.write(json.dumps({
                "ask": {"date": data["date"], "instruction": case["instruction"], "schema": case["schema"], "queries": queries},
                "expected": case["expected"],
                "needs": case.get("reads", []),
            }, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    if sys.argv[1] == "train":
        train(sys.argv[2], sys.argv[3:])
    else:
        test(sys.argv[2], sys.argv[3])
