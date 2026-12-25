// glue_run.cjs <scratch> js|sql <set>...: runs glue written from
// declarations alone (a JavaScript function or a SQLite query per ask)
// over the phone's real records, and scores it.
const fs = require("fs");
const path = require("path");
const [scratch, kind, ...sets] = process.argv.slice(2);
const verbose = !!process.env.VERBOSE;

const plain = (text) => String(text ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
function has(held, wanted) {
  if (Array.isArray(held)) return held.some((item) => has(item, wanted));
  if (held === null || held === undefined) return false;
  const [t, p] = [plain(held), plain(wanted).trim()];
  if (!p) return false;
  if (t.includes(p)) return true;
  const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w));
  const words = t.split(/[^a-z0-9]+/);
  return stems.every((stem) => words.some((word) => word.startsWith(stem)));
}
const day = (date) => new Date(`${date}T12:00:00Z`);
const iso = (d) => d.toISOString().slice(0, 10);
const helpers = (today) => ({
  today, has,
  same: (a, b) => plain(a).trim() === plain(b).trim(),
  sum: (numbers) => numbers.filter((n) => typeof n === "number").reduce((a, b) => a + b, 0),
  avg: (numbers) => { const n = numbers.filter((x) => typeof x === "number"); return n.length ? n.reduce((a, b) => a + b, 0) / n.length : null; },
  unique: (values) => [...new Set(values)],
  month: (date) => String(date).slice(0, 7),
  addDays: (date, n) => { const d = day(date); d.setUTCDate(d.getUTCDate() + n); return iso(d); },
  weekStart: (date) => { const d = day(date); d.setUTCDate(d.getUTCDate() - ((d.getUTCDay() + 6) % 7)); return iso(d); },
  weekday: (date) => ((day(date).getUTCDay() + 6) % 7) + 1,
});

const text = (v) => (typeof v === "string" ? v.trim().toLowerCase() : JSON.stringify(v));
function same(expected, got) {
  if (got === undefined || got === null) return false;
  if (typeof expected === "boolean" && typeof got === "number") return expected === (got !== 0);
  if (typeof expected === "number" && typeof got === "number") return Math.abs(expected - got) < 0.01;
  if (typeof expected === "string" && typeof got === "string") { const [a, b] = [text(expected), text(got)]; return b !== "" && (a === b || a.includes(b) || b.includes(a)); }
  if (Array.isArray(expected) && Array.isArray(got)) { const a = expected.map(text).sort(); const b = [...new Set(got.map(text))].sort(); return JSON.stringify(a) === JSON.stringify(b); }
  return JSON.stringify(expected) === JSON.stringify(got);
}
const right = (expected, answer) => (expected === null ? answer === null : answer !== null && typeof answer === "object" && Object.entries(expected).every(([k, v]) => same(v, answer[k])));

// Whether two texts, as two tools write them, name the same person or
// thing: "M. Puig", "la Marta", "Montse", "MP", "JC+AV", "Sra. Roca".
const SKIP = new Set(["la", "el", "en", "na", "l", "sr", "sra", "senyor", "senyora", "de", "del", "d", "i", "dr", "dra", "avia", "avi", "tieta", "tiet", "oncle"]);
function refers(one, other) {
  if (one == null || other == null) return false;
  const several = (t) => String(t).split(/\s*(?:\+|,|;|\/|&)\s*/).filter(Boolean);
  if (several(one).length > 1 || several(other).length > 1) return several(one).some((a) => several(other).some((b) => refersOne(a, b)));
  return refersOne(one, other);
}
function refersOne(one, other) {
  const tokens = (t) => plain(t).split(/[^a-z0-9]+/).filter((w) => w && !SKIP.has(w));
  const initials = (t) => (/^[A-ZÀ-Ý]{2,3}$/.test(String(t).trim()) ? plain(t).trim() : null);
  const [x, y] = [tokens(one), tokens(other)];
  if (!x.length || !y.length) return false;
  for (const [short, long] of [[initials(one), y], [initials(other), x]]) if (short) return long.length >= short.length && [...short].every((c, i) => long[i].startsWith(c));
  const [few, many] = x.length <= y.length ? [x, y] : [y, x];
  let full = 0;
  for (const w of few) {
    if (many.includes(w) || (w.length >= 4 && many.some((m) => m.startsWith(w) || (m.length >= 4 && w.startsWith(m))))) full++;
    else if (!(w.length === 1 && many.some((m) => m.startsWith(w)))) return false;
  }
  return full > 0;
}

