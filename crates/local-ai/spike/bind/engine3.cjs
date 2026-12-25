// engine3.cjs <scratch> <views dir prefix> <set>...: runs needs declared in
// the vocabulary over the views that connect them to the phone's queries.
// Nothing here is a model: the needs, the offers and the views were
// written elsewhere; this checks their types and computes.
const fs = require("fs");
const [scratch, viewsFrom, ...sets] = process.argv.slice(2);
const verbose = !!process.env.VERBOSE;

const plain = (text) => String(text ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
function about(held, wanted) {
  if (Array.isArray(held)) return held.some((item) => about(item, wanted));
  if (held === null || held === undefined) return false;
  const [t, p] = [plain(held), plain(wanted).trim()];
  if (!p) return false;
  if (t.includes(p)) return true;
  const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w));
  const words = t.split(/[^a-z0-9]+/);
  return stems.every((stem) => words.some((word) => word.startsWith(stem)));
}
function holds(record, condition) {
  if (condition[0] === "not") return !holds(record, condition[1]);
  const [field, op, value] = condition;
  const held = record[field];
  switch (op) {
    case "is": return held === value;
    case "about": return about(held, value);
    case "in": return typeof held === "string" && held >= value[0] && held <= value[1];
    case "on": return held === value;
    case "before": return held !== null && held !== undefined && held < value;
    case "after": return held !== null && held !== undefined && held > value;
    case ">": return typeof held === "number" && held > value;
    case ">=": return typeof held === "number" && held >= value;
    case "<": return typeof held === "number" && held < value;
    case "<=": return typeof held === "number" && held <= value;
    case "=": return typeof held === "number" && Math.abs(held - value) < 1e-9;
  }
  throw new Error(`operador desconegut ${op}`);
}
const all = (record, conditions) => (conditions || []).every((c) => holds(record, c));
const fieldsOf = (conditions) => (conditions || []).map((c) => (c[0] === "not" ? c[1][0] : c[0]));

const NUMERIC = ["money", "amount", "level"];
const TEXTUAL = ["category", "person", "text", "list"];
const OPS = { "is": ["flag"], "about": TEXTUAL, "in": ["date"], "on": ["date"], "before": ["date", "time"], "after": ["date", "time"], ">": NUMERIC, ">=": NUMERIC, "<": NUMERIC, "<=": NUMERIC, "=": NUMERIC };

/// What is wrong with a need as declared, before any tool is looked at.
function lint(need) {
  const wrong = [];
  for (const [key, op] of Object.entries(need.result || {})) {
    if (op.cannot) continue;
    const kind = ["count", "count_distinct", "sum", "avg", "min", "max", "list", "one", "any"].find((k) => k in op);
    if (!kind) { wrong.push(`${key}: cap operació`); continue; }
    const name = kind === "count" || kind === "any" ? op[kind] : op.of;
    const records = (need.records || {})[name];
    if (!records) { wrong.push(`${key}: no hi ha registres «${name}»`); continue; }
    const type = (field) => (records.fields[field] || {}).type;
    if (!["count", "any"].includes(kind) && !type(op[kind])) wrong.push(`${key}: camp no declarat «${op[kind]}»`);
    if (kind === "sum" && !["money", "amount"].includes(type(op.sum))) wrong.push(`${key}: suma d'un ${type(op.sum)}`);
    if (["avg", "min", "max"].includes(kind) && ![...NUMERIC, ...(kind === "avg" ? [] : ["date", "time"])].includes(type(op[kind]))) wrong.push(`${key}: ${kind} d'un ${type(op[kind])}`);
    if (op.by && ![...NUMERIC, "date", "time"].includes(type(op.by[0]))) wrong.push(`${key}: ordena per un ${type(op.by[0])}`);
    for (const c of op.where || []) {
      const [field, o] = c[0] === "not" ? c[1] : c;
      if (!type(field)) wrong.push(`${key}: condició sobre un camp no declarat «${field}»`);
      else if (!(OPS[o] || []).includes(type(field))) wrong.push(`${key}: «${o}» sobre un ${type(field)}`);
    }
  }
  return wrong;
}

