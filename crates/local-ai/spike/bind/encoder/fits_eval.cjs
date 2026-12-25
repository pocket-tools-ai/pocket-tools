// fits_eval.cjs <fits.jsonl> <probs.txt> <reference.json> <out judged.json> <name>: how a row judge agrees with
// the reference judgements, and writes its answers for the runner (FITS=model:<out>).
const fs = require("fs"); const [keysPath, probsPath, refPath, out, name] = process.argv.slice(2);
const keys = fs.readFileSync(keysPath, "utf8").split("\n").filter(Boolean); const p = fs.readFileSync(probsPath, "utf8").split("\n").filter(Boolean).map(Number);
if (p.length !== keys.length) throw new Error(`${p.length} scores for ${keys.length} questions`);
const ref = JSON.parse(fs.readFileSync(refPath, "utf8")); fs.writeFileSync(out, JSON.stringify(Object.fromEntries(keys.map((k, i) => [k, p[i]]))));
const rows = keys.map((k, i) => ({ yes: ref[k] === 1, p: p[i] }));
const at = (t) => { const tp = rows.filter((r) => r.yes && r.p >= t).length, fp = rows.filter((r) => !r.yes && r.p >= t).length, fn = rows.filter((r) => r.yes && r.p < t).length; return `agrees on ${rows.length - fp - fn}/${rows.length} (${(100 * (rows.length - fp - fn) / rows.length).toFixed(1)}%): finds ${tp}/${tp + fn} of the rows that fit, and wrongly accepts ${fp}/${rows.length - tp - fn} that don't`; };
let above = 0, total = 0; for (const y of rows.filter((r) => r.yes)) for (const n of rows.filter((r) => !r.yes)) { total++; above += y.p > n.p ? 1 : y.p === n.p ? 0.5 : 0; }
console.log(`${name}\n  at 0.5: ${at(0.5)}\n  a row that fits outranks one that doesn't ${(100 * above / total).toFixed(1)}% of the time`);
