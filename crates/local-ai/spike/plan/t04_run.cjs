const {tools, db} = require("./t04_data.cjs");
const items = require("./t04_ex.cjs");
const {spawnSync} = require("child_process");
const fs = require("fs");
const eq = (a,b) => typeof a==="number"&&typeof b==="number" ? Math.abs(a-b)<1e-9 : JSON.stringify(a)===JSON.stringify(b);
const kept=[]; let dropped=0;
items.forEach((it,i)=>{
  const e=it.ex;
  if (e.filter===null) { kept.push(e); return; }
  const input={}; e.queries.forEach(n=>input[n]=db[n]);
  const r=spawnSync("jq",["-c",e.filter],{input:JSON.stringify(input),encoding:"utf8"});
  let ok=false, msg="";
  if (r.status!==0) msg="JQ ERROR "+r.stderr;
  else {
    const o=JSON.parse(r.stdout), keys=Object.keys(e.schema.properties);
    const k=Object.keys(o);
    if (k.length!==keys.length||!keys.every(x=>k.includes(x))) msg="KEYS "+r.stdout;
    else if (k.some(x=>o[x]===null)) msg="NULL "+r.stdout;
    else if (!Object.keys(it.expect).every(x=>eq(o[x],it.expect[x]))) msg="MISMATCH "+r.stdout+" expected "+JSON.stringify(it.expect);
    else ok=true;
  }
  if(ok) kept.push(e); else {dropped++; console.log(i,e.question,msg);}
});
fs.writeFileSync("t04.json", JSON.stringify({date:"2027-03-16",tools,examples:kept},null,1));
console.log("done",kept.length,"dropped",dropped);
