const fs=require("fs");const [pairsPath,probsPath,name]=process.argv.slice(2);
const pairs=JSON.parse(fs.readFileSync(pairsPath,"utf8"));const p=fs.readFileSync(probsPath,"utf8").split("\n").filter(Boolean).map(Number);
const rel=[...new Set(pairs.map(x=>x.relation))];
const acc=(t)=>pairs.filter((x,i)=>x.label!=="maybe"&&(x.label==="yes")===(p[i]>=t)).length;
let best={r:-1};for(let t=0.02;t<1;t+=0.02){const r=acc(t);if(r>best.r)best={r,t};}
const n=pairs.filter(x=>x.label!=="maybe").length;
for(const t of [0.5,best.t]) console.log(`${name} llindar ${t.toFixed(2)}: encerta ${acc(t)}/${n} (${(100*acc(t)/n).toFixed(1)}%) — diu que sí: ${rel.map(r=>{const of=pairs.map((x,i)=>[x,i]).filter(([x])=>x.relation===r);return `${r} ${of.filter(([,i])=>p[i]>=t).length}/${of.length}`}).join(", ")}`);
