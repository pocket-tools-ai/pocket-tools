// split.js <out dir>: from each question set, what a tool's author would
// know (its own queries) and what an asking tool's author would know (the
// question and the shape of its answer), in separate folders.
const fs = require("fs");
const out = process.argv[2];
const sets = ["dev_hand", "dev_blind", "final_a", "final_b", "final_c", "final_d", "final_e", "final_f", "final_g"];
for (const set of sets) {
  const cases = fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
  const tools = {};
  for (const c of cases) for (const q of c.ask.queries) {
    tools[q.tool] ??= {};
    tools[q.tool][q.name] = { description: q.description, records: q.records.slice(0, 4) };
  }
  fs.mkdirSync(`${out}/offer_${set}`, { recursive: true });
  fs.mkdirSync(`${out}/ask_${set}`, { recursive: true });
  fs.writeFileSync(`${out}/offer_${set}/tools.json`, JSON.stringify(tools, null, 1));
  const questions = cases.map((c, id) => ({ id, today: c.ask.date, question: c.ask.instruction, answer: c.ask.schema.properties }));
  fs.writeFileSync(`${out}/ask_${set}/questions.json`, JSON.stringify(questions, null, 1));
}
