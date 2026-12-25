import json,subprocess,sys
d=json.load(open("t37.json"))
Q={q["name"]:q["records"] for t in d["tools"] for q in t["queries"]}
PRE='def ascii_downcase: explode | map(if (. >= 65 and . <= 90) or (. >= 192 and . <= 222 and . != 215) then .+32 else . end) | implode; '
bad=0
for n,e in enumerate(d["examples"]):
    if e["filter"] is None:
        print(n,"NULL",e["question"]);continue
    inp={k:Q[k] for k in e["queries"]}
    r=subprocess.run(["jq","-c",PRE+e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    out=r.stdout.strip()
    ok=r.returncode==0 and out.count("\n")==0 and out!=""
    if ok:
        o=json.loads(out)
        ok=isinstance(o,dict) and set(o)==set(e["schema"]["properties"]) and all(v is not None for v in o.values())
    if not ok: bad+=1
    print(n,"OK " if ok else "BAD",e["question"],"=>",out or r.stderr.strip())
print("bad",bad)
