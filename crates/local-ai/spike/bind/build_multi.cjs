// build_multi.cjs <scratch> <n>...: the multi-tool phones as test sets,
// keeping the asks whose two independently written answers are the same.
const fs = require("fs");
const { DatabaseSync } = require("node:sqlite");
const [scratch, ...phones] = process.argv.slice(2);
const plain = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
function has(held, wanted) { if (Array.isArray(held)) return held.some((i) => has(i, wanted)); if (held == null) return false; const [t, p] = [plain(held), plain(wanted).trim()]; if (!p) return false; if (t.includes(p)) return true; const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w)); const words = t.split(/[^a-z0-9]+/); return stems.every((s) => words.some((w) => w.startsWith(s))); }
function answer(queries, sql, schema) {
  if (!sql) return null;
  const db = new DatabaseSync(":memory:");
  db.function("about", (held, wanted) => { let v = held; try { if (typeof held === "string" && held.startsWith("[")) v = JSON.parse(held); } catch {} return has(v, wanted) ? 1 : 0; });
  for (const q of queries) { const cols = [...new Set(q.records.flatMap((r) => Object.keys(r)))]; db.exec(`CREATE TABLE "${q.name}" (${cols.map((c) => `"${c}"`).join(", ")})`); const ins = db.prepare(`INSERT INTO "${q.name}" VALUES (${cols.map(() => "?").join(", ")})`); for (const r of q.records) ins.run(...cols.map((c) => { const v = r[c]; return v == null ? null : typeof v === "boolean" ? (v ? 1 : 0) : typeof v === "object" ? JSON.stringify(v) : v; })); }
  const row = db.prepare(sql).get();
  if (!row) return null;
  const out = { ...row };
  for (const [key, shape] of Object.entries(schema.properties)) { if (shape.type === "array" && typeof out[key] === "string") out[key] = JSON.parse(out[key]); if (shape.type === "boolean" && typeof out[key] === "number") out[key] = out[key] !== 0; if (typeof out[key] === "number") out[key] = Math.round(out[key] * 100) / 100; }
  return Object.keys(schema.properties).some((k) => out[k] == null) ? null : out;
}
const same = (a, b) => { if (a === null || b === null) return a === b; return Object.keys(a).every((k) => { const [p, q] = [a[k], b[k]]; if (typeof p === "number" && typeof q === "number") return Math.abs(p - q) < 0.011; if (Array.isArray(p) && Array.isArray(q)) return JSON.stringify(p.map(plain).sort()) === JSON.stringify(q.map(plain).sort()); return plain(p) === plain(q); }); };
for (const n of phones) {
  const dir = `${scratch}/multi_${n}`;
  const world = JSON.parse(fs.readFileSync(`${dir}/world.json`, "utf8"));
  const asks = JSON.parse(fs.readFileSync(`${dir}/asks.json`, "utf8"));
  const reference = JSON.parse(fs.readFileSync(`${dir}/reference.json`, "utf8"));
  const second = JSON.parse(fs.readFileSync(`${dir}/second.json`, "utf8"));
  const queries = world.tools.flatMap((t) => t.queries.map((q) => ({ name: q.name, tool: t.name, description: q.description, records: q.records })));
  const lines = [], kept = {}, lost = [];
  for (const ask of asks) {
    let first, other;
    try { first = answer(queries, reference[ask.id] && typeof reference[ask.id] === "object" ? reference[ask.id].sql : reference[ask.id], ask.schema); other = answer(queries, second[ask.id], ask.schema); } catch (error) { lost.push(`${ask.id} ${ask.kind}: ${error.message}`); continue; }
    if (!same(first, other) || (ask.kind === "none") !== (first === null)) { lost.push(`${ask.id} ${ask.kind}: ${JSON.stringify(first)} / ${JSON.stringify(other)}`); continue; }
    kept[ask.kind] = (kept[ask.kind] || 0) + 1;
    lines.push(JSON.stringify({ ask: { date: world.today, instruction: ask.instruction, schema: ask.schema, queries }, expected: first, needs: (reference[ask.id] || {}).reads || [], kind: ask.kind }));
  }
  fs.writeFileSync(`${__dirname}/../plan/multi_${n}.jsonl`, lines.join("\n") + "\n");
  console.log(`multi_${n}: ${lines.length} of ${asks.length} kept ${JSON.stringify(kept)}`);
  for (const l of lost) console.log(`   dropped ${l.slice(0, 200)}`);
  const tools = {}; for (const t of world.tools) { tools[t.name] = {}; for (const q of t.queries) tools[t.name][q.name] = { description: q.description, records: q.records.slice(0, 4) }; }
  fs.mkdirSync(`${scratch}/schema_multi_${n}`, { recursive: true });
  fs.writeFileSync(`${scratch}/schema_multi_${n}/tools.json`, JSON.stringify(tools, null, 1));
  fs.copyFileSync(`${__dirname}/SCHEMA.md`, `${scratch}/schema_multi_${n}/SCHEMA.md`);
}
