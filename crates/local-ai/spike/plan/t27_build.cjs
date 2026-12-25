const fs=require('fs'),cp=require('child_process');
const DATE="2026-09-30";
// helpers
const E=(f,v)=>`(.${f} | ascii_downcase) == "${v}"`;
const C=(f,v)=>`.${f} | ascii_downcase | contains("${v}")`;
const NOT=f=>`.${f} | not`;
const AN=(f,v)=>`any(.${f}[]; ascii_downcase == "${v}")`;
const BT=(a,b,f="data")=>[`.${f} >= "${a}"`,`.${f} <= "${b}"`];
const D=(v,f="data")=>`.${f} == "${v}"`;
const wrap=cs=>cs.length==1?cs[0]:cs.map(c=>(c.startsWith("(")||!c.includes("|"))?c:`(${c})`).join(" and ");
const sel=(q,cs)=>cs.length?`.${q}[] | select(${wrap(cs)})`:`.${q}[]`;
const arr=(q,cs,f)=>`[${sel(q,cs)}${f?` | .${f}`:""}]`;
const FIRST=(q,cs)=>`first(${sel(q,cs)})`;
const O=o=>"{"+Object.entries(o).map(([k,v])=>`${k}: ${v}`).join(", ")+"}";
const FO=(q,cs,o)=>`${FIRST(q,cs)} | ${O(o)}`;
const LIST=(q,cs,f)=>O({__:0}).replace("__: 0","") ;
const CNT=(q,cs)=>cs.length?`([${sel(q,cs)}] | length)`:`(.${q} | length)`;
const SUM=(q,cs,f)=>`(([${sel(q,cs)} | .${f}] | add) // 0)`;
const AVG=(q,cs,f)=>`([${sel(q,cs)} | .${f}] | add / length)`;
const LST=(q,cs,f)=>`[${sel(q,cs)} | .${f}]`;
const UNQ=(q,cs,f)=>`([${sel(q,cs)} | .${f}] | unique)`;
const MAXB=(q,cs,f,o)=>`[${sel(q,cs)}] | max_by(.${f}) | ${O(o)}`;
const MINB=(q,cs,f,o)=>`[${sel(q,cs)}] | min_by(.${f}) | ${O(o)}`;
const TYPES={s:{type:"string"},n:{type:"number"},i:{type:"integer"},b:{type:"boolean"},l:{type:"array",items:{type:"string"}},d:{type:"string",description:"AAAA-MM-DD"}};
const schema=p=>({type:"object",properties:Object.fromEntries(Object.entries(p).map(([k,v])=>[k,TYPES[v]])),required:Object.keys(p)});
const examples=[];
const ex=(question,props,queries,filter)=>examples.push({question,schema:schema(props),queries,filter});
const un=(question,props)=>examples.push({question,schema:schema(props),queries:[],filter:null});
const rec=(keys,rows)=>rows.map(r=>Object.fromEntries(keys.map((k,i)=>[k,r[i]])));
const byDate=rs=>rs.map((r,i)=>[r,i]).sort((a,b)=>a[0].data<b[0].data?-1:a[0].data>b[0].data?1:a[1]-b[1]).map(x=>x[0]);