const isDate = (v) => typeof v === "string" && /^\d{4}-\d{2}-\d{2}$/.test(v);
const fits = (type, value) => value === null || value === undefined || (NUMERIC.includes(type) ? typeof value === "number" : type === "flag" ? typeof value === "boolean" : type === "date" ? isDate(value) : type === "list" ? true : typeof value === "string" || Array.isArray(value));

/// The records a view gives, in the need's shape; or why it can't.
function seen(view, needed, queries, offers, summed) {
  const out = [];
  for (const source of view.from || []) {
    const query = queries.find((q) => q.name === source.query);
    if (!query) return { error: `no hi ha la consulta ${source.query}` };
    const lacking = Object.keys(needed.fields).filter((name) => !(name in (source.fields || {})) || source.fields[name] === null);
    if (lacking.length) return { error: `${source.query} no dona ${lacking}` };
    for (const raw of query.records.filter((r) => all(r, source.where))) {
      const record = {};
      for (const [name, from] of Object.entries(source.fields)) {
        if (!(name in needed.fields)) continue;
        // What is summed must add up on the other side too: a price per unit doesn't.
        const offered = typeof from === "string" ? ((offers[source.query] || {}).fields || {})[from] : null;
        if (process.env.STRICT && summed.has(name) && offered && offered.type === "level") return { error: `${source.query}.${from} és un nivell (${offered.description}) i es vol sumar` };
        record[name] = typeof from === "string" ? raw[from] ?? null : "value" in from ? from.value : "when" in from ? all(raw, from.when) : null;
        if (!fits(needed.fields[name].type, record[name])) return { error: `${source.query}.${typeof from === "string" ? from : "?"} no és un ${needed.fields[name].type} (${JSON.stringify(record[name])})` };
      }
      out.push(record);
    }
  }
  return { records: out };
}

function compute(op, data) {
  if (op.cannot) return null;
  const kind = ["count", "count_distinct", "sum", "avg", "min", "max", "list", "one", "any"].find((k) => k in op);
  const records = data[kind === "count" || kind === "any" ? op[kind] : op.of].filter((r) => all(r, op.where));
  const values = (field) => records.map((r) => r[field]).filter((v) => v !== null && v !== undefined);
  switch (kind) {
    case "count": return records.length;
    case "any": return records.length > 0;
    case "count_distinct": return new Set(values(op.count_distinct).flat().map(plain)).size;
    case "sum": return values(op.sum).reduce((a, b) => a + b, 0);
    case "avg": { const v = values(op.avg); return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null; }
    case "min": { const v = values(op.min).sort((a, b) => (a < b ? -1 : 1)); return v.length ? v[0] : null; }
    case "max": { const v = values(op.max).sort((a, b) => (a < b ? 1 : -1)); return v.length ? v[0] : null; }
    case "list": return [...new Set(values(op.list).flat())];
    case "one": {
      let among = records;
      if (op.by) {
        among = among.filter((r) => r[op.by[0]] !== null && r[op.by[0]] !== undefined).sort((a, b) => (a[op.by[0]] < b[op.by[0]] ? -1 : a[op.by[0]] > b[op.by[0]] ? 1 : 0));
        if (op.by[1] === "most") among.reverse();
      }
      return among.length ? among[0][op.one] ?? null : null;
    }
  }
}

