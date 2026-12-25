const { spawnSync } = require("child_process");
const fs = require("fs");
const dir = __dirname;
const tools = [], raw = [];
for (const f of ["t05_data1.cjs", "t05_data2.cjs", "t05_data3.cjs"]) {
  const m = require(dir + "/" + f);
  tools.push(...m.tools); raw.push(...m.examples);
}
const records = {};
for (const t of tools) for (const q of t.queries) records[q.name] = q.records;
const T = { s: ["string"], n: ["number"], i: ["integer"], b: ["boolean"], a: ["array"], d: ["string"] };
const mkSchema = (s) => {
  const properties = {}, required = [];
  for (const p of s.split(",")) {
    const [n, t] = p.split(":");
    properties[n] = t === "a" ? { type: "array", items: { type: "string" } } : { type: T[t][0] };
    if (t === "d") properties[n].description = "AAAA-MM-DD";
    required.push(n);
  }
  return { type: "object", properties, required };
};
const hasNull = (v) => v === null || (Array.isArray(v) && v.some(hasNull)) || (typeof v === "object" && v !== null && Object.values(v).some(hasNull));
const kept = [], log = [];
let dropped = 0;
for (const e of raw) {
  const schema = mkSchema(e.schema);
  const ex = { question: e.question, schema, queries: e.queries, filter: e.filter };
  let status = "ok", out = null;
  if (e.filter !== null) {
    const input = {};
    for (const q of e.queries) input[q] = records[q];
    const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
    if (r.status !== 0) status = "FAIL jq: " + r.stderr.trim();
    else {
      try {
        out = JSON.parse(r.stdout);
        const keys = Object.keys(out).sort().join(), want = Object.keys(schema.properties).sort().join();
        if (typeof out !== "object" || Array.isArray(out) || keys !== want) status = "FAIL keys " + keys;
        else if (hasNull(out)) status = "FAIL null";
        else for (const [k, p] of Object.entries(schema.properties)) {
          const v = out[k];
          const okT = p.type === "integer" ? Number.isInteger(v) : p.type === "array" ? Array.isArray(v) && v.every((x) => typeof x === "string") : typeof v === p.type;
          if (!okT) status = "FAIL type " + k;
          if (p.description && !/^\d{4}-\d\d-\d\d$/.test(v)) status = "FAIL date " + k;
        }
      } catch (err) { status = "FAIL parse " + r.stdout; }
    }
  }
  if (status !== "ok") dropped++; else kept.push(ex);
  log.push(`${status}\t${e.question}\t${JSON.stringify(out)}`);
}
// queries unique & record counts
for (const t of tools) for (const q of t.queries) if (q.records.length < 6 || q.records.length > 12) log.push("BAD record count " + q.name);
fs.writeFileSync(dir + "/t05_report.txt", log.map((l, i) => i + 1 + "\t" + l).join("\n"));
fs.writeFileSync(dir + "/t05.json", JSON.stringify({ date: "2026-09-24", tools, examples: kept }, null, 1));
console.log("kept", kept.length, "dropped", dropped, "total", raw.length);