// ---------- DATA
const sembres=byDate(rec(["cultiu","parcella","data","qui","fet","fileres"],[
["Pastanaga","Bancal nord","2026-09-12","Marta",true,4],
["Enciam","Bancal sud","2026-09-26","Jordi",true,6],
["Espinacs","Bancal nord","2026-09-29","Marta",true,3],
["Raves","Marge","2026-09-27","Laia",true,2],
["Faves","Bancal sud","2026-10-03","Jordi",false,5],
["Alls","Bancal nord","2026-10-14","Marta",false,8],
["Cebes","Bancal sud","2026-10-20","Pere",false,6],
["Bledes","Marge","2026-10-02","Laia",false,2],
["Pèsols","Bancal sud","2026-10-08","Pere",false,4],
["Bròquil","Bancal nord","2026-08-28","Laia",true,3],
["Rúcula","Marge","2026-09-22","Jordi",true,1]]));
const aport=byDate(rec(["data","qui","material","quilos"],[
["2026-08-26","Núria","Pela de fruita",3],["2026-09-03","Ramon","Fulles seques",6],["2026-09-10","Núria","Marro de cafè",2],
["2026-09-17","Cinta","Herba tallada",8],["2026-09-22","Ramon","Restes d'hort",5],["2026-09-26","Cinta","Pela de fruita",4],
["2026-09-29","Núria","Closques d'ou",1],["2026-09-30","Ramon","Fulles seques",7],["2026-09-28","Cinta","Marro de cafè",2],
["2026-09-12","Ramon","Herba tallada",9]]));
const torns=byDate(rec(["data","qui","feina","fet"],[
["2026-09-05","Ramon","Remoure el munt",true],["2026-09-19","Núria","Remoure el munt",true],["2026-09-28","Cinta","Regar el munt",true],
["2026-10-03","Ramon","Remoure el munt",false],["2026-10-07","Cinta","Cribar el compost",false],["2026-10-17","Núria","Remoure el munt",false],
["2026-10-24","Ramon","Buidar el compostador",false]]));
const lect=byDate(rec(["data","hora","zona","temperatura","humitat","ventilat"],[
["2026-09-24","08:00","Nord",16,78,false],["2026-09-25","14:00","Sud",31,55,true],["2026-09-26","08:00","Sud",17,80,false],
["2026-09-27","14:00","Nord",29,58,true],["2026-09-28","08:00","Nord",15,82,false],["2026-09-29","14:00","Sud",33,50,true],
["2026-09-29","08:00","Porta",14,85,false],["2026-09-30","08:00","Sud",18,77,false],["2026-09-18","14:00","Nord",30,60,true],
["2026-09-20","08:00","Porta",13,88,false],["2026-09-30","14:00","Nord",28,56,true]]));
const tasq=byDate(rec(["data","qui","tasca","feta"],[
["2026-09-22","Anna","Obrir les finestres",true],["2026-09-30","Biel","Posar el tapís tèrmic",false],["2026-10-02","Anna","Treure les tomaqueres",false],
["2026-10-04","Biel","Netejar els vidres",false],["2026-10-12","Pau","Muntar les safates",false],["2026-09-15","Pau","Reparar la porta",true]]));
const nivells=byDate(rec(["data","diposit","litres","qui_ho_mesura"],[
["2026-09-01","Gran",4200,"Mònica"],["2026-09-08","Gran",3900,"Mònica"],["2026-09-15","Petit",800,"Joan"],["2026-09-20","Gran",3100,"Mònica"],
["2026-09-24","Petit",650,"Joan"],["2026-09-26","Gran",2800,"Mònica"],["2026-09-29","Gran",2500,"Joan"],["2026-09-30","Petit",400,"Mònica"],
["2026-09-12","Cisterna",1500,"Joan"],["2026-09-28","Cisterna",1200,"Mònica"]]));
const regs=byDate(rec(["data","hort","litres","qui_rega","fet"],[
["2026-09-18","Hort de baix",250,"Joan",true],["2026-09-22","Hort de dalt",120,"Joan",true],["2026-09-25","Hort de baix",200,"Mònica",true],
["2026-09-27","Hort de dalt",150,"Mònica",true],["2026-09-29","Hort de baix",180,"Joan",true],["2026-10-01","Hort de dalt",100,"Joan",false],
["2026-10-03","Hort de baix",200,"Mònica",false],["2026-10-07","Hort de dalt",120,"Mònica",false]]));
const poda=byDate(rec(["arbre","data","qui","tipus","fet","amb"],[
["Figuera","2026-08-28","Eudald","Aclarida",true,["Joana"]],["Presseguer","2026-09-03","Joana","Estiu",true,["Eudald","Marc"]],
["Pomera","2026-09-10","Marc","Neteja",true,["Joana"]],["Cirerer","2026-09-16","Joana","Estiu",true,["Marc"]],
["Perera","2026-09-25","Eudald","Neteja",true,["Joana","Marc"]],["Codonyer","2026-10-01","Marc","Neteja",false,["Eudald"]],
["Ametller","2026-10-04","Joana","Formació",false,["Eudald"]],["Prunera","2026-10-10","Eudald","Formació",false,["Marc","Joana"]],
["Nesprer","2026-10-21","Marc","Aclarida",false,["Joana"]],["Albercoquer","2026-11-05","Joana","Hivern",false,["Eudald","Marc"]]]));
const arbres=rec(["arbre","hort","anys","collita_quilos"],[
["Pomera","Finca del Pla",12,40],["Perera","Finca del Pla",9,25],["Presseguer","Hort vell",6,18],["Cirerer","Hort vell",15,30],
["Figuera","Hort vell",20,22],["Codonyer","Finca del Pla",7,10],["Ametller","Finca del Pla",25,12],["Albercoquer","Hort vell",4,6]]);
const insp=byDate(rec(["rusc","data","qui","reina_vista","quilos_mel","estat"],[
["Rusc 1","2026-08-26","Berta",true,15,"Fort"],["Rusc 1","2026-09-02","Oriol",true,12,"Fort"],["Rusc 2","2026-09-02","Oriol",true,8,"Mitjà"],
["Rusc 3","2026-09-09","Berta",false,3,"Fluix"],["Rusc 4","2026-09-09","Berta",true,10,"Fort"],["Rusc 1","2026-09-16","Quim",true,6,"Fort"],
["Rusc 2","2026-09-23","Oriol",true,5,"Mitjà"],["Rusc 3","2026-09-28","Berta",true,2,"Fluix"],["Rusc 4","2026-09-29","Oriol",true,4,"Fort"],
["Rusc 2","2026-09-30","Quim",false,1,"Mitjà"]]));
const trac=byDate(rec(["data","rusc","tractament","fet"],[
["2026-09-01","Rusc 3","Tira contra la varroa",true],["2026-09-15","Rusc 2","Tira contra la varroa",true],["2026-10-02","Rusc 1","Sucre líquid",false],
["2026-10-03","Rusc 3","Sucre líquid",false],["2026-10-09","Rusc 4","Sucre líquid",false],["2026-10-20","Rusc 2","Retirar les tires",false]]));

