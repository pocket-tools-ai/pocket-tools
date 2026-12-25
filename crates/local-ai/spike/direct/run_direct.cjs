// run_direct.cjs <server url> <out dir> <set...>: a general model answers each ask directly:
// it reads every tool's records and the ask, and writes the JSON result (or null).
// THINK=1 lets the model reason first; otherwise the answer is constrained to the result schema.
const fs = require("fs");
const { right } = require("../bind/words2sql.cjs");
const [url, out, ...sets] = process.argv.slice(2);
const think = process.env.THINK === "1";
const SYSTEM = `Ets dins d'un telèfon que té diverses eines petites, cadascuna amb les seves dades. Una eina demana una cosa i tu la respons amb les dades de les altres eines.
Respon només amb un objecte JSON que segueixi exactament l'esquema demanat. Les dates van com a "AAAA-MM-DD". Compta i suma amb cura, registre per registre.
Si cap eina del telèfon té les dades per respondre, respon null.`;
const prompt = (ask) => `Avui és ${ask.date}.\n\nDades de les eines del telèfon:\n${ask.queries.map((q) => `## ${q.tool}: ${q.name}\n${q.description}\n${q.records.map((r) => JSON.stringify(r)).join("\n")}`).join("\n\n")}\n\nDemanda: ${ask.instruction}\n\nEsquema del resultat:\n${JSON.stringify(ask.schema)}`;
(async () => {
  fs.mkdirSync(out, { recursive: true });
  for (const set of sets) {
    const cases = fs.readFileSync(`${__dirname}/../plan/${set}.jsonl`, "utf8").split("\n").filter(Boolean).map(JSON.parse);
    const file = `${out}/${set}.jsonl`, done = fs.existsSync(file) ? fs.readFileSync(file, "utf8").split("\n").filter(Boolean).map(JSON.parse) : [];
    const started = Date.now();
    for (let i = done.length; i < cases.length; i++) {
      const ask = cases[i].ask, body = { messages: [{ role: "system", content: SYSTEM }, { role: "user", content: prompt(ask) }], temperature: 0, max_tokens: think ? 6000 : 700, cache_prompt: true,
        chat_template_kwargs: { enable_thinking: think } };
      if (!think) body.response_format = { type: "json_schema", json_schema: { name: "resultat", schema: { anyOf: [ask.schema, { type: "null" }] } } };
      let text = "", got = null;
      try {
        const reply = await (await fetch(`${url}/v1/chat/completions`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(body) })).json();
        text = reply.choices?.[0]?.message?.content ?? JSON.stringify(reply).slice(0, 300);
        const cut = text.replace(/<think>[\s\S]*?<\/think>/g, "").replace(/```json|```/g, "").trim(), from = cut.indexOf("{");
        got = /^null/.test(cut) || from < 0 ? null : JSON.parse(cut.slice(from, cut.lastIndexOf("}") + 1));
      } catch (error) { text += ` !! ${error.message}`; }
      done.push({ got, text: text.slice(-400) });
      fs.appendFileSync(file, JSON.stringify(done[i]) + "\n");
    }
    let ok = 0, wrong = 0, silent = 0, answerable = [0, 0], unanswerable = [0, 0];
    cases.forEach((c, i) => {
      const good = right(c.expected, done[i].got), group = c.expected === null ? unanswerable : answerable;
      ok += good; group[0] += good; group[1]++; wrong += !good && done[i].got !== null; silent += !good && done[i].got === null;
    });
    console.log(`${set}: ${ok}/${cases.length} right (answerable ${answerable.join("/")}, unanswerable ${unanswerable.join("/")}), wrong ${wrong}, silent ${silent}, ${Math.round((Date.now() - started) / 1000)}s`);
  }
})();
