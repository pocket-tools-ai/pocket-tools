// build_plan_rows.cjs <out.jsonl>: free row judgements from the planner's training plans. A gold jq plan that
// filters one query with select(...) says, for every record, whether it counts for that ask; the ask's own
// words become the condition. Plans that filter on dates are left out (dates are SQL's job, not the judge's).
const fs = require("fs"); const { execFileSync } = require("child_process"); const out = process.argv[2];
const show = (v) => (Array.isArray(v) ? v.join(", ") : v === null ? "" : String(v));
function condition(filter) { const at = filter.indexOf("select("); if (at < 0) return null; let depth = 0;
  for (let i = at + 6; i < filter.length; i++) { if (filter[i] === "(") depth++; else if (filter[i] === ")") { depth--; if (depth === 0) return { cond: filter.slice(at + 7, i), before: filter.slice(0, at) }; } } return null; }
const lines = []; let used = 0, skipped = 0; const programs = [], metas = [];
for (const line of fs.readFileSync(`${__dirname}/../../plan/train3.jsonl`, "utf8").split("\n").filter(Boolean)) {
  const c = JSON.parse(line); const f = c.gold.filtre; if (!f || c.gold.consultes.length !== 1) continue;
  const found = condition(f); const q = c.ask.queries.find((x) => x.name === c.gold.consultes[0]);
  if (!found || !q || /"\d{4}-\d{2}/.test(found.cond) || !new RegExp(`\\.${q.name}\\[\\]\\s*\\|\\s*$`).test(found.before.replace(/^[\[\s(]*(first\()?/, ".").replace(/^\.+/, ".")) && !found.before.includes(`.${q.name}[]`)) { skipped++; continue; }
  metas.push({ c, q, cond: found.cond });
}
// One jq process for all: each input is a query's records; the program picks the condition by index.
const input = metas.map((m, i) => JSON.stringify({ i, rows: m.q.records })).join("\n");
const program = "[.rows[] | (try (" + "COND" + ") catch null)]";
for (let i = 0; i < metas.length; i++) {
  const m = metas[i]; let flags;
  try { flags = JSON.parse(execFileSync("jq", ["-c", `[.[] | (try (${m.cond}) catch null)]`], { input: JSON.stringify(m.q.records), encoding: "utf8" })); } catch { skipped++; continue; }
  if (flags.some((x) => typeof x !== "boolean") || !flags.some(Boolean)) { skipped++; continue; }
  used++; const no = flags.map((x, j) => (x ? -1 : j)).filter((j) => j >= 0).sort(() => Math.random() - 0.5).slice(0, Math.max(2, 2 * flags.filter(Boolean).length));
  m.q.records.forEach((r, j) => { if (flags[j] || no.includes(j)) lines.push(JSON.stringify({ a: Object.entries(r).map(([k, v]) => `${k}: ${show(v)}`).join("\n"), b: `aquest registre compta per a: ${m.c.ask.instruction}`, label: flags[j] ? "yes" : "no" })); });
}
fs.writeFileSync(out, lines.join("\n") + "\n");
console.log(`${used} plans used, ${skipped} left out; ${lines.length} rows, ${lines.filter((l) => l.includes('"label":"yes"')).length} fit`);