const Q={
sembres:{d:"Torna les sembres de l'hort: de cada una el cultiu, la parcel·la, el dia de sembra, qui la fa, si ja està feta i quantes fileres porta.",r:sembres},
aportacions_compost:{d:"Torna cada cop que algú ha portat restes al compostador: el dia, qui, el material i el pes en quilos.",r:aport},
torns_compost:{d:"Torna les feines del compostador, fetes i per fer: el dia, qui les fa, la feina i si ja està feta.",r:torns},
lectures_hivernacle:{d:"Torna les lectures de l'hivernacle: el dia, l'hora, la zona, la temperatura en graus, la humitat en percentatge i si s'ha ventilat.",r:lect},
tasques_hivernacle:{d:"Torna les tasques de l'hivernacle: el dia, qui les fa, què cal fer i si ja està feta.",r:tasq},
nivells_diposits:{d:"Torna les mesures dels dipòsits d'aigua de pluja: el dia, quin dipòsit, els litres que hi havia i qui l'ha mesurat.",r:nivells},
regs_hort:{d:"Torna els regs dels hortos, fets i previstos: el dia, l'hort, els litres d'aigua, qui rega i si ja s'ha fet.",r:regs},
feines_poda:{d:"Torna les podes dels arbres fruiters: l'arbre, el dia, qui la fa, el tipus de poda, si ja està feta i la gent que ajuda.",r:poda},
arbres_hort:{d:"Torna els arbres fruiters: el nom, l'hort on són, els anys que tenen i els quilos de fruita de l'última collita.",r:arbres},
inspeccions_ruscs:{d:"Torna les revisions dels ruscs: quin rusc, el dia, qui l'ha revisat, si s'ha vist la reina, els quilos de mel i com estava el rusc.",r:insp},
tractaments_ruscs:{d:"Torna els tractaments dels ruscs, fets i previstos: el dia, el rusc, el tractament i si ja s'ha fet.",r:trac}};
const tools=[
{name:"Calendari de sembra",queries:["sembres"]},{name:"Compostador del barri",queries:["aportacions_compost","torns_compost"]},
{name:"Hivernacle",queries:["lectures_hivernacle","tasques_hivernacle"]},{name:"Aigua de pluja",queries:["nivells_diposits","regs_hort"]},
{name:"Poda dels fruiters",queries:["feines_poda","arbres_hort"]},{name:"Ruscs",queries:["inspeccions_ruscs","tractaments_ruscs"]}]
.map(t=>({name:t.name,queries:t.queries.map(n=>({name:n,description:Q[n].d,records:Q[n].r}))}));

// ---------- TOOL 1
{const S="sembres";
ex("Qui s'encarrega dels alls?",{persona:"s"},[S],FO(S,[E("cultiu","alls")],{persona:".qui"}));
ex("Parcel·la de les faves",{lloc:"s"},[S],FO(S,[E("cultiu","faves")],{lloc:".parcella"}));
ex("Quan sembrem les cebes?",{data:"d"},[S],FO(S,[E("cultiu","cebes")],{data:".data"}));
ex("Quantes files de pastanagues hi ha?",{fileres:"i"},[S],FO(S,[E("cultiu","pastanaga")],{fileres:".fileres"}));
ex("Ja hem sembrat els espinacs?",{sembrat:"b"},[S],FO(S,[E("cultiu","espinacs")],{sembrat:".fet"}));
ex("Data de sembra de les bledes",{data:"d"},[S],FO(S,[E("cultiu","bledes")],{data:".data"}));
ex("Qui va plantar el bròquil?",{persona:"s"},[S],FO(S,[E("cultiu","bròquil")],{persona:".qui"}));
ex("Nombre de sembres apuntades",{total:"i"},[S],O({total:CNT(S,[])}));
ex("Quantes coses ens queden per sembrar?",{total:"i"},[S],O({total:CNT(S,[NOT("fet")])}));
ex("Quantes sembres porta la Marta?",{total:"i"},[S],O({total:CNT(S,[E("qui","marta")])}));
ex("Nombre de sembres al marge",{total:"i"},[S],O({total:CNT(S,[E("parcella","marge")])}));
ex("Total de files que falten per sembrar",{fileres:"i"},[S],O({fileres:SUM(S,[NOT("fet")],"fileres")}));
ex("Quantes files ha sembrat en Jordi?",{fileres:"i"},[S],O({fileres:SUM(S,[E("qui","jordi"),".fet"],"fileres")}));
ex("Mitjana de files per sembra",{mitjana:"n"},[S],O({mitjana:AVG(S,[],"fileres")}));
ex("Quantes files té en total el bancal nord?",{fileres:"i"},[S],O({fileres:SUM(S,[E("parcella","bancal nord")],"fileres")}));
ex("Llista de cultius del bancal sud",{cultius:"l"},[S],O({cultius:LST(S,[E("parcella","bancal sud")],"cultiu")}));
ex("Què li queda per sembrar a la Laia?",{cultius:"l"},[S],O({cultius:LST(S,[E("qui","laia"),NOT("fet")],"cultiu")}));
ex("Quins cultius ja estan sembrats?",{cultius:"l"},[S],O({cultius:LST(S,[".fet"],"cultiu")}));
ex("Cultius amb més de 4 files",{cultius:"l"},[S],O({cultius:LST(S,[".fileres > 4"],"cultiu")}));
ex("Quina sembra té més files?",{cultiu:"s",fileres:"i"},[S],`.${S} | max_by(.fileres) | ${O({cultiu:".cultiu",fileres:".fileres"})}`);
ex("Quin va ser l'últim que vam sembrar?",{cultiu:"s"},[S],MAXB(S,[`.data <= "${DATE}"`],"data",{cultiu:".cultiu"}));
ex("Què hem de sembrar després?",{cultiu:"s",data:"d"},[S],MINB(S,[`.data >= "${DATE}"`],"data",{cultiu:".cultiu",data:".data"}));
ex("Què vam sembrar ahir?",{cultiu:"s"},[S],FO(S,[D("2026-09-29")],{cultiu:".cultiu"}));
ex("Cultius per sembrar aquesta setmana",{cultius:"l"},[S],O({cultius:LST(S,BT("2026-09-28","2026-10-04"),"cultiu")}));
ex("Quantes files vam sembrar la setmana passada?",{fileres:"i"},[S],O({fileres:SUM(S,BT("2026-09-21","2026-09-27"),"fileres")}));
ex("Quantes sembres hem fet aquest mes?",{total:"i"},[S],O({total:CNT(S,BT("2026-09-01","2026-09-30"))}));
ex("Qui sembra la rúcula i a quin bancal?",{persona:"s",lloc:"s"},[S],FO(S,[E("cultiu","rúcula")],{persona:".qui",lloc:".parcella"}));
ex("Quantes sembres queden i quantes files sumen?",{pendents:"i",fileres:"i"},[S],O({pendents:CNT(S,[NOT("fet")]),fileres:SUM(S,[NOT("fet")],"fileres")}));
ex("Qui sembra les faves i quants quilos de compost ha portat la Núria?",{persona:"s",quilos:"n"},[S,"aportacions_compost"],O({persona:`(${FIRST(S,[E("cultiu","faves")])} | .qui)`,quilos:SUM("aportacions_compost",[E("qui","núria")],"quilos")}));
un("Quin temps farà demà?",{temps:"s"});}

