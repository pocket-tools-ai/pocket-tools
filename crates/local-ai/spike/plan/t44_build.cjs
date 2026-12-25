const {execFileSync}=require('child_process'),fs=require('fs');
const data=require('./t44_data.cjs');
const all=[1,2,3,4,5,6].map(i=>require(`./t44_ex${i}.cjs`));
const recs={};data.tools.forEach(t=>t.queries.forEach(q=>recs[q.name]=q.records));
const DEF='def ascii_downcase: explode | map(if (. >= 65 and . <= 90) or (. >= 192 and . <= 222 and . != 215) then . + 32 else . end) | implode; ';
const tp={string:v=>typeof v==='string',number:v=>typeof v==='number',integer:Number.isInteger,boolean:v=>typeof v==='boolean',strings:v=>Array.isArray(v)&&v.every(x=>typeof x==='string'),date:v=>typeof v==='string'&&/^\d{4}-\d\d-\d\d$/.test(v)};
const ty={string:{type:'string'},number:{type:'number'},integer:{type:'integer'},boolean:{type:'boolean'},strings:{type:'array',items:{type:'string'}},date:{type:'string',description:'AAAA-MM-DD'}};
const examples=[],log=[];let dropped=0;
all.forEach((arr,ti)=>arr.forEach(([q,sc,qs,f])=>{
  const schema={type:'object',properties:Object.fromEntries(Object.entries(sc).map(([k,v])=>[k,ty[v]])),required:Object.keys(sc)};
  const ex={question:q,schema,queries:qs,filter:f};
  if(f!==null){
    const input=Object.fromEntries(qs.map(n=>[n,recs[n]]));
    let out;
    try{out=JSON.parse(execFileSync('jq',['-c',DEF+f],{input:JSON.stringify(input),encoding:'utf8',stdio:['pipe','pipe','pipe']}));}
    catch(e){dropped++;log.push(`FAIL ${ti+1} ${q} ${e.stderr}`);return;}
    const ks=Object.keys(sc);
    const ok=out&&typeof out==='object'&&!Array.isArray(out)&&Object.keys(out).sort().join()===ks.slice().sort().join()&&ks.every(k=>out[k]!==null&&tp[sc[k]](out[k]));
    if(!ok){dropped++;log.push(`BAD ${ti+1} ${q} ${JSON.stringify(out)}`);return;}
    log.push(`${ti+1} | ${q} | ${JSON.stringify(out)}`);
  } else log.push(`${ti+1} | ${q} | null`);
  examples.push(ex);
}));
fs.writeFileSync('t44.json',JSON.stringify({date:data.date,tools:data.tools,examples},null,1));
fs.writeFileSync('t44_check.log',log.join('\n'));
console.log('kept',examples.length,'dropped',dropped);
