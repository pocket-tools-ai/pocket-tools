const {execFileSync} = require("child_process");
const fs = require("fs");
const tools = require("./t29_data.cjs");
const ex = require("./t29_ex.cjs");
const recs = {}; for (const t of tools) for (const q of t.queries) recs[q.name] = q.records;
const TY = {string:{type:"string"}, integer:{type:"integer"}, number:{type:"number"}, boolean:{type:"boolean"}, strings:{type:"array",items:{type:"string"}}, date:{type:"string",description:"AAAA-MM-DD"}};
const ok = (a, b) => typeof a === "number" && typeof b === "number" ? Math.abs(a-b) < 1e-9 : Array.isArray(a) ? Array.isArray(b) && a.length===b.length && a.every((x,i)=>ok(x,b[i])) : a && typeof a==="object" ? b && typeof b==="object" && Object.keys(a).length===Object.keys(b).length && Object.keys(a).every(k=>ok(a[k],b[k])) : a===b;
const out = []; let dropped = 0;
for (const e of ex) {
  const schema = {type:"object", properties:Object.fromEntries(Object.entries(e.props).map(([k,v])=>[k,TY[v]])), required:Object.keys(e.props)};
  if (e.f === null) { out.push({question:e.q, schema, queries:[], filter:null}); continue; }
  const input = Object.fromEntries(e.queries.map(q => [q, recs[q]]));
  let res;
  try { res = JSON.parse(execFileSync("jq", ["-c", e.f], {input: JSON.stringify(input)}).toString()); } catch (err) { console.log("FAIL", e.q, String(err.stderr||err).slice(0,200)); dropped++; continue; }
  const keys = Object.keys(res||{}).sort().join(), want = Object.keys(e.props).sort().join();
  if (keys !== want || Object.values(res).some(v => v === null)) { console.log("SHAPE", e.q, JSON.stringify(res)); dropped++; continue; }
  if (!ok(res, e.exp)) { console.log("MISMATCH", e.q, JSON.stringify(res), JSON.stringify(e.exp)); dropped++; continue; }
  out.push({question:e.q, schema, queries:e.queries, filter:e.f});
}
fs.writeFileSync("t29.json", JSON.stringify({date:"2026-11-24", tools, examples:out}, null, 1));
console.log("done", out.length, "dropped", dropped);
