import json,subprocess
d=json.load(open("t06_full.json"))
recs={q["name"]:q["records"] for t in d["tools"] for q in t["queries"]}
bad=[];keep=[]
for i,e in enumerate(d["examples"]):
    if e["filter"] is None:
        keep.append(e);print(i,"UNANS",e["question"]);continue
    inp={q:recs[q] for q in e["queries"]}
    r=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    ok=r.returncode==0
    if ok:
        o=json.loads(r.stdout)
        ok=isinstance(o,dict) and set(o)==set(e["schema"]["properties"]) and all(v is not None for v in o.values())
    if ok: keep.append(e)
    else: bad.append(i)
    print(i,e["question"],"=>",r.stdout.strip() if ok else "FAIL "+r.stderr.strip()+r.stdout.strip())
d["examples"]=keep
json.dump(d,open("t06.json","w"),ensure_ascii=False,indent=1)
print("kept",len(keep),"dropped",len(bad))
