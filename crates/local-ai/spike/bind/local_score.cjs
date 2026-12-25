// local_score.cjs <written.txt> <set>: scores SQL a local model wrote, one JSON string per case.
const fs = require("fs");
const { answer, right } = require("./words2sql.cjs");
const [written, set] = process.argv.slice(2);
const cases = fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
const lines = fs.readFileSync(written, "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l));
let ok = 0, wrong = 0, silent = 0, broke = 0;
cases.forEach((c, i) => {
  let text = (lines[i] ?? "").replace(/^```sql\s*|```$/g, "").trim(), got = null;
  const start = text.search(/SELECT/i); if (start > 0) text = text.slice(start);
  try { got = text === "res" || !text ? null : answer(c.ask.queries, text.split(";")[0], c.ask.schema); } catch { broke++; }
  const good = right(c.expected, got);
  ok += good; wrong += !good && got !== null; silent += !good && got === null;
  if (process.env.VERBOSE && !good) console.log(`  ✗ ${c.ask.instruction}\n     ${text.slice(0, 300)}\n     → ${JSON.stringify(got)} / ${JSON.stringify(c.expected)}`);
});
console.log(`${set}: encerts ${ok}/${lines.length} de ${cases.length}, equivocades ${wrong}, callades ${silent}, trencades ${broke}`);