// ---------- TOOL 2
{const A="aportacions_compost",T="torns_compost";
ex("Qui va portar les closques d'ou?",{persona:"s"},[A],FO(A,[C("material","closques")],{persona:".qui"}));
ex("Quant pesava l'herba que va portar la Cinta?",{quilos:"n"},[A],FO(A,[C("material","herba"),E("qui","cinta")],{quilos:".quilos"}));
ex("Quin dia vam portar les restes d'hort?",{data:"d"},[A],FO(A,[C("material","restes")],{data:".data"}));
ex("Data per cribar el compost",{data:"d"},[T],FO(T,[C("feina","cribar")],{data:".data"}));
ex("Qui ha de buidar el compostador?",{persona:"s"},[T],FO(T,[C("feina","buidar")],{persona:".qui"}));
ex("Qui va regar el munt?",{persona:"s"},[T],FO(T,[C("feina","regar")],{persona:".qui"}));
ex("Què va portar la Cinta el 17?",{material:"s"},[A],FO(A,[E("qui","cinta"),D("2026-09-17")],{material:".material"}));
ex("Nombre total d'aportacions",{total:"i"},[A],O({total:CNT(A,[])}));
ex("Quantes vegades ha vingut en Ramon?",{total:"i"},[A],O({total:CNT(A,[E("qui","ramon")])}));
ex("Nombre de torns sense fer",{total:"i"},[T],O({total:CNT(T,[NOT("fet")])}));
ex("Quantes vegades s'ha remogut el munt?",{total:"i"},[T],O({total:CNT(T,[C("feina","remoure"),".fet"])}));
ex("Quants kg ha portat la Núria en total?",{quilos:"n"},[A],O({quilos:SUM(A,[E("qui","núria")],"quilos")}));
ex("Pes total aportat",{quilos:"n"},[A],O({quilos:SUM(A,[],"quilos")}));
ex("Pes mitjà per aportació",{mitjana:"n"},[A],O({mitjana:AVG(A,[],"quilos")}));
ex("Quant pesen entre tots les fulles seques?",{quilos:"n"},[A],O({quilos:SUM(A,[C("material","fulles seques")],"quilos")}));
ex("Què ha portat la Cinta?",{materials:"l"},[A],O({materials:LST(A,[E("qui","cinta")],"material")}));
ex("Dies pendents per remoure el munt",{dies:"l"},[T],O({dies:LST(T,[NOT("fet"),C("feina","remoure")],"data")}));
ex("Qui ha portat més de 5 kg d'un cop?",{persones:"l"},[A],O({persones:UNQ(A,[".quilos > 5"],"qui")}));
ex("Materials de menys de 3 kg",{materials:"l"},[A],O({materials:UNQ(A,[".quilos < 3"],"material")}));
ex("Quina és l'aportació més pesada?",{persona:"s",quilos:"n"},[A],`.${A} | max_by(.quilos) | ${O({persona:".qui",quilos:".quilos"})}`);
ex("Qui va ser l'últim a portar res?",{persona:"s"},[A],MAXB(A,[`.data <= "${DATE}"`],"data",{persona:".qui"}));
ex("Quin és el pròxim torn?",{feina:"s",data:"d"},[T],MINB(T,[`.data >= "${DATE}"`],"data",{feina:".feina",data:".data"}));
ex("Què han portat avui?",{materials:"l"},[A],O({materials:LST(A,[D(DATE)],"material")}));
ex("Pes aportat aquesta setmana",{quilos:"n"},[A],O({quilos:SUM(A,BT("2026-09-28","2026-10-04"),"quilos")}));
ex("Qui ha portat coses els últims 7 dies?",{persones:"l"},[A],O({persones:UNQ(A,BT("2026-09-24",DATE),"qui")}));
ex("Feines de compost per la setmana que ve",{feines:"l"},[T],O({feines:LST(T,BT("2026-10-05","2026-10-11"),"feina")}));
ex("Quants kg ha portat en Ramon i quantes vegades?",{quilos:"n",vegades:"i"},[A],O({quilos:SUM(A,[E("qui","ramon")],"quilos"),vegades:CNT(A,[E("qui","ramon")])}));
ex("Quants torns queden i quin és el primer?",{pendents:"i",primer_dia:"d"},[T],O({pendents:CNT(T,[NOT("fet")]),primer_dia:`([${sel(T,[NOT("fet")])}] | min_by(.data) | .data)`}));
ex("Quin pes hem portat al compost aquest mes i quina és la temperatura més alta de l'hivernacle?",{quilos:"n",temperatura_maxima:"n"},[A,"lectures_hivernacle"],O({quilos:SUM(A,BT("2026-09-01","2026-09-30"),"quilos"),temperatura_maxima:`(.lectures_hivernacle | max_by(.temperatura) | .temperatura)`}));
un("Quants cucs hi ha al compostador?",{cucs:"i"});}

