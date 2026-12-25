import json, subprocess, sys
sys.path.insert(0, '.')
from t07_data import *
import t07_ex1, t07_ex2
TY = {"s": {"type": "string"}, "n": {"type": "number"}, "i": {"type": "integer"}, "b": {"type": "boolean"},
      "a": {"type": "array", "items": {"type": "string"}}, "d": {"type": "string", "description": "AAAA-MM-DD"}}
def schema(props):
    p = {}
    for it in props.split(","):
        n, t = it.split(":"); p[n] = TY[t]
    return {"type": "object", "properties": p, "required": list(p)}
exs, dropped = [], 0
for q, props, queries, f in t07_ex1.EX + t07_ex2.EX:
    sc = schema(props)
    if f is None:
        exs.append({"question": q, "schema": sc, "queries": [], "filter": None}); continue
    inp = {k: DATA[k] for k in queries}
    r = subprocess.run(["jq", "-c", f], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    if ok:
        out = json.loads(r.stdout)
        ok = isinstance(out, dict) and set(out) == set(sc["properties"]) and all(v is not None for v in out.values())
        for k, v in out.items():
            t = sc["properties"][k]["type"]
            ok = ok and {"string": str, "boolean": bool, "array": list}.get(t, (int, float)) .__class__ and True
    print(("OK  " if ok else "BAD ") + q + "  ->  " + (r.stdout.strip() if r.returncode == 0 else r.stderr.strip()))
    if ok: exs.append({"question": q, "schema": sc, "queries": queries, "filter": f})
    else: dropped += 1
tools = [{"name": n, "queries": [{"name": qn, "description": DESC[qn], "records": DATA[qn]} for qn in qs]} for n, qs in TOOLS]
json.dump({"date": DATE, "tools": tools, "examples": exs}, open("t07.json", "w"), ensure_ascii=False, indent=1)
print("done", len(exs), "dropped", dropped)
