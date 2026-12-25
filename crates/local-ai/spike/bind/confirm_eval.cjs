// confirm_eval.cjs <judged.json> [out-prefix]: the phone links names
// written the same, proposes the pairs a matcher scores above a
// threshold, and the person confirms each proposal once. Counts the
// questions and the real matches never proposed.
const fs = require("fs");
const [judgedPath, out] = process.argv.slice(2);
const judged = JSON.parse(fs.readFileSync(judgedPath, "utf8"));
const plain = (t) => String(t).normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase().trim();
// Who each written name is, per phone (1 flat, 2 family, 3 club), labelled by hand from the phones' contact lists.
const WHO = {
  "A. Vidal": "1arnau", "Arnau Vidal Coll": "1arnau", "AV": "1arnau", "Arnau": "1arnau 3arnau", "Arnau Tió Blanch": "3arnau", "Tió Blanch, Arnau": "3arnau",
  "Administració Finques Girona": "1admin", "Carme Font": "1carme", "Drogueria Ferrer": "1drog", "Elisenda Bosch": "1elisenda", "Instal·lacions Pujol": "1instal", "Quim Pujol": "1quim", "Viver Les Pedreres": "1viver",
  "J. Casals": "1jordi", "JC": "1jordi", "Jordi Casals Riera": "1jordi", "Jordi": "1jordi 2jordi 3jordi", "Jordi S.": "2jordi", "Jordi Solé Pujol": "2jordi", "Jordi Vilaró i Puigdollers": "3jordi", "Vilaró Puigdollers, Jordi": "3jordi",
  "L. Ferrer": "1laia", "LF": "1laia", "Laia Ferrer Bosch": "1laia", "Laia": "1laia 2laia 3laia", "Laia Solé Farré": "2laia", "Gurri Pujol, Laia": "3laia",
  "M. Puig": "1marta", "MP": "1marta", "Marta": "1marta", "Marta Puig": "1marta", "Marta Puig i Soler": "1marta",
  "Montse": "1montse 2avia 3montse", "Sra. Roca": "1montse", "Montserrat Roca Masó": "1montse", "àvia Montse": "2avia", "M. Pujol": "2avia", "Montserrat Pujol Bosch": "2avia", "Montserrat Ribas Coll": "3montse", "Ribas Coll, Montserrat": "3montse",
  "Núria": "1nuria 2nuria 3nuria", "Núria Vidal Coll": "1nuria", "N. Farré": "2nuria", "Núria Farré Roca": "2nuria", "Núria Casals Ferrer": "3nuria", "Casals Ferrer, Núria": "3nuria",
  "Pau": "1pau 2pau", "Pau Serra Pagès": "1pau", "Pau Solé Farré": "2pau",
  "Albert": "2albert 3albert", "Albert Cases Llobet": "2albert", "Albert Riera": "3albert", "Riera Comas, Albert": "3albert",
  "Anna Farré Roca": "2anna", "la tieta Anna": "2anna", "tieta Anna": "2anna",
  "Cristina Vilalta Mir": "2vilalta", "Dra. Vilalta": "2vilalta", "Dr. Bergés": "2berges", "Ramon Bergés Pons": "2berges", "Dr. Gené": "2gene", "Xavier Gené Torres": "2gene",
  "Gemma": "2gemma 3gemma", "Gemma Puigdemasa Coll": "2gemma", "Serra Vila, Gemma": "3gemma",
  "Jana": "2jana", "Jana Bertran Vidal": "2jana", "Marc": "2marc 3marc", "Marc Ibars Sola": "2marc", "Font Serrat, Marc": "3marc",
  "Marina": "2marina", "Marina Esteve Sanz": "2marina", "Òscar": "2oscar", "Òscar Ribalta Font": "2oscar", "Sílvia": "2silvia", "Sílvia Roca Badia": "2silvia",
  "Bonpreu de Pius XII": "2bonpreu", "Compra setmanal al Bonpreu de Pius XII": "2bonpreu", "CAP Rambla de Ferran": "2cap", "Clínica Dental Gené": "2clinica",
  "Bach Altimiras, Rosa": "3rosa", "Codina Sala, Josep Maria": "3jm", "Ester Vilalta": "3ester", "Vilalta Prat, Ester": "3ester", "Masferrer Roca, Xavier": "3xavier",
  "Pere": "3pere", "Pere Soler Masramon": "3pere", "Soler Masramon, Pere": "3pere", "Pujol Vinyeta, Teresa": "3teresa",
};
const UNCLEAR = new Set(["tots"]);
const who = (name) => (WHO[name] ? WHO[name].split(" ") : [`thing:${plain(name)}`]);
const pairs = Object.entries(judged).map(([key, p]) => { const [a, b] = key.split("|"); return { key, a, b, p }; }).filter((x) => !UNCLEAR.has(x.a) && !UNCLEAR.has(x.b));
for (const x of pairs) {
  x.same = who(x.a).some((e) => who(x.b).includes(e));
  x.written = plain(x.a) === plain(x.b);
  x.phone = [...who(x.a), ...who(x.b)].map((e) => e[0]).find((c) => "123".includes(c) && [who(x.a), who(x.b)].every((w) => w.some((e) => e[0] === c) || w[0].startsWith("thing"))) || "3";
}
const unknown = [...new Set(pairs.flatMap((x) => [x.a, x.b]))].filter((n) => !WHO[n]);
console.log(`pairs compared by the glue: ${pairs.length}; really the same: ${pairs.filter((x) => x.same).length}; written the same: ${pairs.filter((x) => x.written).length} (wrongly linked: ${pairs.filter((x) => x.written && !x.same).length})`);
console.log(`names treated as things, matching only themselves: ${unknown.length}`);
const open = pairs.filter((x) => !x.written);
console.log(`left for the matcher: ${open.length}, of which really the same: ${open.filter((x) => x.same).length}`);
for (const at of [0.5, 0.2, 0.05, 0.01, 0.001]) {
  const asked = open.filter((x) => x.p >= at);
  const missed = open.filter((x) => x.same && x.p < at);
  // A confirmed link makes later questions unnecessary when both names already sit with the same person.
  const group = new Map(); const find = (n) => { while (group.has(n) && group.get(n) !== n) n = group.get(n); return n; };
  let needed = 0;
  for (const x of [...asked].sort((m, n) => n.p - m.p)) { const [ra, rb] = [find(`${x.phone}${x.a}`), find(`${x.phone}${x.b}`)]; if (ra === rb) continue; needed++; if (x.same) { group.set(ra, ra); group.set(rb, ra); } }
  const per = [1, 2, 3].map((ph) => asked.filter((x) => x.phone == ph).length).join("/");
  console.log(`propose at ${at}: questions ${asked.length} (phones ${per}; ${asked.filter((x) => x.same).length} yes, ${asked.filter((x) => !x.same).length} no), after skipping implied ones ${needed}; real matches never proposed ${missed.length}${missed.length ? ": " + missed.map((x) => `${x.a}~${x.b}`).join("; ") : ""}`);
  if (out) fs.writeFileSync(`${out}_${at}.json`, JSON.stringify(Object.fromEntries(pairs.map((x) => [x.key, x.written || (x.p >= at && x.same) ? 1 : 0]))));
}
if (out) fs.writeFileSync(`${out}_truth.json`, JSON.stringify(Object.fromEntries(pairs.map((x) => [x.key, x.same ? 1 : 0]))));
if (process.env.LIST) for (const x of open.filter((x) => x.p >= Number(process.env.LIST)).sort((m, n) => n.p - m.p)) console.log(`  ${x.same ? "yes" : "NO "} ${x.p.toFixed(3)} ${x.a} ~ ${x.b}`);

