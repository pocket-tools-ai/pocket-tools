// build_blind.cjs <scratch> <n>...: the phones whose asks were written blind
// (from one line per tool, no data) as test sets. Two solvers read the data
// independently; an ask is kept when both give the same answer, or both say
// the phone cannot answer it. Writes ../plan/multi_<n>.jsonl.
const fs = require("fs"); const [S, ...phones] = process.argv.slice(2);
const text = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase().trim();
function same(a, b) {
  if (a === null || b === null || a === undefined || b === undefined) return a === b;
  if (typeof a === "number" && typeof b === "number") return Math.abs(a - b) < 0.011;
  if (typeof a === "string" && typeof b === "string") return text(a) === text(b);
  if (Array.isArray(a) && Array.isArray(b)) return JSON.stringify([...new Set(a.map(text))].sort()) === JSON.stringify([...new Set(b.map(text))].sort());
  return JSON.stringify(a) === JSON.stringify(b);
}
const agree = (a, b) => (a === null || b === null ? a === b : Object.keys(a).length === Object.keys(b).length && Object.keys(a).every((k) => same(a[k], b[k])));
const totals = { asks: 0, kept: 0, null: 0, differ: 0, oneNull: 0 }; const kinds = {};
for (const n of phones) {
  const world = JSON.parse(fs.readFileSync(`${S}/multi_${n}/world.json`, "utf8")); const asks = JSON.parse(fs.readFileSync(`${S}/blind_${n}/asks.json`, "utf8"));
  const [A, B] = ["A", "B"].map((w) => JSON.parse(fs.readFileSync(`${S}/solve${w}_${n}/answers.json`, "utf8")));
  const queries = world.tools.flatMap((t) => t.queries.map((q) => ({ name: q.name, tool: t.name, description: q.description, records: q.records })));
  const lines = []; const dropped = [];
  for (const a of asks) {
    totals.asks++; const [x, y] = [A[a.id]?.answer ?? null, B[a.id]?.answer ?? null];
    if (!agree(x, y)) { if (x === null || y === null) totals.oneNull++; else totals.differ++; dropped.push({ id: a.id, instruction: a.instruction, A: x, B: y, noteA: A[a.id]?.note, noteB: B[a.id]?.note }); continue; }
    totals.kept++; if (x === null) totals.null++; kinds[a.kind] = (kinds[a.kind] || 0) + 1;
    lines.push(JSON.stringify({ ask: { date: world.today, instruction: a.instruction, schema: a.schema, queries }, expected: x, needs: Object.keys(A[a.id]?.rows || {}), kind: x === null ? "none" : a.kind, id: a.id }));
  }
  fs.writeFileSync(`${__dirname}/../plan/multi_${n}.jsonl`, lines.join("\n") + "\n"); fs.writeFileSync(`${S}/multi_${n}/dropped.json`, JSON.stringify(dropped, null, 1));
  console.log(`phone ${n}: kept ${lines.length}/${asks.length}`);
}
console.log(`total: ${totals.kept}/${totals.asks} kept (${totals.null} of them "the phone cannot answer"); dropped ${totals.differ} where the two answers differ and ${totals.oneNull} where only one solver answered`);
console.log("kept by kind as written:", JSON.stringify(kinds));
