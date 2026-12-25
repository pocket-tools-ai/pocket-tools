// compose_sql.cjs: from single-tool SQL examples (sql4.jsonl) builds examples that need two
// tools at once (sum, difference, percentage) and examples nothing on the phone answers.
const fs = require("fs");
const { answer } = require("./words2sql.cjs");
let seed = 7; const rnd = () => (seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff;
const pick = (a) => a[Math.floor(rnd() * a.length)];
const all = fs.readFileSync(`${__dirname}/sql4.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
const scalar = (e) => e.sql && (e.sql.match(/\) AS "/g) || []).length === 1 && /^SELECT \(SELECT (COUNT|COALESCE\(SUM)/.test(e.sql) ? e.sql.match(/^SELECT (\(.*\)) AS "([^"]+)"$/) : null;
const tableOf = (e) => e.ask.queries.find((q) => e.sql.includes(`FROM "${q.name}"`))?.name;
const merged = (a, b) => {
  const out = [...a.ask.queries];
  for (const q of b.ask.queries) {
    const same = out.find((o) => o.name === q.name);
    if (!same) out.push(q); else if (JSON.stringify(same.records) !== JSON.stringify(q.records)) return null;
  }
  for (let i = out.length - 1; i > 0; i--) { const j = Math.floor(rnd() * (i + 1)); [out[i], out[j]] = [out[j], out[i]]; }
  return out;
};
const OPS = {
  sum: { names: ["total", "suma", "entre_tot", "tot_plegat"], sql: (a, b) => `${a} + ${b}`, texts: [
    "{a} {b} Dona'm la suma de les dues xifres.", "Suma aquestes dues coses: {a} {b}", "{a} I a més: {b} Vull el total de tot plegat.",
    "Entre una cosa i l'altra, quant fa? {a} {b}", "{a} {b} Tot junt, quant és?", "Necessito un sol número, la suma de: {a} {b}",
    "Comptant-ho tot: {a} {b}", "{a} Afegeix-hi això: {b}"] },
  diff: { names: ["diferencia", "resta", "marge", "queda"], sql: (a, b) => `${a} - ${b}`, texts: [
    "{a} {b} Resta la segona xifra de la primera.", "Quina diferència hi ha (la primera menys la segona)? {a} {b}", "{a} D'això, treu-ne: {b}",
    "Quant queda si de la primera xifra en restem la segona? {a} {b}", "{a} {b} Dona'm la primera menys la segona.", "A la primera resta-li la segona: {a} {b}"] },
  pct: { names: ["percentatge", "proporcio", "tant_per_cent"], sql: (a, b) => `ROUND(100.0 * ${a} / ${b}, 2)`, texts: [
    "Quin percentatge representa la primera xifra respecte de la segona? {a} {b}", "{a} {b} La primera, quin tant per cent és de la segona?",
    "En percentatge, quant és la primera cosa sobre la segona? {a} {b}", "{a} Quin percentatge és això de: {b}"] },
};
const byDate = {};
for (const e of all) { const m = scalar(e); if (m && tableOf(e)) (byDate[e.ask.date] ??= []).push({ e, inner: m[1], name: m[2], table: tableOf(e) }); }
const wanted = Number(process.argv[2] ?? 2400), out = [], seen = new Set();
const dates = Object.keys(byDate);
for (let tries = 0; out.length < wanted && tries < wanted * 60; tries++) {
  const pool = byDate[pick(dates)], a = pick(pool), b = pick(pool);
  if (a.table === b.table || a.name !== b.name || seen.has(a.e.ask.instruction + b.e.ask.instruction)) continue;
  const queries = merged(a.e, b.e); if (!queries || queries.length > 9) continue;
  const kind = pick(["sum", "sum", "sum", "diff", "diff", "pct"]), op = OPS[kind], field = pick(op.names);
  const sql = `SELECT ${op.sql(a.inner, b.inner)} AS "${field}"`;
  const schema = { type: "object", properties: { [field]: { type: "number" } }, required: [field] };
  const instruction = pick(op.texts).replace("{a}", a.e.ask.instruction).replace("{b}", b.e.ask.instruction);
  let expected = null; try { expected = answer(queries, sql, schema); } catch {}
  if (!expected || expected[field] == null) continue;
  seen.add(a.e.ask.instruction + b.e.ask.instruction);
  out.push({ ask: { date: a.e.ask.date, instruction, schema, queries }, expected, sql });
}
const declines = Number(process.argv[3] ?? 600);
for (let n = 0, tries = 0; n < declines && tries < declines * 20; tries++) {
  const e = pick(all); if (!e.sql) continue;
  const left = e.ask.queries.filter((q) => !e.sql.includes(`"${q.name}"`));
  if (left.length < 2 || left.length === e.ask.queries.length || seen.has("-" + e.ask.instruction)) continue;
  seen.add("-" + e.ask.instruction); n++;
  out.push({ ask: { ...e.ask, queries: left }, expected: null, sql: null });
}
for (const e of out) console.log(JSON.stringify(e));