// ---------- TOOL 3
{const L="lectures_hivernacle",K="tasques_hivernacle";
ex("Quina temperatura feia el 26?",{temperatura:"n"},[L],FO(L,[D("2026-09-26")],{temperatura:".temperatura"}));
ex("Quanta humitat hi havia el 25?",{humitat:"n"},[L],FO(L,[D("2026-09-25")],{humitat:".humitat"}));
ex("El dia 27 es va ventilar?",{ventilat:"b"},[L],FO(L,[D("2026-09-27")],{ventilat:".ventilat"}));
ex("A quina zona hi havia 33 graus?",{zona:"s"},[L],FO(L,[".temperatura == 33"],{zona:".zona"}));
ex("Qui ha de netejar els vidres?",{persona:"s"},[K],FO(K,[C("tasca","vidres")],{persona:".qui"}));
ex("Data per treure les tomaqueres",{data:"d"},[K],FO(K,[C("tasca","tomaqueres")],{data:".data"}));
ex("Ja hem posat el tapís tèrmic?",{fet:"b"},[K],FO(K,[C("tasca","tapís")],{fet:".feta"}));
ex("Nombre de lectures registrades",{total:"i"},[L],O({total:CNT(L,[])}));
ex("Quantes vegades ha passat dels 30 graus?",{total:"i"},[L],O({total:CNT(L,[".temperatura > 30"])}));
ex("Quantes tasques ens falten?",{total:"i"},[K],O({total:CNT(K,[NOT("feta")])}));
ex("Nombre de lectures a la zona nord",{total:"i"},[L],O({total:CNT(L,[E("zona","nord")])}));
ex("Temperatura mitjana de la zona sud",{mitjana:"n"},[L],O({mitjana:AVG(L,[E("zona","sud")],"temperatura")}));
ex("Quina humitat hi ha de mitjana quan es ventila?",{mitjana:"n"},[L],O({mitjana:AVG(L,[".ventilat"],"humitat")}));
ex("Temperatura mitjana de les lectures de les 8 del matí",{mitjana:"n"},[L],O({mitjana:AVG(L,[D("08:00","hora")],"temperatura")}));
ex("Quina humitat té de mitjana la zona nord?",{mitjana:"n"},[L],O({mitjana:AVG(L,[E("zona","nord")],"humitat")}));
ex("Zones que han arribat als 29 graus o més",{zones:"l"},[L],O({zones:UNQ(L,[".temperatura >= 29"],"zona")}));
ex("Què queda per fer a l'hivernacle?",{tasques:"l"},[K],O({tasques:LST(K,[NOT("feta")],"tasca")}));
ex("Quins dies es va ventilar?",{dies:"l"},[L],O({dies:LST(L,[".ventilat"],"data")}));
ex("Quines tasques té en Biel?",{tasques:"l"},[K],O({tasques:LST(K,[E("qui","biel")],"tasca")}));
ex("Quin va ser el dia més calorós?",{data:"d",temperatura:"n"},[L],`.${L} | max_by(.temperatura) | ${O({data:".data",temperatura:".temperatura"})}`);
ex("Quan va fer més fred?",{data:"d",temperatura:"n"},[L],`.${L} | min_by(.temperatura) | ${O({data:".data",temperatura:".temperatura"})}`);
ex("Pròxima tasca de l'hivernacle",{tasca:"s",qui:"s"},[K],MINB(K,[`.data >= "${DATE}"`],"data",{tasca:".tasca",qui:".qui"}));
ex("Quina és la temperatura més alta d'ahir?",{temperatura_maxima:"n"},[L],MAXB(L,[D("2026-09-29")],"temperatura",{temperatura_maxima:".temperatura"}));
ex("Nombre de lectures de la setmana passada",{total:"i"},[L],O({total:CNT(L,BT("2026-09-21","2026-09-27"))}));
ex("Què hem de fer aquesta setmana a l'hivernacle?",{tasques:"l"},[K],O({tasques:LST(K,[...BT("2026-09-28","2026-10-04"),NOT("feta")],"tasca")}));
ex("Humitat mitjana dels últims 7 dies",{mitjana:"n"},[L],O({mitjana:AVG(L,BT("2026-09-24",DATE),"humitat")}));
ex("Quina és la temperatura més alta i la més baixa?",{maxima:"n",minima:"n"},[L],O({maxima:`(.${L} | max_by(.temperatura) | .temperatura)`,minima:`(.${L} | min_by(.temperatura) | .temperatura)`}));
ex("Quantes tasques hem fet i quantes en queden?",{fetes:"i",pendents:"i"},[K],O({fetes:CNT(K,[".feta"]),pendents:CNT(K,[NOT("feta")])}));
ex("Quina temperatura feia a l'hivernacle el 26 i quants litres hi havia al dipòsit gran aquell dia?",{temperatura:"n",litres:"n"},[L,"nivells_diposits"],O({temperatura:`(${FIRST(L,[D("2026-09-26")])} | .temperatura)`,litres:`(${FIRST("nivells_diposits",[D("2026-09-26"),E("diposit","gran")])} | .litres)`}));
un("Quants tomàquets hem collit?",{tomaquets:"i"});}

