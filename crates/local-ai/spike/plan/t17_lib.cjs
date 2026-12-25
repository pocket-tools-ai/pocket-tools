const TODAY = "2026-09-07";
const eq = (f, v) => `(.${f} | ascii_downcase) == "${v.toLowerCase()}"`;
const has = (f, v) => `.${f} | ascii_downcase | contains("${v.toLowerCase()}")`;
const inl = (f, v) => `any(.${f}[]; ascii_downcase == "${v.toLowerCase()}")`;
const rng = (f, a, b) => `.${f} >= "${a}" and .${f} <= "${b}"`;
const sel = (q, c) => c ? `.${q}[] | select(${c})` : `.${q}[]`;
const lk = (q, c, prop, field) => `first(${sel(q, c)}) | {${prop}: .${field || prop}}`;
const lkv = (q, c, prop, expr) => `first(${sel(q, c)}) | {${prop}: (${expr})}`;
const cnt = (q, c, prop = "total") => c ? `{${prop}: ([${sel(q, c)}] | length)}` : `{${prop}: (.${q} | length)}`;
const sm = (q, c, field, prop) => `{${prop}: (([${sel(q, c)} | .${field}] | add) // 0)}`;
const av = (q, c, field, prop) => `{${prop}: ([${sel(q, c)} | .${field}] | add / length)}`;
const ls = (q, c, field, prop, uniq) => `{${prop}: [${sel(q, c)} | .${field}]${uniq ? " | unique" : ""}}`;
const mx = (q, kind, f, props, c) => {
  const body = c ? `[${sel(q, c)}]` : `.${q}`;
  return `${body} | ${kind}_by(.${f}) | {${props.map(p => Array.isArray(p) ? `${p[0]}: .${p[1]}` : `${p}: .${p}`).join(", ")}}`;
};
const ex = [];
const S = {s:"string", n:"number", i:"integer", b:"boolean", l:"strings", d:"date"};
function E(list) { return (question, props, queries, filter) => list.push({question, props, queries, filter}); }
function schema(props) {
  const properties = {};
  for (const [n, t] of props) {
    if (t === "date") properties[n] = {type:"string", description:"AAAA-MM-DD"};
    else if (t === "strings") properties[n] = {type:"array", items:{type:"string"}};
    else properties[n] = {type: t};
  }
  return {type:"object", properties, required: props.map(p => p[0])};
}
const rows = (keys, list) => list.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));
module.exports = {TODAY, eq, has, inl, rng, sel, lk, lkv, cnt, sm, av, ls, mx, E, schema, rows};
