// report3.cjs <scratch> <views prefix> <set>: what the phone found when it
// tried each view, with no data in it: type refusals, how many records each
// source's filter kept of how many, and which offers have a field of every
// type a need asks for when the view was null.
const fs = require("fs");
const [scratch, viewsFrom, set] = process.argv.slice(2);
const plain = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
function about(held, wanted) { if (Array.isArray(held)) return held.some((i) => about(i, wanted)); if (held == null) return false; const [t, p] = [plain(held), plain(wanted).trim()]; if (!p) return false; if (t.includes(p)) return true; const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w)); const words = t.split(/[^a-z0-9]+/); return stems.every((s) => words.some((w) => w.startsWith(s))); }
function holds(r, c) { if (c[0] === "not") return !holds(r, c[1]); const [f, op, v] = c; const h = r[f]; switch (op) { case "is": return h === v; case "about": return about(h, v); case "in": return typeof h === "string" && h >= v[0] && h <= v[1]; case "on": return h === v; case "before": return h != null && h < v; case "after": return h != null && h > v; case ">": return h > v; case ">=": return h >= v; case "<": return h < v; case "<=": return h <= v; case "=": return h === v; } return false; }
const NUMERIC = ["money", "amount", "level"], TEXTUAL = ["category", "person", "text", "list"];
const group = (t) => (NUMERIC.includes(t) ? "n" : TEXTUAL.includes(t) ? "t" : t);
const isDate = (v) => typeof v === "string" && /^\d{4}-\d{2}-\d{2}$/.test(v);
const real = (values) => (values.length === 0 ? "?" : values.every((v) => typeof v === "number") ? "n" : values.every((v) => typeof v === "boolean") ? "flag" : values.every(isDate) ? "date" : "t");
const c = JSON.parse(fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n")[0]);
const needs = JSON.parse(fs.readFileSync(`${scratch}/need3_${set}/needs3.json`, "utf8"));
const views = JSON.parse(fs.readFileSync(`${scratch}/${viewsFrom}_${set}/views.json`, "utf8"));
const out = {};
for (const need of needs) for (const [name, needed] of Object.entries(need.records || {})) {
  const view = (views[need.id] || {})[name];
  const notes = [];
  if (!view) {
    const could = c.ask.queries.filter((q) => { const kinds = Object.keys(q.records[0] || {}).map((f) => real(q.records.map((r) => r[f]).filter((v) => v != null))); const left = [...kinds]; return Object.values(needed.fields).every((f) => { const g = group(f.type); const at = left.findIndex((k) => k === g || (g === "flag" && k === "t") || k === "?"); if (at < 0) return false; left.splice(at, 1); return true; }); }).map((q) => q.name);
    if (could.length) notes.push(`null, but these queries have a field of every type the need asks for: ${could.join(", ")}. Look again at whether one of them holds these records (a flag can come from a category with "when").`);
  } else for (const source of view.from || []) {
    const q = c.ask.queries.find((x) => x.name === source.query);
    if (!q) { notes.push(`${source.query}: no such query`); continue; }
    for (const [field, from] of Object.entries(source.fields || {})) if (typeof from === "string" && needed.fields[field]) {
      const k = real(q.records.map((r) => r[from]).filter((v) => v != null));
      const g = group(needed.fields[field].type);
      if (k !== "?" && k !== g && !(g === "t")) notes.push(`${source.query}.${from} holds ${k === "n" ? "numbers" : k === "t" ? "texts" : k + "s"}, not a ${needed.fields[field].type}`);
    }
    if (source.where) { const kept = q.records.filter((r) => source.where.every((w) => holds(r, w))).length; if (kept === 0) notes.push(`${source.query}: the where kept 0 of ${q.records.length} records — the wording probably doesn't match the values, or the condition doesn't belong in the view`); else notes.push(`${source.query}: the where kept ${kept} of ${q.records.length} records`); }
  }
  if (notes.length) (out[need.id] ??= {})[name] = notes;
}
console.log(JSON.stringify(out, null, 1));
