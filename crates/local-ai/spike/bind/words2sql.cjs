// words2sql.cjs <words.jsonl> > sql.jsonl: each plan written in words, as
// the SQLite query that gives the same answer; kept only when it does.
const fs = require("fs");
const { DatabaseSync } = require("node:sqlite");
const plain = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
const isDate = (t) => /^\d{4}-\d{2}-\d{2}$/.test(t);
const quote = (t) => `'${t.replace(/'/g, "''")}'`;

class Cursor {
  constructor(rest) { this.rest = rest; }
  take(prefix) { if (this.rest.startsWith(prefix)) { this.rest = this.rest.slice(prefix.length); return true; } return false; }
  word() { const m = /^[\p{L}\p{N}_]+/u.exec(this.rest); if (!m) throw new Error(`name expected at: ${this.rest}`); this.rest = this.rest.slice(m[0].length); return m[0]; }
  value() {
    if (this.rest.startsWith('"')) { const end = this.rest.indexOf('"', 1); const text = this.rest.slice(1, end); this.rest = this.rest.slice(end + 1); return { text }; }
    const word = this.rest.split(" ")[0];
    if (word !== "" && !isNaN(Number(word))) { this.rest = this.rest.slice(word.length); return { sql: word }; }
    return { sql: `"${this.word()}"` };
  }
  condition() {
    if (this.take("no ")) return `NOT "${this.word()}"`;
    const field = `"${this.word()}"`;
    for (const [said, negated] of [[" no és ", true], [" és ", false]]) if (this.take(said)) {
      const v = this.value();
      if (v.text !== undefined && !isDate(v.text)) return `${negated ? "NOT " : ""}eq(${field}, ${quote(v.text)})`;
      return `${field} ${negated ? "<>" : "="} ${v.text !== undefined ? quote(v.text) : v.sql}`;
    }
    if (this.take(" conté ")) return `has(${field}, ${quote(this.value().text)})`;
    if (this.take(" inclou ")) return `holds(${field}, ${quote(this.value().text)})`;
    for (const [said, sign] of [[" des de ", ">="], [" fins a ", "<="], [" abans de ", "<"], [" després de ", ">"], [" més gran que ", ">"], [" més petit que ", "<"], [" com a mínim ", ">="], [" com a màxim ", "<="]]) if (this.take(said)) {
      const lit = (v) => (v.text !== undefined ? quote(v.text) : v.sql);
      let out = `${field} ${sign} ${lit(this.value())}`;
      if (said === " des de " && this.take(" fins a ")) out = `${field} BETWEEN ${out.split(">= ")[1]} AND ${lit(this.value())}`;
      return out;
    }
    return field;
  }
  where() { if (!this.take(" on ")) return ""; const all = [this.condition()]; while (this.take(" i ")) all.push(this.condition()); return ` WHERE ${all.join(" AND ")}`; }
  phrase() {
    if (this.take("compta ")) { const counted = this.word(); if (this.take(" diferents de ")) { const q = this.word(); return `SELECT COUNT(DISTINCT "${counted}") FROM "${q}"${this.where()}`; } return `SELECT COUNT(*) FROM "${counted}"${this.where()}`; }
    if (this.take("hi ha ")) { let over = "0"; if (this.take("més de ")) { over = this.value().sql; this.take(" "); } const q = this.word(); return `SELECT COUNT(*) > ${over} FROM "${q}"${this.where()}`; }
    for (const [said, make] of [["suma ", (f) => `COALESCE(SUM(${f}), 0)`], ["mitjana ", (f) => `AVG(${f})`], ["llista sense repetir ", (f) => `json_group_array(DISTINCT ${f})`], ["llista ", (f) => `json_group_array(${f})`]]) if (this.take(said)) {
      const field = this.word(); if (!this.take(" de ")) throw new Error("de expected"); const q = this.word();
      return `SELECT ${make(`"${field}"`)} FROM "${q}"${this.where()}`;
    }
    const field = this.word();
    if (this.take(" del primer de ")) { const q = this.word(); return `SELECT "${field}" FROM "${q}"${this.where()} LIMIT 1`; }
    if (this.take(" de ")) {
      const q = this.word(); if (!this.take(" amb ")) throw new Error("amb expected"); const by = this.word();
      const order = this.take(" més gran") || this.take(" més recent") ? "DESC" : this.take(" més petit") || this.take(" més antic") ? "ASC" : null;
      if (!order) throw new Error("més gran expected");
      return `SELECT "${field}" FROM "${q}"${this.where()} ORDER BY "${by}" ${order} LIMIT 1`;
    }
    throw new Error(`not a phrase: ${field}${this.rest}`);
  }
}

