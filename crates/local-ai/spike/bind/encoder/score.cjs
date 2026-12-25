// score.cjs <pairs.jsonl> <probs.txt> <name>: accuracy at 0.5 and at the best threshold, by relation, and how right it is when sure.
const fs = require("fs"); const [pairsPath, probsPath, name] = process.argv.slice(2);
const pairs = fs.readFileSync(pairsPath, "utf8").split("\n").filter(Boolean).map(JSON.parse);
const p = fs.readFileSync(probsPath, "utf8").split("\n").filter(Boolean).map(Number);
if (p.length !== pairs.length) throw new Error(`${p.length} scores for ${pairs.length} pairs`);
const rows = pairs.map((x, i) => ({ ...x, p: p[i] })).filter((x) => x.label !== "maybe");
const acc = (t) => rows.filter((x) => (x.label === "yes") === (x.p >= t)).length;
let best = { r: -1 }; for (const t of [...new Set(rows.map((x) => x.p))].sort((a, b) => a - b)) { const r = acc(t); if (r > best.r) best = { r, t }; }
const rel = [...new Set(rows.map((x) => x.relation + "/" + x.label))];
const line = (t) => `${acc(t)}/${rows.length} (${(100 * acc(t) / rows.length).toFixed(1)}%) says yes: ${rel.map((r) => { const of = rows.filter((x) => x.relation + "/" + x.label === r); return `${r} ${of.filter((x) => x.p >= t).length}/${of.length}`; }).join(", ")}`;
console.log(`${name}\n  at 0.50: ${line(0.5)}\n  best threshold ${best.t}: ${line(best.t)}`);
const sorted = [...rows].sort((a, b) => b.p - a.p); const yes = rows.filter((x) => x.label === "yes").length;
// ranking quality: chance a real match scores above a non-match
let above = 0, total = 0; const ys = rows.filter((x) => x.label === "yes"), ns = rows.filter((x) => x.label === "no");
for (const y of ys) for (const n of ns) { total++; above += y.p > n.p ? 1 : y.p === n.p ? 0.5 : 0; }
console.log(`  a real match outranks a non-match ${(100 * above / total).toFixed(1)}% of the time (${yes} yes, ${rows.length - yes} no)`);
