// run.cjs <scratch dir> <set>...: answers each question of a set from the
// needs and code its asking author wrote and the offers the tools' authors
// wrote, paired here with no language model: roles and an embedding.
//
// env: KIND, FIELD (weights), LEAST (below this score nothing matches),
// VERBOSE, EMBEDDER.
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");

const [scratch, ...sets] = process.argv.slice(2);
const env = (name, otherwise) => (process.env[name] === undefined ? otherwise : Number(process.env[name]));
const KIND = env("KIND", 1), FIELD = env("FIELD", 1), LEAST = env("LEAST", 0), ROLE_MISS = env("ROLE_MISS", 0.08);
const verbose = !!process.env.VERBOSE;
const here = __dirname;
const embedder = process.env.EMBEDDER || `${process.env.HOME}/.cache/einesdebutxaca-models/e5-small-twinsuns-q8_0.gguf`;
const cachePath = `${scratch}/embeddings.json`;
const cache = fs.existsSync(cachePath) ? JSON.parse(fs.readFileSync(cachePath, "utf8")) : {};

function embedAll(asked) {
  const missing = [...new Set(asked.map((a) => JSON.stringify(a)))].filter((key) => !(key in cache));
  if (missing.length === 0) return;
  const ran = spawnSync(`${here}/../../../../target/spike-native/release/examples/embed`, [embedder], { input: missing.join("\n") + "\n", maxBuffer: 1 << 30, encoding: "utf8" });
  const lines = ran.stdout.split("\n").filter(Boolean);
  if (lines.length !== missing.length) throw new Error(`embedder gave ${lines.length} of ${missing.length}: ${ran.stderr.slice(-300)}`);
  missing.forEach((key, i) => (cache[key] = JSON.parse(lines[i])));
  fs.writeFileSync(cachePath, JSON.stringify(cache));
}
const vector = (side, text) => cache[JSON.stringify({ side, text })];
const cosine = (a, b) => {
  let dot = 0, na = 0, nb = 0;
  for (let i = 0; i < a.length; i++) { dot += a[i] * b[i]; na += a[i] * a[i]; nb += b[i] * b[i]; }
  return dot / Math.sqrt(na * nb);
};

// Roles an author could reasonably have chosen one for the other.
const NEAR = [["diners", "quantitat"], ["nom", "text"], ["nom", "categoria"], ["categoria", "text"], ["persona", "nom"], ["lloc", "nom"], ["lloc", "text"], ["persona", "text"], ["categoria", "si_no"], ["llista", "text"], ["data", "hora"]];
const roleFits = (a, b) => process.env.AUTO ? (COARSE[a] === b ? 0 : (COARSE[a] === "text" && b === "llista") || (COARSE[a] === "llista" && b === "text") || (a === "categoria" && b === "si_no") || (a === "si_no" && b === "text") ? ROLE_MISS : null) : (a === b ? 0 : NEAR.some(([x, y]) => (x === a && y === b) || (x === b && y === a)) ? ROLE_MISS : null);

const kindText = (k) => `${k.kind}: ${k.description}`;
const fieldText = (name, f) => (f.description ? `${name.replace(/_/g, " ")}: ${f.description}` : name.replace(/_/g, " "));

/// Which of the offer's fields each needed field is, and how well it fits.
function pair(need, offer) {
  const pairs = [];
  for (const [wanted, w] of Object.entries(need.fields || {})) for (const [held, h] of Object.entries(offer.fields || {})) {
    const miss = roleFits(w.role, h.role);
    if (miss === null) continue;
    pairs.push({ wanted, held, score: cosine(vector("query", fieldText(wanted, w)), vector("passage", fieldText(held, h))) - miss });
  }
  pairs.sort((a, b) => b.score - a.score);
  const mapping = {}, taken = new Set(), scores = [];
  for (const p of pairs) {
    if (p.wanted in mapping || taken.has(p.held)) continue;
    mapping[p.wanted] = p.held;
    taken.add(p.held);
    if (!need.fields[p.wanted].optional) scores.push(p.score);
  }
  const lacking = Object.entries(need.fields || {}).filter(([name, f]) => !f.optional && !(name in mapping)).map(([name]) => name);
  if (lacking.length) return null;
  const kind = cosine(vector("query", kindText(need)), vector("passage", kindText(offer)));
  const fields = scores.length ? scores.reduce((a, b) => a + b, 0) / scores.length : kind;
  return { mapping, score: (KIND * kind + FIELD * fields) / (KIND + FIELD), kind, fields, weakest: scores.length ? Math.min(...scores) : 1 };
}