// ---------- TOOL 4
{const N="nivells_diposits",R="regs_hort";
ex("Quants litres tenia el dipòsit petit el 24?",{litres:"n"},[N],FO(N,[E("diposit","petit"),D("2026-09-24")],{litres:".litres"}));
ex("Qui va mirar la cisterna el 12?",{persona:"s"},[N],FO(N,[E("diposit","cisterna"),D("2026-09-12")],{persona:".qui_ho_mesura"}));
ex("Com estava el dipòsit gran el 8?",{litres:"n"},[N],FO(N,[E("diposit","gran"),D("2026-09-08")],{litres:".litres"}));
ex("Quanta aigua es va gastar al reg del 25?",{litres:"n"},[R],FO(R,[D("2026-09-25")],{litres:".litres"}));
ex("Qui rega l'hort de baix el 3 d'octubre?",{persona:"s"},[R],FO(R,[E("hort","hort de baix"),D("2026-10-03")],{persona:".qui_rega"}));
ex("Ja s'ha fet el reg del 7 d'octubre?",{fet:"b"},[R],FO(R,[D("2026-10-07")],{fet:".fet"}));
ex("On va regar en Joan el 18?",{hort:"s"},[R],FO(R,[E("qui_rega","joan"),D("2026-09-18")],{hort:".hort"}));
ex("Nombre de mesures de dipòsit",{total:"i"},[N],O({total:CNT(N,[])}));
ex("Quantes vegades ha mesurat en Joan els dipòsits?",{total:"i"},[N],O({total:CNT(N,[E("qui_ho_mesura","joan")])}));
ex("Nombre de regs per fer",{total:"i"},[R],O({total:CNT(R,[NOT("fet")])}));
ex("Quantes vegades s'ha mirat el dipòsit gran?",{total:"i"},[N],O({total:CNT(N,[E("diposit","gran")])}));
ex("Total de litres regats fins ara",{litres:"n"},[R],O({litres:SUM(R,[".fet"],"litres")}));
ex("Quanta aigua falta per regar?",{litres:"n"},[R],O({litres:SUM(R,[NOT("fet")],"litres")}));
ex("Mitjana de litres del dipòsit gran",{mitjana:"n"},[N],O({mitjana:AVG(N,[E("diposit","gran")],"litres")}));
ex("Quanta aigua ha posat la Mònica als hortos?",{litres:"n"},[R],O({litres:SUM(R,[E("qui_rega","mònica"),".fet"],"litres")}));
ex("Quins hortos s'han regat?",{hortos:"l"},[R],O({hortos:UNQ(R,[".fet"],"hort")}));
ex("Dies en què el dipòsit petit va baixar de 700 litres",{dies:"l"},[N],O({dies:LST(N,[E("diposit","petit"),".litres < 700"],"data")}));
ex("Qui ha mesurat els dipòsits?",{persones:"l"},[N],O({persones:UNQ(N,[],"qui_ho_mesura")}));
ex("Dies en què s'ha mirat el dipòsit petit",{dies:"l"},[N],O({dies:LST(N,[E("diposit","petit")],"data")}));
ex("Quina és la mesura més baixa de tots els dipòsits?",{diposit:"s",litres:"n"},[N],`.${N} | min_by(.litres) | ${O({diposit:".diposit",litres:".litres"})}`);
ex("Quin va ser l'últim reg fet?",{hort:"s",litres:"n"},[R],MAXB(R,[`.data <= "${DATE}"`],"data",{hort:".hort",litres:".litres"}));
ex("Quan és el pròxim reg?",{data:"d",hort:"s"},[R],MINB(R,[`.data >= "${DATE}"`],"data",{data:".data",hort:".hort"}));
ex("Quants litres hi havia ahir al dipòsit gran?",{litres:"n"},[N],FO(N,[E("diposit","gran"),D("2026-09-29")],{litres:".litres"}));
ex("Litres de reg apuntats aquesta setmana",{litres:"n"},[R],O({litres:SUM(R,BT("2026-09-28","2026-10-04"),"litres")}));
ex("Quins hortos es reguen la setmana que ve?",{hortos:"l"},[R],O({hortos:LST(R,BT("2026-10-05","2026-10-11"),"hort")}));
ex("Quantes mesures vam fer la setmana passada?",{total:"i"},[N],O({total:CNT(N,BT("2026-09-21","2026-09-27"))}));
ex("Quants regs queden i quants litres?",{regs:"i",litres:"n"},[R],O({regs:CNT(R,[NOT("fet")]),litres:SUM(R,[NOT("fet")],"litres")}));
ex("Qui va mesurar el dipòsit gran l'1 de setembre i quant hi havia?",{persona:"s",litres:"n"},[N],FO(N,[E("diposit","gran"),D("2026-09-01")],{persona:".qui_ho_mesura",litres:".litres"}));
ex("Total de litres regats i arbres que hi ha a la Finca del Pla",{litres:"n",arbres:"i"},[R,"arbres_hort"],O({litres:SUM(R,[".fet"],"litres"),arbres:CNT("arbres_hort",[E("hort","finca del pla")])}));
un("Quan plourà?",{dia:"s"});}

