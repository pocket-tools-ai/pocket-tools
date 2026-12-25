// values_eval.cjs <pairs.json>: how well each matcher decides whether a
// stored value is about what was asked: the text rules, and an embedding
// model's similarity at the threshold that suits it best.
const fs = require("fs");
const { spawnSync } = require("child_process");
const pairs = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
const embedder = process.env.EMBEDDER || `${process.env.HOME}/.cache/einesdebutxaca-models/e5-small-twinsuns-q8_0.gguf`;
const plain = (t) => String(t ?? "").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
function has(held, wanted) { const [t, p] = [plain(held), plain(wanted).trim()]; if (!p) return false; if (t.includes(p)) return true; const stems = p.split(/\s+/).map((w) => (w.length > 4 ? w.slice(0, Math.max(4, w.length - 2)) : w)); const words = t.split(/[^a-z0-9]+/); return stems.every((s) => words.some((w) => w.startsWith(s))); }
function embed(asked) {
  const ran = spawnSync(`${__dirname}/../../../../target/spike-native/release/examples/embed`, [embedder], { input: asked.map((a) => JSON.stringify(a)).join("\n") + "\n", maxBuffer: 1 << 30, encoding: "utf8" });
  return ran.stdout.split("\n").filter(Boolean).map(JSON.parse);
}
const cosine = (a, b) => { let d = 0, x = 0, y = 0; for (let i = 0; i < a.length; i++) { d += a[i] * b[i]; x += a[i] * a[i]; y += b[i] * b[i]; } return d / Math.sqrt(x * y); };
const relations = [...new Set(pairs.map((p) => p.relation))];
function report(name, said) {
  const judged = pairs.map((p, i) => ({ ...p, said: said(p, i) })).filter((p) => p.label !== "maybe");
  const right = judged.filter((p) => (p.label === "yes") === p.said).length;
  const per = relations.map((r) => { const of = pairs.map((p, i) => ({ ...p, said: said(p, i) })).filter((p) => p.relation === r); return `${r} ${of.filter((p) => p.said).length}/${of.length}`; });
  console.log(`${name}: encerta ${right}/${judged.length} (${(100 * right / judged.length).toFixed(1)}%)\n   diu que sí: ${per.join(", ")}`);
}
report("regles de text", (p) => has(p.stored, p.asked));
for (const [label, sideA, sideB] of [["embeddings (pregunta/passatge)", "query", "passage"], ["embeddings (simètric)", "query", "query"]]) {
  const a = embed(pairs.map((p) => ({ side: sideA, text: p.asked })));
  const b = embed(pairs.map((p) => ({ side: sideB, text: p.stored })));
  const sims = pairs.map((_, i) => cosine(a[i], b[i]));
  let best = { right: -1 };
  for (let t = 0.7; t <= 0.99; t += 0.005) { const right = pairs.filter((p, i) => p.label !== "maybe" && (p.label === "yes") === (sims[i] >= t)).length; if (right > best.right) best = { right, t }; }
  report(`${label}, llindar ${best.t.toFixed(3)}`, (p, i) => sims[i] >= best.t);
  report(`${label} o regles`, (p, i) => sims[i] >= best.t || has(p.stored, p.asked));
  const mean = (r) => { const s = sims.filter((_, i) => pairs[i].relation === r); return (s.reduce((x, y) => x + y, 0) / s.length).toFixed(3); };
  console.log(`   semblança mitjana: ${relations.map((r) => `${r} ${mean(r)}`).join(", ")}`);
}
