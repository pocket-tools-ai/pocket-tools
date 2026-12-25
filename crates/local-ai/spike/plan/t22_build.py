import json, subprocess, sys
from t22_data import *
from t22_ex import EX
JQ=sys.argv[1] if len(sys.argv)>1 else "jq"
TYPES={"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},"a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
allq={n:r for _,qs in TOOLS for n,_,r in qs}
def schema(spec):
    props={};
    for p in spec.split(","):
        k,t=p.split(":"); props[k]=TYPES[t]
    return {"type":"object","properties":props,"required":list(props)}
def chk(t,v):
    return {"s":isinstance(v,str),"n":isinstance(v,(int,float)) and not isinstance(v,bool),"i":isinstance(v,int) and not isinstance(v,bool),"b":isinstance(v,bool),"a":isinstance(v,list) and all(isinstance(x,str) for x in v),"d":isinstance(v,str) and len(v)==10}[t]
out=[];dropped=0
for q,spec,qs,f in EX:
    ex={"question":q,"schema":schema(spec),"queries":qs,"filter":f}
    if f is not None:
        inp={n:allq[n] for n in qs}
        p=subprocess.run([JQ,"-c",f],input=json.dumps(inp),capture_output=True,text=True)
        ok=p.returncode==0 and p.stdout.strip()!=""
        if ok:
            o=json.loads(p.stdout)
            types=dict(x.split(":") for x in spec.split(","))
            ok=isinstance(o,dict) and set(o)==set(types) and all(chk(types[k],o[k]) for k in o)
        print(("OK  " if ok else "BAD ")+q+"  =>  "+(p.stdout.strip() if ok or p.returncode==0 else p.stderr.strip()))
        if not ok: dropped+=1; continue
    else:
        print("NULL "+q)
    out.append(ex)
tools=[{"name":n,"queries":[{"name":a,"description":d,"records":r} for a,d,r in qs]} for n,qs in TOOLS]
json.dump({"date":D,"tools":tools,"examples":out},open("t22.json","w"),ensure_ascii=False,indent=1)
print("done",len(out),"dropped",dropped)