// ---------- TOOL 5
{const F="feines_poda",B="arbres_hort";
ex("Qui poda el cirerer?",{persona:"s"},[F],FO(F,[E("arbre","cirerer")],{persona:".qui"}));
ex("Quan podem l'ametller?",{data:"d"},[F],FO(F,[E("arbre","ametller")],{data:".data"}));
ex("Qui ajuda amb la prunera?",{ajudants:"l"},[F],FO(F,[E("arbre","prunera")],{ajudants:".amb"}));
ex("Quants anys té la figuera?",{anys:"i"},[B],FO(B,[E("arbre","figuera")],{anys:".anys"}));
ex("A quin hort és el presseguer?",{hort:"s"},[B],FO(B,[E("arbre","presseguer")],{hort:".hort"}));
ex("Quina collita va donar la pomera?",{quilos:"n"},[B],FO(B,[E("arbre","pomera")],{quilos:".collita_quilos"}));
ex("Ja s'ha podat el codonyer?",{fet:"b"},[F],FO(F,[E("arbre","codonyer")],{fet:".fet"}));
ex("Nombre de feines de poda apuntades",{total:"i"},[F],O({total:CNT(F,[])}));
ex("Quants arbres hi ha a la Finca del Pla?",{total:"i"},[B],O({total:CNT(B,[E("hort","finca del pla")])}));
ex("Quantes podes li queden a l'Eudald?",{total:"i"},[F],O({total:CNT(F,[E("qui","eudald"),NOT("fet")])}));
ex("Arbres de més de 10 anys: quants?",{total:"i"},[B],O({total:CNT(B,[".anys > 10"])}));
ex("Collita total en quilos",{quilos:"n"},[B],O({quilos:SUM(B,[],"collita_quilos")}));
ex("Edat mitjana dels arbres",{anys:"n"},[B],O({anys:AVG(B,[],"anys")}));
ex("Quants quilos van donar els arbres de l'hort vell?",{quilos:"n"},[B],O({quilos:SUM(B,[E("hort","hort vell")],"collita_quilos")}));
ex("Collita mitjana dels arbres de la Finca del Pla",{quilos:"n"},[B],O({quilos:AVG(B,[E("hort","finca del pla")],"collita_quilos")}));
ex("Quins arbres té l'hort vell?",{arbres:"l"},[B],O({arbres:LST(B,[E("hort","hort vell")],"arbre")}));
ex("Què queda per podar?",{arbres:"l"},[F],O({arbres:LST(F,[NOT("fet")],"arbre")}));
ex("Arbres on ajuda en Marc",{arbres:"l"},[F],O({arbres:LST(F,[AN("amb","marc")],"arbre")}));
ex("Arbres que han donat menys de 15 quilos",{arbres:"l"},[B],O({arbres:LST(B,[".collita_quilos < 15"],"arbre")}));
ex("Quin arbre ha donat més fruita?",{arbre:"s",quilos:"n"},[B],`.${B} | max_by(.collita_quilos) | ${O({arbre:".arbre",quilos:".collita_quilos"})}`);
ex("Quin va ser l'últim arbre que es va podar?",{arbre:"s"},[F],MAXB(F,[`.data <= "${DATE}"`],"data",{arbre:".arbre"}));
ex("Quina és la propera poda?",{arbre:"s",data:"d"},[F],MINB(F,[`.data >= "${DATE}"`],"data",{arbre:".arbre",data:".data"}));
ex("Què es va podar la setmana passada?",{arbres:"l"},[F],O({arbres:LST(F,BT("2026-09-21","2026-09-27"),"arbre")}));
ex("Qui té poda aquesta setmana?",{persones:"l"},[F],O({persones:LST(F,BT("2026-09-28","2026-10-04"),"qui")}));
ex("Podes fetes aquest mes",{total:"i"},[F],O({total:CNT(F,[...BT("2026-09-01","2026-09-30"),".fet"])}));
ex("Quin arbre podem demà?",{arbre:"s"},[F],FO(F,[D("2026-10-01")],{arbre:".arbre"}));
ex("Quants arbres hi ha i quants quilos van donar en total?",{arbres:"i",quilos:"n"},[B],O({arbres:CNT(B,[]),quilos:SUM(B,[],"collita_quilos")}));
ex("Qui poda la prunera i quan?",{persona:"s",data:"d"},[F],FO(F,[E("arbre","prunera")],{persona:".qui",data:".data"}));
ex("Quin arbre podem demà i quin rusc es va revisar ahir?",{arbre:"s",rusc:"s"},[F,"inspeccions_ruscs"],O({arbre:`(${FIRST(F,[D("2026-10-01")])} | .arbre)`,rusc:`(${FIRST("inspeccions_ruscs",[D("2026-09-29")])} | .rusc)`}));
un("Quin adob li va bé a la pomera?",{adob:"s"});}

