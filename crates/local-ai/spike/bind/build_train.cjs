// build_train.cjs <train dir> > examples.jsonl: binding examples from the
// needs written blind and their labels, each among other queries as a
// phone would hold them, and sometimes without the query that fits.
const fs = require("fs");
const dir = process.argv[2];
let seed = 29;
const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const shuffled = (list) => list.map((x) => [random(), x]).sort((a, b) => a[0] - b[0]).map(([, x]) => x);
const sets = [];
for (const name of fs.readdirSync(dir)) {
  try {
    const { file } = JSON.parse(fs.readFileSync(`${dir}/${name}/picked.json`, "utf8"));
    const data = JSON.parse(fs.readFileSync(file, "utf8"));
    const queries = data.tools.flatMap((t) => t.queries.map((q) => ({ name: q.name, tool: t.name, description: q.description, records: q.records })));
    sets.push({ name, queries, needs: JSON.parse(fs.readFileSync(`${dir}/${name}/a/needs.json`, "utf8")), labels: JSON.parse(fs.readFileSync(`${dir}/${name}/b/labels.json`, "utf8")) });
  } catch (error) { console.error(`skipped ${name}: ${error.message}`); }
}
let written = 0, none = 0, dropped = 0;
for (const set of sets) {
  const foreign = sets.filter((other) => other !== set).flatMap((other) => other.queries).filter((q) => !set.queries.some((mine) => mine.name === q.name));
  for (const [id, needs] of Object.entries(set.needs)) for (const [alias, need] of Object.entries(needs)) {
    const label = set.labels[id] && set.labels[id][alias];
    const names = Object.keys(need.fields || {});
    if (!label || !need.kind || !need.description || names.length === 0) { dropped++; continue; }
    const query = label.query ? set.queries.find((q) => q.name === label.query) : null;
    if (label.query && !query) { dropped++; continue; }
    const held = query ? new Set(query.records.flatMap((r) => Object.keys(r))) : new Set();
    const mapped = names.map((n) => [n, (label.fields || {})[n] ?? null]);
    const used = mapped.map(([, h]) => h).filter(Boolean);
    if (query && (used.some((h) => !held.has(h)) || new Set(used).size !== used.length)) { dropped++; continue; }
    const fields = names.map((n) => ({ name: n, role: String(need.fields[n].role), description: String(need.fields[n].description || ""), optional: !!need.fields[n].optional }));
    const asked = { kind: need.kind, description: need.description, fields };
    const variants = query ? ["with", "with", "with", random() < 0.45 ? "without" : null].filter(Boolean) : ["without", "without"];
    for (const variant of variants) {
      const siblings = query ? set.queries.filter((q) => q.tool === query.tool && q.name !== query.name) : [];
      const others = shuffled(set.queries.filter((q) => q !== query && !siblings.includes(q)));
      const far = shuffled(foreign);
      const more = 2 + Math.floor(random() * 7);
      let pool = [...siblings, ...others.slice(0, Math.floor(random() * (more + 1)))];
      pool = [...pool, ...far.slice(0, Math.max(0, more - pool.length))];
      const seen = new Set();
      let queries = (variant === "with" ? [query, ...pool] : pool).filter((q) => !seen.has(q.name) && seen.add(q.name));
      if (queries.length === 0) continue;
      queries = shuffled(queries);
      const bound = variant === "with" ? { query: query.name, fields: mapped } : { query: null, fields: [] };
      none += variant !== "with";
      console.log(JSON.stringify({ ask: { need: asked, queries }, bound, from: `${set.name}#${id}` }));
      written++;
    }
  }
}
console.error(`${written} examples (${none} with no query that fits) from ${sets.length} sets, ${dropped} needs dropped`);
