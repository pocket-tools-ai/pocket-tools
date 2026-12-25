const fs = require("fs");
const { execFileSync } = require("child_process");
const { tools, examples } = require("./t24_data.cjs");
require("./t24_ex.cjs");
const recs = {};
for (const t of tools) for (const q of t.queries) recs[q.name] = q.records;
const TY = (v) => Array.isArray(v) ? "array" : typeof v === "number" ? (Number.isInteger(v) ? "integer" : "number") : typeof v;
const kept = [], dropped = [];
const verbose = process.argv[2] === "show";
for (const e of examples) {
  const keys = Object.keys(e.schema.properties);
  if (e.filter === null) { kept.push(e); if (verbose) console.log("UNANS |", e.question); continue; }
  const input = Object.fromEntries(e.queries.map((q) => [q, recs[q]]));
  let out;
  try {
    out = JSON.parse(execFileSync("jq", ["-c", e.filter], { input: JSON.stringify(input) }).toString());
  } catch (err) { dropped.push([e.question, "jq fail " + String(err.stderr || err).slice(0, 120)]); continue; }
  let ok = out && typeof out === "object" && !Array.isArray(out) && keys.length === Object.keys(out).length && keys.every((k) => k in out && out[k] !== null);
  if (ok) for (const k of keys) {
    const want = e.schema.properties[k].type, got = TY(out[k]);
    if (!(want === got || (want === "number" && got === "integer"))) ok = false;
  }
  if (!ok) { dropped.push([e.question, "shape " + JSON.stringify(out)]); continue; }
  kept.push(e);
  if (verbose) console.log(e.question, "=>", JSON.stringify(out));
}
const outPath = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t24.json";
fs.writeFileSync(outPath, JSON.stringify({ date: "2027-05-27", tools, examples: kept }, null, 1));
console.error("kept", kept.length, "dropped", dropped.length, JSON.stringify(dropped));
