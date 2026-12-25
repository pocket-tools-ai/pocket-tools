"""Hammer's function masking: in half the examples every query gets another
name, opaque or generic, so the model learns to choose a query by its
description and its tool, not by a name that happens to echo the question.

python mask.py <in.jsonl> <out.jsonl> <seed>
"""

import json
import random
import sys

GENERIC = ["dades", "llista", "registres", "elements", "entrades", "info", "items", "fitxa", "taula", "consulta"]


def renamed(rnd, used):
    while True:
        if rnd.random() < 0.5:
            name = "q_" + "".join(rnd.choice("abcdefghijklmnopqrstuvwxyz0123456789") for _ in range(5))
        else:
            name = f"{rnd.choice(GENERIC)}_{rnd.randint(1, 99)}"
        if name not in used:
            used.add(name)
            return name


def main():
    source, out, seed = sys.argv[1], sys.argv[2], int(sys.argv[3])
    rnd = random.Random(seed)
    masked = 0
    with open(out, "w") as f:
        for line in open(source):
            e = json.loads(line)
            if rnd.random() < 0.5:
                used = set()
                names = {q["name"]: renamed(rnd, used) for q in e["ask"]["queries"]}
                for q in e["ask"]["queries"]:
                    q["name"] = names[q["name"]]
                e["results"] = {names.get(k, k): v for k, v in e["results"].items()}
                e["needs"] = [names.get(n, n) for n in e["needs"]]
                for c in e.get("calc", []):
                    c["consulta"] = names.get(c["consulta"], c["consulta"])
                masked += 1
            f.write(json.dumps(e, ensure_ascii=False) + "\n")
    print(f"{masked} masked", file=sys.stderr)


if __name__ == "__main__":
    main()
