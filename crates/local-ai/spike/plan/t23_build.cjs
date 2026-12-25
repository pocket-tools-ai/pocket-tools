const { execFileSync } = require("child_process");
const fs = require("fs");
const { Q, data, desc, tools } = require("./t23_data.cjs");
const ex = require("./t23_examples.cjs");
const T = {s:{type:"string"}, n:{type:"number"}, i:{type:"integer"}, b:{type:"boolean"}, a:{type:"array",items:{type:"string"}}, d:{type:"string",description:"AAAA-MM-DD"}};
const out = [], dropped = [];
for (const e of ex) {
  const props = {}; const names = [];
  for (const p of e.sch.split(",")) { const [n,t] = p.split(":"); props[n] = T[t]; names.push(n); }
  const schema = {type:"object", properties: props, required: names};
  let filter = e.filter, queries = [];
  if (filter) {
    filter = filter.replace(/@([A-Z])/g, (_, k) => { if (!queries.includes(Q[k])) queries.push(Q[k]); return "." + Q[k]; });
    const input = Object.fromEntries(queries.map(q => [q, data[Object.keys(Q).find(k => Q[k]===q)]]));
    let res;
    try { res = execFileSync("jq", ["-c", filter], {input: JSON.stringify(input)}).toString().trim(); }
    catch (err) { dropped.push([e.question, "jq fail"]); continue; }
    const o = JSON.parse(res);
    const ks = Object.keys(o).sort().join(), want = [...names].sort().join();
    const ok = ks === want && Object.values(o).every((v, i) => v !== null) && names.every(n => {
      const v = o[n], t = e.sch.split(",").find(p=>p.startsWith(n+":")).split(":")[1];
      return t==="a" ? Array.isArray(v) && v.length>0 : t==="b" ? typeof v==="boolean" : t==="i" ? Number.isInteger(v) : t==="n" ? typeof v==="number" : typeof v==="string";
    });
    if (!ok) { dropped.push([e.question, "shape " + res]); continue; }
    console.log(e.question + "  =>  " + res);
  }
  out.push({question: e.question, schema, queries, filter});
}
const file = {date: "2026-12-09",
 tools: tools.map(([name, ks]) => ({name, queries: ks.map(k => ({name: Q[k], description: desc[k], records: data[k]}))})),
 examples: out};
fs.writeFileSync(__dirname + "/t23.json", JSON.stringify(file, null, 1));
console.log("done", out.length, "dropped", dropped.length, JSON.stringify(dropped));