function tables(queries) {
  const { DatabaseSync } = require("node:sqlite");
  const db = new DatabaseSync(":memory:");
  // Whether two texts, as two tools write them, name the same person or
  // thing: "M. Puig", "la Marta", "Marta Puig Soler".
  db.function("refers", (one, other) => {
    if (one == null || other == null) return 0;
    const key = String(one) + "|" + String(other);
    if (recording) { asked.add(key); return refers(one, other) ? 1 : 0; }
    if (judged) { const p = judged[key]; if (p === undefined) { missing.add("refers " + JSON.stringify(key)); return who(one) === who(other) ? 1 : 0; } const model = p >= (Number(process.env.REFERS_AT) || 0.5); return model || (process.env.REFERS_ALSO_RULES && refers(one, other)) ? 1 : 0; }
    return refers(one, other) ? 1 : 0;
  });
  // fits(row, condition): a model on the phone reads the whole record and
  // says whether a condition written in words holds. FITS=record:<file>
  // lists what is asked (answering yes, so that every row reached is
  // listed); FITS=model:<file> answers from a model's scores.
  db.function("fits", (row, condition) => {
    if (row == null || condition == null) return 0;
    const key = JSON.stringify([String(condition), String(row)]);
    if (fitsMode === "record") { fitsAsked.add(key); return Number(process.env.FITS_RECORD_AS ?? 1); }
    if (!fitsJudged) throw new Error("fits needs FITS=model:<file>");
    const p = fitsJudged[key]; if (p === undefined) { missing.add("fits " + key); return Number(process.env.FITS_MISSING_AS ?? 0); }
    return p >= (Number(process.env.FITS_AT) || 0.5) ? 1 : 0;
  });
  // who(text): one value for every way a phone writes the same person or
  // thing, from the links its owner confirmed (WHO=<file> {text: group}).
  db.function("who", (name) => (name == null ? null : who(name)));
  db.function("about", (held, wanted) => {
    let value = held; try { if (typeof held === "string" && held.startsWith("[")) value = JSON.parse(held); } catch {}
    if (!aboutMode || held == null || wanted == null) return has(value, wanted) ? 1 : 0;
    return (Array.isArray(value) ? value : [value]).some((item) => aboutOne(item, wanted)) ? 1 : 0;
  });
  for (const q of queries) {
    const columns = [...new Set(q.records.flatMap((r) => Object.keys(r)))];
    if (!columns.length) continue;
    db.exec(`CREATE TABLE "${q.name}" (${columns.map((c) => `"${c}"`).join(", ")}, "_row")`);
    const insert = db.prepare(`INSERT INTO "${q.name}" VALUES (${columns.map(() => "?").join(", ")}, ?)`);
    for (const r of q.records) insert.run(...columns.map((c) => { const v = r[c]; return v === undefined || v === null ? null : typeof v === "boolean" ? (v ? 1 : 0) : typeof v === "object" ? JSON.stringify(v) : v; }), JSON.stringify(r));
  }
  return db;
}

