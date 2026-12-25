import json,subprocess,sys
JQ=sys.argv[1]
d=json.load(open("t63.json"))
data={q["name"]:q["records"] for t in d["tools"] for q in t["queries"]}
bad=0;rows=[]
for e in d["examples"]:
    if e["filter"] is None: continue
    inp={n:data[n] for n in e["queries"]}
    r=subprocess.run([JQ,"-c",e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    if r.returncode: print("ERR",e["question"],r.stderr);bad+=1;continue
    o=json.loads(r.stdout)
    props=e["schema"]["properties"]
    ok=isinstance(o,dict) and set(o)==set(props)
    if ok:
        for k,p in props.items():
            v=o[k];t=p["type"]
            ok&={"integer":isinstance(v,int) and not isinstance(v,bool),"number":isinstance(v,(int,float)) and not isinstance(v,bool),"string":isinstance(v,str),"boolean":isinstance(v,bool),"array":isinstance(v,list)}[t]
    if not ok: print("BAD",e["question"],o);bad+=1
    rows.append((e["question"],e["filter"],o))
for q,f,o in rows: print(json.dumps(o,ensure_ascii=False),"|",q)
print("bad",bad)
