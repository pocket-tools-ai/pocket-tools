// build_rows.cjs <judged.json> <out.jsonl> [keys out]: row judgements ({[condition, record JSON]: 0|1}) as
// pairs for a small judge: a = the record as "field: value" lines, b = the condition, label yes/no.
const fs = require("fs"); const [judgedPath, out, keysOut] = process.argv.slice(2);
const judged = JSON.parse(fs.readFileSync(judgedPath, "utf8"));
const show = (v) => (Array.isArray(v) ? v.join(", ") : v === null ? "" : String(v));
const keys = Object.keys(judged);
fs.writeFileSync(out, keys.map((k) => { const [condition, row] = JSON.parse(k); return JSON.stringify({ a: Object.entries(JSON.parse(row)).map(([f, v]) => `${f}: ${show(v)}`).join("\n"), b: condition, label: judged[k] ? "yes" : "no" }); }).join("\n") + "\n");
if (keysOut) fs.writeFileSync(keysOut, keys.join("\n") + "\n");
console.log(out.split("/").pop(), keys.length, "rows,", keys.filter((k) => judged[k]).length, "fit");