const text = (v) => (typeof v === "string" ? v.trim().toLowerCase() : JSON.stringify(v));
function same(expected, got) {
  if (got === undefined || got === null) return false;
  if (typeof expected === "number" && typeof got === "number") return Math.abs(expected - got) < 0.01;
  if (typeof expected === "string" && typeof got === "string") { const [a, b] = [text(expected), text(got)]; return b !== "" && (a === b || a.includes(b) || b.includes(a)); }
  if (typeof expected === "string" && Array.isArray(got)) return got.length === 1 && same(expected, got[0]);
  if (Array.isArray(expected) && Array.isArray(got)) { const a = expected.map(text).sort(); const b = [...new Set(got.map(text))].sort(); return JSON.stringify(a) === JSON.stringify(b); }
  return JSON.stringify(expected) === JSON.stringify(got);
}
const right = (expected, answer) => (expected === null ? answer === null : answer !== null && Object.entries(expected).every(([k, v]) => same(v, answer[k])));

const totals = { n: 0, ok: 0, wrong: 0, silent: 0, without: 0, declined: 0, linted: 0, cannot: 0, refused: 0 };
for (const set of sets) {
  const cases = fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
  const needs = JSON.parse(fs.readFileSync(`${scratch}/need3_${set}/needs3.json`, "utf8"));
  const offers = JSON.parse(fs.readFileSync(`${scratch}/offer_${set}/offers3.json`, "utf8"));
  const views = JSON.parse(fs.readFileSync(`${scratch}/${viewsFrom}_${set}/views.json`, "utf8"));
  let ok = 0;
  cases.forEach((c, id) => {
    const need = needs.find((n) => n.id === id);
    let answer = null, note = "";
    const wrong = need ? lint(need) : ["sense entrada"];
    if (wrong.length) { note = `declaració: ${wrong.join("; ")}`; totals.linted++; }
    else if (Object.values(need.result).some((op) => op.cannot)) { note = "no es pot expressar"; totals.cannot++; }
    else {
      const data = {};
      for (const [name, needed] of Object.entries(need.records)) {
        const view = (views[id] || {})[name];
        if (!view) { data[name] = null; note += ` [${name}: res]`; continue; }
        const summed = new Set(Object.values(need.result).filter((op) => op.sum && op.of === name).map((op) => op.sum));
        const got = seen(view, needed, c.ask.queries, offers, summed);
        if (got.error) { data[name] = null; note += ` [${name}: ${got.error}]`; totals.refused++; continue; }
        data[name] = got.records;
        note += ` [${name} ← ${view.from.map((s) => s.query + (s.where ? JSON.stringify(s.where) : "")).join(" + ")}: ${got.records.length}]`;
      }
      if (!Object.values(data).some((records) => records === null)) {
        try {
          answer = {};
          for (const [key, op] of Object.entries(need.result)) answer[key] = compute(op, data);
          if (Object.values(answer).some((v) => v === null)) answer = null;
        } catch (error) { note += ` [${error.message}]`; answer = null; }
      }
    }
    const good = right(c.expected, answer);
    ok += good; totals.n++; totals.ok += good; totals.wrong += !good && answer !== null; totals.silent += !good && answer === null;
    totals.without += c.expected === null; totals.declined += c.expected === null && answer === null;
    if (process.env.SCORES) console.log(`SCORE ${JSON.stringify({ set, id, good, answered: answer !== null, answer, nodata: c.expected === null })}`);
    if (verbose && !good) console.log(`  ✗ ${set}#${id} ${c.ask.instruction}\n     ${note.trim()}\n     ${JSON.stringify(need && need.result)}\n     → ${JSON.stringify(answer)}\n     esperat ${JSON.stringify(c.expected)} (calien ${c.needs})`);
  });
  console.log(`${set}: encerts ${ok}/${cases.length}`);
}
console.log(`total: encerts ${totals.ok}/${totals.n} (${(100 * totals.ok / totals.n).toFixed(1)}%), respostes equivocades donades ${totals.wrong}, callades de més ${totals.silent}, diu que no n'hi ha quan no n'hi ha ${totals.declined}/${totals.without}; declaracions rebutjades ${totals.linted}, no expressables ${totals.cannot}, vistes rebutjades pels tipus ${totals.refused}`);
