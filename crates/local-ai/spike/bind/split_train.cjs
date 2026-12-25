// split_train.cjs <out dir> <per file> <teacher files…>: for each teacher
// file, what an asking author would see (a/) and what a labeller sees (b/).
const fs = require("fs");
const [out, perFile, ...files] = process.argv.slice(2);
let seed = 17;
const random = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
for (const file of files) {
  let data;
  try { data = JSON.parse(fs.readFileSync(file, "utf8")); } catch { continue; }
  if (!Array.isArray(data.tools) || !Array.isArray(data.examples) || data.tools.some((t) => !Array.isArray(t.queries) || t.queries.some((q) => !Array.isArray(q.records)))) continue;
  const name = file.split("/").pop().replace(".json", "");
  const names = new Set(data.tools.flatMap((t) => t.queries.map((q) => q.name)));
  const usable = data.examples.filter((e) => e.schema && e.schema.properties && (e.queries || []).every((q) => names.has(q)));
  const picked = usable.map((e) => [random(), e]).sort((a, b) => a[0] - b[0]).slice(0, Number(perFile)).map(([, e]) => e);
  fs.mkdirSync(`${out}/${name}/a`, { recursive: true });
  fs.mkdirSync(`${out}/${name}/b`, { recursive: true });
  fs.writeFileSync(`${out}/${name}/a/questions.json`, JSON.stringify(picked.map((e, id) => ({ id, question: e.question, answer: e.schema.properties })), null, 1));
  const tools = {};
  for (const t of data.tools) { tools[t.name] = {}; for (const q of t.queries) tools[t.name][q.name] = { description: q.description, records: q.records.slice(0, 4) }; }
  fs.writeFileSync(`${out}/${name}/b/tools.json`, JSON.stringify(tools, null, 1));
  fs.writeFileSync(`${out}/${name}/b/truth.json`, JSON.stringify(picked.map((e, id) => ({ id, question: e.question, queries: e.queries || [] })), null, 1));
  fs.writeFileSync(`${out}/${name}/picked.json`, JSON.stringify({ date: data.date, file, picked }));
  for (const f of ["VOCABULARY.md", "ASKER.md"]) fs.copyFileSync(`${__dirname}/${f}`, `${out}/${name}/a/${f}`);
  fs.copyFileSync(`${__dirname}/LABEL.md`, `${out}/${name}/b/LABEL.md`);
}
