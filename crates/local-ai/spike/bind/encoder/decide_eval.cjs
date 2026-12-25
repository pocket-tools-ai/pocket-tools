// decide_eval.cjs <decisions_test.jsonl> <probs.txt>: how often the encoder
// reads exactly the right queries for an ask, and picks the right operation
// for an answer field; and what both being right allows at best.
const fs = require("fs"); const [pairsPath, probsPath] = process.argv.slice(2);
const rows = fs.readFileSync(pairsPath, "utf8").split("\n").filter(Boolean).map(JSON.parse);
const p = fs.readFileSync(probsPath, "utf8").split("\n").filter(Boolean).map(Number);
if (p.length !== rows.length) throw new Error(`${p.length} scores for ${rows.length} pairs`);
const groups = new Map(); rows.forEach((r, i) => { if (!groups.has(r.group)) groups.set(r.group, []); groups.get(r.group).push({ ...r, p: p[i] }); });
const tally = {}; const add = (key, ok) => { tally[key] = tally[key] || [0, 0]; tally[key][0] += ok; tally[key][1]++; };
const askOk = new Map();
for (const [group, options] of groups) {
  const [ask, what] = group.split("/"); const set = ask.split("#")[0]; const held = /^final_[d-g]/.test(set) ? "sets never read" : "sets used for tuning before";
  if (what === "q") {
    const gold = options.filter((o) => o.label === "yes"); const said = options.filter((o) => o.p >= 0.5);
    const exact = gold.length === said.length && gold.every((o) => o.p >= 0.5);
    add("queries, exact set", exact); add(`queries, ${held}`, exact); add(gold.length === 0 ? "queries: nothing to read" : gold.length === 1 ? "queries: one to read" : "queries: several to read", exact);
    if (gold.length === 1) add("queries: one to read, top choice right", [...options].sort((a, b) => b.p - a.p)[0].label === "yes");
    askOk.set(ask, (askOk.get(ask) ?? true) && exact);
    if (!exact && process.env.VERBOSE) console.log(`  ✗ ${ask} ${options[0].a.split("\n")[0]} | gold ${gold.map((o) => o.option)} | said ${said.map((o) => `${o.option} ${o.p.toFixed(2)}`)}`);
  } else {
    const best = [...options].sort((a, b) => b.p - a.p)[0]; const gold = options.find((o) => o.label === "yes");
    add("operation", best.label === "yes"); add(`operation is ${gold.option}`, best.label === "yes"); if (best.label !== "yes") add(`  said ${best.option} for ${gold.option}`, 1);
    askOk.set(ask, (askOk.get(ask) ?? true) && best.label === "yes");
    if (best.label === "yes") add(best.p >= 0.9 ? "operation right, sure (≥0.9)" : "operation right, unsure", 1); else add(best.p >= 0.9 ? "operation wrong, sure (≥0.9)" : "operation wrong, unsure", 1);
  }
}
for (const [key, [ok, n]] of Object.entries(tally)) console.log(key.startsWith("  ") || /sure/.test(key) ? `${key}: ${n}` : `${key}: ${ok}/${n} (${(100 * ok / n).toFixed(1)}%)`);
const all = [...askOk.values()]; console.log(`asks where every decision checked was right: ${all.filter(Boolean).length}/${all.length} (${(100 * all.filter(Boolean).length / all.length).toFixed(1)}%)`);
