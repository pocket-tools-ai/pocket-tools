// build_decisions.cjs <scratch> <out dir>: turns planning into yes/no pairs a
// small encoder can score. Decision 1: should this query be read for this
// ask. Decision 2: how each answer field is computed (sum, count, list, one
// record's value, yes/no). Training pairs come from the planner's training
// plans (jq); test pairs from the held-out asks, with the operation read off
// glue that answered them correctly.
const fs = require("fs"); const [scratch, out] = process.argv.slice(2);
const plan = `${__dirname}/../../plan`;
const OPS = { sum: "la suma d'un camp numèric de diversos registres", count: "un recompte: quants registres hi ha", list: "una llista amb valors de diversos registres", pick: "un valor copiat d'un sol registre", flag: "sí o no, segons si algun registre ho compleix" };
const askText = (ask) => `Pregunta: ${ask.instruction}\nCamps de la resposta: ${Object.keys(ask.schema.properties).join(", ")}`;
const queryText = (q) => `Eina ${q.tool || ""}, consulta ${q.name}: ${q.description}`;
const fieldText = (ask, field) => `Pregunta: ${ask.instruction}\nCamp de la resposta: ${field} (${ask.schema.properties[field].type})`;
function topLevel(text, separator) { const parts = []; let depth = 0, from = 0, quote = false;
  for (let i = 0; i < text.length; i++) { const c = text[i]; if (c === '"' && text[i - 1] !== "\\") quote = !quote; if (quote) continue;
    if ("([{".includes(c)) depth++; else if (")]}".includes(c)) depth--; else if (depth === 0 && text.startsWith(separator, i)) { parts.push(text.slice(from, i)); from = i + separator.length; } }
  parts.push(text.slice(from)); return parts.map((p) => p.trim()); }
function opOfJq(expr, type) {
  if (/\badd\b/.test(expr) && /length/.test(expr)) return null;
  if (/\badd\b/.test(expr)) return "sum"; if (/\|\s*length\s*\)?\s*$/.test(expr) || /length\)?$/.test(expr)) return type === "boolean" ? "flag" : "count";
  if (type === "boolean" || /\bany\b|\ball\b/.test(expr)) return "flag";
  if (type === "array" || expr.startsWith("[")) return "list"; return "pick"; }
function opsOfFilter(filter, schema) {
  const stages = topLevel(filter, "|"); const last = stages[stages.length - 1];
  if (!last.startsWith("{") || !last.endsWith("}")) return null;
  const ops = {};
  for (const part of topLevel(last.slice(1, -1), ",")) { const at = part.indexOf(":"); if (at < 0) return null; const key = part.slice(0, at).trim().replace(/"/g, ""); if (!schema.properties[key]) return null;
    const op = opOfJq(part.slice(at + 1).trim(), schema.properties[key].type); if (!op) return null; ops[key] = stages.length > 1 && op === "pick" ? "pick" : op; }
  return ops; }
function opOfSql(expr, type) {
  const e = expr.toUpperCase();
  if (/\bAVG\(|\/\s*COUNT/.test(e)) return null; if (/\bSUM\(|\bTOTAL\(/.test(e)) return "sum"; if (/JSON_GROUP_ARRAY/.test(e)) return "list";
  if (type === "boolean") return "flag"; if (/\bCOUNT\(/.test(e)) return "count"; return "pick"; }
function opsOfSql(sql, schema) { const ops = {}; let rest = sql.replace(/^\s*(WITH[\s\S]*?\)\s*)?SELECT\s+/i, ""); const from = topLevel(rest, " FROM ")[0];
  for (const part of topLevel(from, ",")) { const m = part.match(/^([\s\S]*)\s+AS\s+"?(\w+)"?\s*$/i); if (!m || !schema.properties[m[2]]) return null; const op = opOfSql(m[1], schema.properties[m[2]].type); if (!op) return null; ops[m[2]] = op; }
  return Object.keys(ops).length === Object.keys(schema.properties).length ? ops : null; }
const pairs = (c, ops, group) => { const rows = [];
  for (const q of c.ask.queries) rows.push({ task: "query", group: `${group}/q`, a: askText(c.ask), b: queryText(q), label: c.needs.includes(q.name) ? "yes" : "no", option: q.name });
  if (ops) for (const [field, gold] of Object.entries(ops)) for (const [op, text] of Object.entries(OPS)) rows.push({ task: "op", group: `${group}/${field}`, a: fieldText(c.ask, field), b: text, label: op === gold ? "yes" : "no", option: op });
  return rows; };
let train = [], skipped = 0;
fs.readFileSync(`${plan}/train3.jsonl`, "utf8").split("\n").filter(Boolean).forEach((line, i) => { const c = JSON.parse(line); const ops = c.gold.filtre ? opsOfFilter(c.gold.filtre, c.ask.schema) : null; if (c.gold.filtre && !ops) skipped++; train.push(...pairs({ ask: c.ask, needs: c.gold.consultes }, ops, `train${i}`)); });
fs.writeFileSync(`${out}/decisions_train.jsonl`, train.map((r) => JSON.stringify(r)).join("\n") + "\n");
const scores = Object.fromEntries(fs.readFileSync(`${out}/glue_scores.txt`, "utf8").split("\n").filter(Boolean).map((l) => { const s = JSON.parse(l.slice(6)); return [`${s.set}#${s.id}`, s.good]; }));
let test = [], withOps = 0, cases = 0;
for (const set of ["dev_hand", "dev_blind", "final_a", "final_b", "final_c", "final_d", "final_e", "final_f", "final_g"]) {
  const glue = JSON.parse(fs.readFileSync(`${scratch}/gluesqls_${set}/glue.json`, "utf8"));
  fs.readFileSync(`${plan}/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse).forEach((c, id) => { cases++; let ops = null; try { if (glue[id] && scores[`${set}#${id}`] && c.expected !== null) ops = opsOfSql(glue[id], c.ask.schema); } catch {} if (ops) withOps++; test.push(...pairs(c, ops, `${set}#${id}`)); }); }
fs.writeFileSync(`${out}/decisions_test.jsonl`, test.map((r) => JSON.stringify(r)).join("\n") + "\n");
const count = (rows, task) => rows.filter((r) => r.task === task).length;
console.log(`train: ${count(train, "query")} query pairs, ${count(train, "op")} operation pairs (${skipped} plans whose operation could not be read)`);
console.log(`test: ${cases} asks, ${count(test, "query")} query pairs, ${withOps} asks with operations read from correct glue, ${count(test, "op") / 5} fields`);
const dist = {}; test.filter((r) => r.task === "op" && r.label === "yes").forEach((r) => dist[r.option] = (dist[r.option] || 0) + 1); console.log("test operations:", JSON.stringify(dist));
const tdist = {}; train.filter((r) => r.task === "op" && r.label === "yes").forEach((r) => tdist[r.option] = (tdist[r.option] || 0) + 1); console.log("train operations:", JSON.stringify(tdist));
