const {execFileSync} = require("child_process"); const fs = require("fs");
const L = require("./t17_lib.cjs");
const mods = ["a","b","c","d","e","f"].map(x => require(`./t17_${x}.cjs`));
const records = {}; for (const m of mods) for (const q of m.tool.queries) records[q.name] = q.records;
const out = {date: L.TODAY, tools: mods.map(m => m.tool), examples: []};
let dropped = 0; const seenQ = new Set();
for (const m of mods) for (const e of m.examples) {
  const sc = L.schema(e.props); let ok = true, res = "";
  if (e.filter !== null) {
    const input = Object.fromEntries(e.queries.map(q => [q, records[q]]));
    try {
      res = execFileSync("jq", ["-c", e.filter], {input: JSON.stringify(input)}).toString().trim();
      const o = JSON.parse(res);
      const keys = Object.keys(o).sort().join(), want = Object.keys(sc.properties).sort().join();
      if (keys !== want || Object.values(o).some(v => v === null)) { ok = false; res += " BADSHAPE"; }
      for (const [n, t] of e.props) { const v = o[n]; const tt = t==="strings"?Array.isArray(v):t==="date"||t==="string"?typeof v==="string":t==="boolean"?typeof v==="boolean":typeof v==="number"; if (!tt) { ok=false; res += " BADTYPE "+n; } }
    } catch (err) { ok = false; res = "ERR " + String(err.stderr||err).slice(0,200); }
  }
  if (seenQ.has(e.question)) { ok = false; res += " DUP"; }
  seenQ.add(e.question);
  console.log((ok ? "ok  " : "BAD ") + e.question + "  =>  " + res);
  if (!ok) { dropped++; continue; }
  out.examples.push({question: e.question, schema: sc, queries: e.queries, filter: e.filter});
}
fs.writeFileSync("t17.json", JSON.stringify(out, null, 1));
console.log("done", out.examples.length, "dropped", dropped);