function sqlOf(words) {
  const text = words.trim();
  if (text === "res") return null;
  const lines = text.split("\n").slice(1).filter((l) => l.trim());
  const parts = lines.map((line) => { const at = line.indexOf(": "); const cursor = new Cursor(line.slice(at + 2).trimEnd()); const sql = cursor.phrase(); if (cursor.rest) throw new Error(`left over: ${cursor.rest}`); return `(${sql}) AS "${line.slice(0, at)}"`; });
  return `SELECT ${parts.join(", ")}`;
}

function database(queries) {
  const db = new DatabaseSync(":memory:");
  db.function("eq", (a, b) => (a != null && plain(a) === plain(b) ? 1 : 0));
  db.function("has", (a, b) => (a != null && plain(a).includes(plain(b)) ? 1 : 0));
  db.function("holds", (a, b) => { try { return JSON.parse(a).some((item) => plain(item) === plain(b)) ? 1 : 0; } catch { return 0; } });
  for (const q of queries) { const cols = [...new Set(q.records.flatMap((r) => Object.keys(r)))]; if (!cols.length) continue; db.exec(`CREATE TABLE "${q.name}" (${cols.map((c) => `"${c}"`).join(", ")})`); const ins = db.prepare(`INSERT INTO "${q.name}" VALUES (${cols.map(() => "?").join(", ")})`); for (const r of q.records) ins.run(...cols.map((c) => { const v = r[c]; return v == null ? null : typeof v === "boolean" ? (v ? 1 : 0) : typeof v === "object" ? JSON.stringify(v) : v; })); }
  return db;
}
function answer(queries, sql, schema) {
  if (!sql) return null;
  const row = database(queries).prepare(sql).get();
  if (!row) return null;
  const out = { ...row };
  for (const [key, shape] of Object.entries(schema.properties)) { if (shape.type === "array" && typeof out[key] === "string") out[key] = JSON.parse(out[key]); if (shape.type === "boolean" && typeof out[key] === "number") out[key] = out[key] !== 0; }
  return Object.keys(schema.properties).some((k) => out[k] == null) ? null : out;
}
const text = (v) => (typeof v === "string" ? v.trim().toLowerCase() : JSON.stringify(v));
function same(expected, got) { if (got == null) return false; if (typeof expected === "number" && typeof got === "number") return Math.abs(expected - got) < 0.011; if (typeof expected === "string" && typeof got === "string") return text(expected) === text(got); if (Array.isArray(expected) && Array.isArray(got)) return JSON.stringify(expected.map(text).sort()) === JSON.stringify(got.map(text).sort()); return JSON.stringify(expected) === JSON.stringify(got); }
const right = (expected, got) => (expected === null ? got === null : got !== null && Object.entries(expected).every(([k, v]) => same(v, got[k])));
module.exports = { sqlOf, answer, right, database };

if (require.main === module) {
  let kept = 0, dropped = 0; const why = {};
  for (const line of fs.readFileSync(process.argv[2], "utf8").split("\n").filter(Boolean)) {
    const example = JSON.parse(line);
    try {
      const sql = sqlOf(example.paraules);
      if (!right(example.expected, answer(example.ask.queries, sql, example.ask.schema))) throw new Error("different answer");
      console.log(JSON.stringify({ ask: example.ask, expected: example.expected, sql }));
      kept++;
    } catch (error) { dropped++; const k = error.message.slice(0, 40); why[k] = (why[k] || 0) + 1; }
  }
  console.error(`${kept} kept, ${dropped} dropped`, Object.entries(why).sort((a, b) => b[1] - a[1]).slice(0, 8));
}