// ABOUT=record:<file> lists the (wanted, held) pairs the glue asks about;
// ABOUT=model:<file> answers them from a model's scores: alone
// (ABOUT_POLICY=model), together with the text rules (either), or only
// where the model is sure, leaving the rest to the rules (sure).
const [aboutMode, aboutFile] = (process.env.ABOUT || "").split(":");
const aboutAsked = new Set();
const aboutJudged = aboutMode === "model" ? JSON.parse(fs.readFileSync(aboutFile, "utf8")) : null;
function aboutOne(item, wanted) {
  const key = String(wanted) + "|" + String(item); const rules = has(item, wanted);
  if (aboutMode === "record") { aboutAsked.add(key); return rules; }
  const p = aboutJudged[key]; if (p === undefined) return rules;
  const at = Number(process.env.ABOUT_AT) || 0.5; const policy = process.env.ABOUT_POLICY || "model";
  if (policy === "either") return rules || p >= at;
  if (policy === "sure") { const edge = Number(process.env.ABOUT_SURE) || 0.05; return p >= 1 - edge ? true : p <= edge ? false : rules; }
  return p >= at;
}
process.on("exit", () => { if (aboutMode === "record") fs.writeFileSync(aboutFile, [...aboutAsked].map((k) => JSON.stringify(k)).join("\n") + "\n"); });
// What a model-backed run was asked and had no answer for (MISSING=<file>).
const missing = new Set();
process.on("exit", () => { if (process.env.MISSING) fs.writeFileSync(process.env.MISSING, [...missing].join("\n") + (missing.size ? "\n" : "")); });
const whoGroups = process.env.WHO ? JSON.parse(fs.readFileSync(process.env.WHO, "utf8")) : {};
const who = (name) => whoGroups[String(name)] ?? plain(name).trim();
const [fitsMode, fitsFile] = (process.env.FITS || "").split(":");
const fitsAsked = new Set();
const fitsJudged = fitsMode === "model" ? JSON.parse(fs.readFileSync(fitsFile, "utf8")) : null;
process.on("exit", () => { if (fitsMode === "record") fs.writeFileSync(fitsFile, [...fitsAsked].join("\n") + "\n"); });
const [refersMode, refersFile] = (process.env.REFERS || "").split(":");
const recording = refersMode === "record";
const asked = new Set();
const judged = refersMode === "model" ? JSON.parse(fs.readFileSync(refersFile, "utf8")) : null;
process.on("exit", () => { if (recording) fs.writeFileSync(refersFile, [...asked].map((k) => JSON.stringify(k)).join("\n") + "\n"); });
const totals = { n: 0, ok: 0, wrong: 0, silent: 0, without: 0, declined: 0, broke: 0 };
for (const set of sets) {
  const cases = fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
  const dir = `${scratch}/glue${kind}_${set}`;
  const glue = kind.startsWith("js") ? require(path.resolve(`${dir}/glue.cjs`)) : JSON.parse(fs.readFileSync(`${dir}/glue.json`, "utf8"));
  let ok = 0;
  cases.forEach((c, position) => { const id = c.id ?? position;
    let answer = null, note = "";
    try {
      if (kind.startsWith("js")) {
        const q = Object.fromEntries(c.ask.queries.map((x) => [x.name, x.records]));
        answer = glue[id] ? glue[id](q, helpers(c.ask.date)) ?? null : null;
      } else if (glue[id] && typeof glue[id] === "object") { note = `[no ho veu clar: ${glue[id].unclear}]`; totals.unclear = (totals.unclear || 0) + 1; totals.unclearRight = (totals.unclearRight || 0) + (c.expected === null);
      } else if (glue[id]) {
        const row = tables(c.ask.queries).prepare(glue[id]).get();
        answer = row ? { ...row } : null;
        if (answer) for (const [key, shape] of Object.entries(c.ask.schema.properties)) {
          if (shape.type === "array" && typeof answer[key] === "string") answer[key] = JSON.parse(answer[key]);
          if (shape.type === "boolean" && typeof answer[key] === "number") answer[key] = answer[key] !== 0;
        }
      }
      if (answer && Object.keys(c.ask.schema.properties).some((key) => answer[key] === null || answer[key] === undefined)) answer = null;
    } catch (error) { note = `[trencat: ${error.message}]`; answer = null; totals.broke++; }
    const good = right(c.expected, answer);
    ok += good; totals.n++; totals.ok += good; totals.wrong += !good && answer !== null; totals.silent += !good && answer === null;
    totals.without += c.expected === null; totals.declined += c.expected === null && answer === null;
    if (process.env.SCORES) console.log(`SCORE ${JSON.stringify({ set, id, good, answered: answer !== null, answer, nodata: c.expected === null, kind: c.kind })}`);
    if (verbose && !good) console.log(`  ✗ ${set}#${id} ${c.ask.instruction}\n     ${note} ${kind.startsWith("js") ? String(glue[id]).replace(/\s+/g, " ").slice(0, 330) : glue[id]}\n     → ${JSON.stringify(answer)}\n     esperat ${JSON.stringify(c.expected)} (calien ${c.needs})`);
  });
  console.log(`${set}: encerts ${ok}/${cases.length}`);
}
if (totals.unclear) console.log(`no ho veu clar: ${totals.unclear} (${totals.unclearRight} d\x27elles sense resposta possible)`);
console.log(`total: encerts ${totals.ok}/${totals.n} (${(100 * totals.ok / totals.n).toFixed(1)}%), respostes equivocades donades ${totals.wrong}, callades de més ${totals.silent}, diu que no n'hi ha quan no n'hi ha ${totals.declined}/${totals.without}, trencades ${totals.broke}`);