// ---------- TOOL 6
{const I="inspeccions_ruscs",X="tractaments_ruscs";
ex("Quanta mel va treure el rusc 1 el 16 de setembre?",{quilos:"n"},[I],FO(I,[E("rusc","rusc 1"),D("2026-09-16")],{quilos:".quilos_mel"}));
ex("Vam veure la reina al rusc 3 el dia 9?",{reina_vista:"b"},[I],FO(I,[E("rusc","rusc 3"),D("2026-09-09")],{reina_vista:".reina_vista"}));
ex("Qui va mirar el rusc 2 el 23?",{persona:"s"},[I],FO(I,[E("rusc","rusc 2"),D("2026-09-23")],{persona:".qui"}));
ex("Quan s'ha de posar sucre al rusc 4?",{data:"d"},[X],FO(X,[E("rusc","rusc 4"),C("tractament","sucre")],{data:".data"}));
ex("Què cal fer al rusc 2 el 20 d'octubre?",{tractament:"s"},[X],FO(X,[E("rusc","rusc 2"),D("2026-10-20")],{tractament:".tractament"}));
ex("Mel del rusc 1 el 26 d'agost",{quilos:"n"},[I],FO(I,[E("rusc","rusc 1"),D("2026-08-26")],{quilos:".quilos_mel"}));
ex("Com estava el rusc 2 el 2 de setembre?",{estat:"s"},[I],FO(I,[E("rusc","rusc 2"),D("2026-09-02")],{estat:".estat"}));
ex("Nombre de revisions registrades",{total:"i"},[I],O({total:CNT(I,[])}));
ex("Quantes vegades no s'ha vist la reina?",{total:"i"},[I],O({total:CNT(I,[NOT("reina_vista")])}));
ex("Quantes revisions ha fet l'Oriol?",{total:"i"},[I],O({total:CNT(I,[E("qui","oriol")])}));
ex("Nombre de tractaments per fer",{total:"i"},[X],O({total:CNT(X,[NOT("fet")])}));
ex("Total de mel recollida en quilos",{quilos:"n"},[I],O({quilos:SUM(I,[],"quilos_mel")}));
ex("Quina mel treiem de mitjana per revisió?",{mitjana:"n"},[I],O({mitjana:AVG(I,[],"quilos_mel")}));
ex("Quilos de mel del rusc 1 en total",{quilos:"n"},[I],O({quilos:SUM(I,[E("rusc","rusc 1")],"quilos_mel")}));
ex("Mel de les revisions de la Berta",{quilos:"n"},[I],O({quilos:SUM(I,[E("qui","berta")],"quilos_mel")}));
ex("Ruscs que estan forts",{ruscs:"l"},[I],O({ruscs:UNQ(I,[E("estat","fort")],"rusc")}));
ex("Quins ruscs han de rebre sucre líquid?",{ruscs:"l"},[X],O({ruscs:UNQ(X,[C("tractament","sucre"),NOT("fet")],"rusc")}));
ex("Dies en què no es va veure la reina",{dies:"l"},[I],O({dies:LST(I,[NOT("reina_vista")],"data")}));
ex("Qui ha tret més de 8 kg de mel d'un cop?",{persones:"l"},[I],O({persones:UNQ(I,[".quilos_mel > 8"],"qui")}));
ex("Quin rusc va donar més mel d'un cop?",{rusc:"s",quilos:"n"},[I],`.${I} | max_by(.quilos_mel) | ${O({rusc:".rusc",quilos:".quilos_mel"})}`);
ex("Quina va ser l'última revisió?",{rusc:"s",persona:"s"},[I],MAXB(I,[`.data <= "${DATE}"`],"data",{rusc:".rusc",persona:".qui"}));
ex("Pròxim tractament",{rusc:"s",data:"d"},[X],MINB(X,[`.data >= "${DATE}"`],"data",{rusc:".rusc",data:".data"}));
ex("Quin rusc vam revisar ahir?",{rusc:"s"},[I],FO(I,[D("2026-09-29")],{rusc:".rusc"}));
ex("Mel recollida aquesta setmana",{quilos:"n"},[I],O({quilos:SUM(I,BT("2026-09-28","2026-10-04"),"quilos_mel")}));
ex("Què toca fer als ruscs la setmana que ve?",{tractaments:"l"},[X],O({tractaments:LST(X,BT("2026-10-05","2026-10-11"),"tractament")}));
ex("Quantes revisions hem fet aquest mes?",{total:"i"},[I],O({total:CNT(I,BT("2026-09-01","2026-09-30"))}));
ex("Quants quilos de mel hem tret i en quantes revisions?",{quilos:"n",revisions:"i"},[I],O({quilos:SUM(I,[],"quilos_mel"),revisions:CNT(I,[])}));
ex("Qui va revisar el rusc 3 el 28 i com estava?",{persona:"s",estat:"s"},[I],FO(I,[E("rusc","rusc 3"),D("2026-09-28")],{persona:".qui",estat:".estat"}));
ex("Quants quilos de mel ha donat el rusc 1 i quantes files de faves hi ha?",{mel:"n",fileres:"i"},[I,"sembres"],O({mel:SUM(I,[E("rusc","rusc 1")],"quilos_mel"),fileres:`(${FIRST("sembres",[E("cultiu","faves")])} | .fileres)`}));
un("Quantes abelles hi ha al rusc 2?",{abelles:"i"});}

// ---------- VERIFY
const byName={};tools.forEach(t=>t.queries.forEach(q=>byName[q.name]=q.records));
const ALLOWED=new Set("select and or not ascii_downcase contains length add map sort_by max_by min_by first last unique any all".split(" "));
let kept=[],dropped=0,bad=[];
examples.forEach((e,idx)=>{
  if(e.filter===null){kept.push(e);console.log(idx,e.question,"-> null");return;}
  let err=null,out=null;
  const stripped=e.filter.replace(/"[^"]*"/g,'""').replace(/\.[a-z_]+/g,"").replace(/\b[a-z_]+\s*:/g,"");
  const words=stripped.match(/[a-z_]+/g)||[];
  for(const w of words) if(!ALLOWED.has(w)) err="word "+w;
  if(!err){
    const input={};e.queries.forEach(q=>input[q]=byName[q]);
    const r=cp.spawnSync("jq",["-c",e.filter],{input:JSON.stringify(input),encoding:"utf8"});
    if(r.status!==0||!r.stdout.trim())err="jq "+r.stderr;
    else{try{out=JSON.parse(r.stdout);}catch(x){err="multi";}
      if(out&&r.stdout.trim().split("\n").length>1)err="multiple outputs";
      if(!err){const ks=Object.keys(out).sort().join(),ps=Object.keys(e.schema.properties).sort().join();
        if(ks!==ps)err="keys "+ks;
        for(const [k,v] of Object.entries(out)){const t=e.schema.properties[k];if(v===null)err="null";
          else if(t.type==="string"&&typeof v!=="string")err="type "+k;
          else if(t.type==="number"&&typeof v!=="number")err="type "+k;
          else if(t.type==="integer"&&!Number.isInteger(v))err="type "+k;
          else if(t.type==="boolean"&&typeof v!=="boolean")err="type "+k;
          else if(t.type==="array"&&!Array.isArray(v))err="type "+k;}}}
  }
  if(err){dropped++;bad.push([idx,e.question,err]);}else{kept.push(e);console.log(idx,e.question,"=>",JSON.stringify(out));}
});
console.log("BAD",JSON.stringify(bad));
fs.writeFileSync(__dirname+"/t27.json",JSON.stringify({date:DATE,tools,examples:kept},null,1));
console.log("done",kept.length,"dropped",dropped);