const plain = (text) => String(text ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
const has = (text, piece) => {
  const [t, p] = [plain(text), plain(piece).trim()];
  if (!p) return false;
  if (t.includes(p)) return true;
  const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w));
  const words = t.split(/[^a-z0-9]+/);
  return stems.every((stem) => words.some((word) => word.startsWith(stem)));
};
const texts = (value) => (typeof value === "string" ? [value] : Array.isArray(value) ? value.flatMap(texts) : value && typeof value === "object" ? Object.values(value).flatMap(texts) : []);
const day = (date) => new Date(`${date}T12:00:00Z`);
const iso = (d) => d.toISOString().slice(0, 10);
const helpers = (today) => ({
  today,
  same: (a, b) => plain(a).trim() === plain(b).trim(),
  has,
  mentions: (record, piece) => texts(record && record._raw ? record._raw : record).some((text) => has(text, piece)),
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
  if (got === undefined) return false;
  if (typeof expected === "number" && typeof got === "number") return Math.abs(expected - got) < 0.01;
  if (typeof expected === "string" && typeof got === "string") { const [a, b] = [text(expected), text(got)]; return b !== "" && (a === b || a.includes(b) || b.includes(a)); }
  if (Array.isArray(expected) && Array.isArray(got)) { const a = expected.map(text).sort(); const b = [...new Set(got.map(text))].sort(); return JSON.stringify(a) === JSON.stringify(b); }
  return JSON.stringify(expected) === JSON.stringify(got);
}
const right = (expected, answer) => (expected === null ? answer === null : answer !== null && typeof answer === "object" && Object.entries(expected).every(([k, v]) => same(v, answer[k])));

const isDate = (v) => typeof v === "string" && /^\d{4}-\d{2}-\d{2}$/.test(v);
function seen(query) {
  const fields = {};
  const names = [...new Set(query.records.flatMap((r) => Object.keys(r)))];
  for (const name of names) {
    const values = query.records.map((r) => r[name]).filter((v) => v !== null && v !== undefined);
    const role = values.every((v) => typeof v === "number") ? "nombre" : values.every((v) => typeof v === "boolean") ? "si_no" : values.every(isDate) ? "data" : values.every(Array.isArray) ? "llista" : "text";
    const shown = [...new Set(values.flat().map(String))].slice(0, 4).join(", ");
    fields[name] = { role, description: process.env.AUTO === "values" ? shown : "" };
  }
  return { kind: query.name.replace(/_/g, " "), description: query.description, fields };
}
const COARSE = { diners: "nombre", quantitat: "nombre", data: "data", hora: "text", persona: "text", lloc: "text", nom: "text", categoria: "text", si_no: "si_no", text: "text", llista: "llista" };
const loaded = sets.map((set) => ({
  set,
  cases: fs.readFileSync(`${here}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse),
  offers: JSON.parse(fs.readFileSync(`${scratch}/offer_${set}/offers.json`, "utf8")),
  views: fs.existsSync(`${scratch}/offer_${set}/views.json`) ? JSON.parse(fs.readFileSync(`${scratch}/offer_${set}/views.json`, "utf8")) : {},
  asks: require(path.resolve(`${scratch}/${process.env.ASKS || "v1_asks/ask_" + set + "/asks.cjs"}`)),
}));
const wanted = [];
for (const { offers, asks, cases } of loaded) {
  if (process.env.AUTO) for (const q of cases[0].ask.queries) offers[q.name] = seen(q);
  for (const o of Object.values(offers)) { wanted.push({ side: "passage", text: kindText(o) }); for (const [n, f] of Object.entries(o.fields || {})) wanted.push({ side: "passage", text: fieldText(n, f) }); }
  for (const a of asks) for (const n of Object.values(a.needs || {})) { if (n.type) continue; wanted.push({ side: "query", text: kindText(n) }); for (const [name, f] of Object.entries(n.fields || {})) wanted.push({ side: "query", text: fieldText(name, f) }); }
}
embedAll(wanted);

// With BINDER, a small model says which query each need is and which
// field is which; the embedding pairing is kept beside it, to see when the
// two agree.
const bindings = {};
if (process.env.BINDER) {
  const cachePath = `${scratch}/bindings_${path.basename(process.env.BINDER)}.json`;
  const kept = fs.existsSync(cachePath) ? JSON.parse(fs.readFileSync(cachePath, "utf8")) : {};
  const asked = [];
  for (const { cases, asks } of loaded) cases.forEach((c, id) => {
    const ask = asks.find((a) => a.id === id);
    for (const need of Object.values((ask && ask.needs) || {})) {
      if (need.type) continue;
      const line = JSON.stringify({ need: { kind: need.kind, description: need.description, fields: Object.entries(need.fields || {}).map(([name, f]) => ({ name, role: String(f.role), description: String(f.description || ""), optional: !!f.optional })) }, queries: c.ask.queries });
      if (!(line in kept) && !asked.includes(line)) asked.push(line);
    }
  });
  if (asked.length) {
    const ran = spawnSync(`${here}/../../../../target/spike-native/release/examples/bind_tool`, ["serve", process.env.BINDER], { input: asked.join("\n") + "\n", maxBuffer: 1 << 30, encoding: "utf8", env: { ...process.env, THREADS: process.env.THREADS || "8" } });
    const lines = ran.stdout.split("\n").filter(Boolean);
    if (lines.length !== asked.length) throw new Error(`binder gave ${lines.length} of ${asked.length}: ${ran.stderr.slice(-400)}`);
    asked.forEach((line, i) => (kept[line] = JSON.parse(lines[i])));
    fs.writeFileSync(cachePath, JSON.stringify(kept));
  }
  Object.assign(bindings, kept);
}
const judged = (need, queries) => bindings[JSON.stringify({ need: { kind: need.kind, description: need.description, fields: Object.entries(need.fields || {}).map(([name, f]) => ({ name, role: String(f.role), description: String(f.description || ""), optional: !!f.optional })) }, queries })];

const totals = { n: 0, ok: 0, found: 0, withData: 0, declinedRight: 0, without: 0, wrongShown: 0 };
for (const { set, cases, offers, asks, views } of loaded) {
  let ok = 0, found = 0, withData = 0;
  cases.forEach((c, id) => {
    const ask = asks.find((a) => a.id === id);
    let answer = null, note = "", sources = [], least = 1, margin = 1, weakest = 1, kind = 1, guessed = false, held = 1, queryHeld = 1, agree = true, millis = 0;
    if (!ask) note = "no entry";
    else {
      const data = {};
      for (const [alias, need] of Object.entries(ask.needs || {})) {
        if (need.type) {
          // Exact: every record on the phone that its tool says is of this type.
          const records = [];
          let held = false;
          for (const q of c.ask.queries) for (const view of views[q.name] || []) {
            if (view.type !== need.type) continue;
            held = true;
            sources.push(q.name);
            for (const raw of q.records) {
              const record = {};
              for (const [name, from] of Object.entries(view.fields || {})) {
                record[name] = typeof from === "string" ? raw[from] ?? null : "value" in from ? from.value : "equals" in from ? plain(raw[from.field]) === plain(from.equals) : null;
              }
              Object.defineProperty(record, "_raw", { value: raw });
              records.push(new Proxy(record, { get: (target, key) => (key in target || typeof key === "symbol" ? target[key] : null) }));
            }
          }
          note += ` [${alias} = ${need.type}: ${held ? records.length + " de " + [...new Set(sources)].join("+") : "ningú en té"}]`;
          data[alias] = held ? records : null;
          continue;
        }
        guessed = true;
        const fits = c.ask.queries.map((q) => ({ q, fit: offers[q.name] ? pair(need, offers[q.name]) : null })).filter((x) => x.fit).sort((a, b) => b.fit.score - a.fit.score);
        let best = fits[0];
        if (process.env.BOUND) {
          // A binding made elsewhere from the declarations alone, no records seen.
          const file = `${scratch}/${process.env.BOUND}_${set}/bound.json`;
          const said = (JSON.parse(fs.readFileSync(file, "utf8"))[id] || {})[alias];
          const mapping = Object.fromEntries(Object.entries((said && said.fields) || {}).filter(([, from]) => from !== null));
          agree = agree && (!said || said.query === null ? !best : !!best && best.q.name === said.query && Object.entries(mapping).every(([name, from]) => best.fit.mapping[name] === from));
          const q = said && said.query ? c.ask.queries.find((q) => q.name === said.query) : null;
          if (!q) { data[alias] = null; note += ` [${alias}: res${best ? `; per semblança ${best.q.name}` : ""}]`; continue; }
          best = { q, fit: { mapping, score: 1, weakest: 1, kind: 1 } };
          fits.length = 1;
        } else if (process.env.BINDER) {
          const said = judged(need, c.ask.queries);
          if (!said || said.error) { data[alias] = null; note += ` [${alias}: ${said ? said.error : "sense resposta"}]`; held = 0; continue; }
          held = Math.min(held, said.held); queryHeld = Math.min(queryHeld, said.query_held); millis += said.millis;
          const mapping = Object.fromEntries(said.bound.fields.filter(([, from]) => from !== null));
          const lacking = Object.entries(need.fields || {}).filter(([name, f]) => !f.optional && !(name in mapping)).map(([name]) => name);
          agree = agree && (said.bound.query === null ? !best : !!best && best.q.name === said.bound.query && Object.entries(mapping).every(([name, from]) => best.fit.mapping[name] === from));
          if (said.bound.query === null || (lacking.length && !process.env.LENIENT)) { data[alias] = null; note += ` [${alias}: el model diu ${said.bound.query === null ? "res" : "que falta " + lacking} (${said.held.toFixed(2)})${best ? `; per semblança ${best.q.name}` : ""}]`; continue; }
          const q = c.ask.queries.find((q) => q.name === said.bound.query);
          best = { q, fit: { mapping, score: said.held, weakest: 1, kind: 1 } };
          fits.length = 1;
        }
        if (!best || best.fit.score < LEAST) { data[alias] = null; note += ` [${alias}: res${best ? ` (${best.q.name} ${best.fit.score.toFixed(2)})` : ""}]`; least = Math.min(least, best ? best.fit.score : 0); continue; }
        least = Math.min(least, best.fit.score); weakest = Math.min(weakest, best.fit.weakest); kind = Math.min(kind, best.fit.kind); margin = Math.min(margin, fits[1] ? best.fit.score - fits[1].fit.score : 1);
        sources.push(best.q.name);
        note += ` [${alias} ← ${best.q.name} ${best.fit.score.toFixed(2)}${fits[1] ? `, després ${fits[1].q.name} ${fits[1].fit.score.toFixed(2)}` : ""} ${JSON.stringify(best.fit.mapping)}]`;
        data[alias] = best.q.records.map((raw) => {
          const record = {};
          for (const name of Object.keys(need.fields || {})) record[name] = best.fit.mapping[name] !== undefined ? raw[best.fit.mapping[name]] ?? null : null;
          Object.defineProperty(record, "_raw", { value: raw });
          return record;
        });
      }
      if (Object.values(data).some((records) => records === null)) answer = null;
      else try { answer = ask.compute(data, helpers(c.ask.date)) ?? null; } catch (error) { note += ` [codi: ${error.message}]`; answer = null; }
    }
    const good = right(c.expected, answer);
    const sourced = c.needs.length > 0 && c.needs.every((n) => sources.includes(n));
    ok += good; found += sourced; withData += c.needs.length > 0;
    totals.without += c.expected === null; totals.declinedRight += c.expected === null && answer === null;
    totals.wrongShown += !good && answer !== null;
    const way = guessed ? "guessed" : "exact"; totals[way] ??= { n: 0, ok: 0, wrong: 0 }; totals[way].n++; totals[way].ok += good; totals[way].wrong += !good && answer !== null;
    if (process.env.SCORES) console.log(`SCORE ${JSON.stringify({ set, id, good, answered: answer !== null, least, sourced, margin, weakest, kind, guessed, held, queryHeld, agree, millis, nodata: c.expected === null })}`);
    if (verbose && !good) console.log(`  ✗ ${set}#${id} ${c.ask.instruction}\n     ${note.trim()}\n     → ${JSON.stringify(answer)}\n     esperat ${JSON.stringify(c.expected)} (calien ${c.needs})`);
  });
  console.log(`${set}: encerts ${ok}/${cases.length}, troba la font ${found}/${withData}`);
  totals.n += cases.length; totals.ok += ok; totals.found += found; totals.withData += withData;
}
console.log(`total: encerts ${totals.ok}/${totals.n} (${(100 * totals.ok / totals.n).toFixed(1)}%), troba la font ${totals.found}/${totals.withData}, diu que no n'hi ha quan no n'hi ha ${totals.declinedRight}/${totals.without}, respostes equivocades donades ${totals.wrongShown}`);
for (const way of ["exact", "guessed"]) if (totals[way]) console.log(`  ${way === "exact" ? "només tipus estàndard" : "amb algun tipus propi"}: ${totals[way].ok}/${totals[way].n} encerts, ${totals[way].wrong} respostes equivocades donades`);