// One question per name instead of per pair: best candidate first, and a
// yes rules out the other values of the candidate's own field (a name is
// one entry of a contact list).
if (process.env.WORLDS) {
  const fields = new Map();
  process.env.WORLDS.split(",").forEach((file, i) => {
    for (const tool of JSON.parse(fs.readFileSync(file, "utf8")).tools) for (const q of tool.queries) for (const r of q.records) for (const [f, v] of Object.entries(r)) for (const one of Array.isArray(v) ? v : [v]) {
      if (typeof one !== "string") continue; const k = `${i + 1}${one}`; if (!fields.has(k)) fields.set(k, new Set()); fields.get(k).add(`${q.name}.${f}`);
    }
  });
  const fieldsOf = (x, n) => fields.get(`${x.phone}${n}`) || new Set([`composed${x.phone}`]);
  for (const at of [0.5, 0.2, 0.05, 0.01]) {
    const groups = new Map(); const g = (k) => { if (!groups.has(k)) groups.set(k, new Set([k])); return groups.get(k); };
    let asked = 0, yes = 0, wrongSkip = [];
    for (const x of open.filter((x) => x.p >= at).sort((m, n) => n.p - m.p)) {
      const [ka, kb] = [`${x.phone}|${x.a}`, `${x.phone}|${x.b}`]; const [ga, gb] = [g(ka), g(kb)];
      if (ga === gb) continue;
      const taken = (group, other) => [...group].some((k) => k !== other && [...fieldsOf(x, k.slice(2))].some((f) => fieldsOf(x, other.slice(2)).has(f)));
      if (taken(ga, kb) || taken(gb, ka)) { if (x.same) wrongSkip.push(`${x.a}~${x.b}`); continue; }
      asked++;
      if (x.same) { yes++; for (const k of gb) { ga.add(k); groups.set(k, ga); } }
    }
    const linked = open.filter((x) => x.same && g(`${x.phone}|${x.a}`) === g(`${x.phone}|${x.b}`)).length;
    console.log(`one question per name, propose at ${at}: questions ${asked} (${yes} yes, ${asked - yes} no); real matches linked ${linked}/${open.filter((x) => x.same).length}; skipped wrongly: ${wrongSkip.join("; ") || "none"}`);
  }
}
