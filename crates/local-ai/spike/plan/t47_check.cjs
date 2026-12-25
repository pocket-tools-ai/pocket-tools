const fs = require('fs');
const { spawnSync } = require('child_process');
const dir = __dirname;
const d = JSON.parse(fs.readFileSync(dir + '/t47.json'));
const recs = {}; for (const t of d.tools) for (const q of t.queries) recs[q.name] = q.records;
let bad = [];
const keep = [];
d.examples.forEach((e, i) => {
  if (e.filter === null) { keep.push(e); console.log(i, e.question, '-> null'); return; }
  const input = {}; for (const q of e.queries) input[q] = recs[q];
  const r = spawnSync('jq', ['-c', e.filter], { input: JSON.stringify(input) });
  const out = r.stdout.toString().trim();
  let ok = r.status === 0;
  if (ok) {
    try {
      const o = JSON.parse(out);
      const want = Object.keys(e.schema.properties).sort().join();
      if (Object.keys(o).sort().join() !== want) ok = false;
      if (Object.values(o).some(v => v === null)) ok = false;
    } catch (x) { ok = false; }
  }
  console.log(i, e.question, '->', out, ok ? '' : '  !!!! ' + r.stderr.toString());
  if (ok) keep.push(e); else bad.push(i);
});
console.log('kept', keep.length, 'dropped', bad.length);
