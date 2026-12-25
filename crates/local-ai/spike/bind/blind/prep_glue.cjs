// prep_glue.cjs <scratch> <instructions.md> <n>...: the folder a glue writer gets: MCP listings built from the
// tools' declared schemas, and the asks (instruction, today, result schema). No data.
const fs = require("fs"); const [S, instructions, ...phones] = process.argv.slice(2);
for (const n of phones) {
  const world = JSON.parse(fs.readFileSync(`${S}/multi_${n}/world.json`, "utf8")); const schemas = JSON.parse(fs.readFileSync(`${S}/schema_multi_${n}/schemas.json`, "utf8"));
  const servers = {};
  for (const tool of world.tools) servers[tool.name] = { tools: tool.queries.map((q) => { if (!schemas[q.name]) throw new Error(`no schema for ${q.name}`); return { name: q.name, title: schemas[q.name].title, description: q.description, inputSchema: { type: "object", properties: {}, additionalProperties: false }, outputSchema: { type: "object", properties: { records: { type: "array", items: schemas[q.name] } }, required: ["records"] }, annotations: { readOnlyHint: true } }; }) };
  const asks = JSON.parse(fs.readFileSync(`${S}/blind_${n}/asks.json`, "utf8")).map((a) => ({ id: a.id, today: world.today, instruction: a.instruction, resultSchema: a.schema }));
  const dir = `${S}/gluesqlj_multi_${n}`; fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(`${dir}/servers.json`, JSON.stringify(servers, null, 1)); fs.writeFileSync(`${dir}/asks.json`, JSON.stringify(asks, null, 1)); fs.copyFileSync(instructions, `${dir}/GLUE_MCP.md`);
  console.log(n, Object.keys(servers).length, "tools", asks.length, "asks");
}
