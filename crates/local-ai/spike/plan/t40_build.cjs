const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2027-01-26';
const rec = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

const Q = {
  assajos_pendents: rec(['data','hora','lloc','peca'], [
    ['2027-01-27','19:30','Sala Gran del Casal','Cançó de bressol'],
    ['2027-01-29','20:00','Església de Sant Pere','Rèquiem de Fauré'],
    ['2027-02-01','19:30','Sala Gran del Casal','El cant dels ocells'],
    ['2027-02-03','21:00','Auditori municipal','Rèquiem de Fauré'],
    ['2027-02-08','19:30','Sala Gran del Casal','Virolai'],
    ['2027-02-10','20:00','Església de Sant Pere','El cant dels ocells'],
    ['2027-02-17','19:30','Auditori municipal','Virolai'],
    ['2027-02-24','20:00','Sala Gran del Casal','Cançó de bressol']]),
  assajos_fets: rec(['data','lloc','peca','assistents','qui_dirigeix'], [
    ['2026-12-17','Sala Gran del Casal','Cançó de bressol',28,'Èlia'],
    ['2026-12-22','Església de Sant Pere','Rèquiem de Fauré',31,'Èlia'],
    ['2027-01-07','Sala Gran del Casal','El cant dels ocells',24,'Òscar'],
    ['2027-01-12','Auditori municipal','Rèquiem de Fauré',30,'Èlia'],
    ['2027-01-14','Sala Gran del Casal','Virolai',22,'Òscar'],
    ['2027-01-19','Església de Sant Pere','El cant dels ocells',27,'Òscar'],
    ['2027-01-21','Sala Gran del Casal','Virolai',26,'Èlia'],
    ['2027-01-23','Auditori municipal','Cançó de bressol',29,'Òscar'],
    ['2027-01-25','Sala Gran del Casal','Rèquiem de Fauré',33,'Èlia']]),
  concerts_programats: rec(['data','nom','lloc','places','preu'], [
    ['2027-01-28',"Concert d'hivern",'Església de Sant Pere',120,8],
    ['2027-01-31','Matinal de Carnaval','Teatre Municipal',200,12],
    ['2027-02-06','Cantata de Carnestoltes','Auditori de Vic',350,15],
    ['2027-02-14',"Cançons d'amor",'Teatre Municipal',200,10],
    ['2027-02-20','Trobada de corals','Pavelló de Manlleu',500,5],
    ['2027-02-27','Nit de Rèquiem','Auditori de Vic',350,15],
    ['2027-03-06','Concert de primavera','Església de Sant Pere',120,8]]),
  concerts_fets: rec(['data','nom','lloc','public','recaptat'], [
    ['2026-12-18','Concert de Nadal','Església de Sant Pere',118,944],
    ['2026-12-26','Cantada de Sant Esteve','Teatre Municipal',190,1520],
    ['2026-12-31',"Concert de cap d'any",'Auditori de Vic',340,4080],
    ['2027-01-05','Cantada de Reis','Pavelló de Manlleu',460,2300],
    ['2027-01-10','Concert solidari','Teatre Municipal',175,1750],
    ['2027-01-14','Cantada de gòspel','Teatre Municipal',180,1440],
    ['2027-01-17',"Havaneres d'hivern",'Església de Sant Pere',110,880],
    ['2027-01-23','Cançons de la terra','Auditori de Vic',310,3720]]),
  partitures_per_aprendre: rec(['titol','compositor','pagines','data_limit'], [
    ['Ave Maria','Biebl',12,'2027-02-05'],
    ['Locus iste','Bruckner',6,'2027-01-29'],
    ["L'emigrant",'Amadeu Vives',8,'2027-02-12'],
    ['El rossinyol','Lluís Millet',5,'2027-01-27'],
    ['Exsultate jubilate','Mozart',20,'2027-03-05'],
    ['Lacrimosa','Mozart',10,'2027-02-26'],
    ['La filadora','Lluís Millet',7,'2027-02-19'],
    ['Cançó de bressol','Eduard Toldrà',4,'2027-01-31']]),
  partitures_apreses: rec(['titol','compositor','data_apresa','estat'], [
    ['Fum, fum, fum','tradicional','2026-12-17','a punt'],
    ['Adeste fideles','tradicional','2026-12-20','a punt'],
    ['El cant dels ocells','tradicional','2026-12-28','a punt'],
    ['Introitus','Fauré','2027-01-04','cal repassar'],
    ['Virolai','Josep Rodoreda','2027-01-11','a punt'],
    ['Libera me','Fauré','2027-01-12','a punt'],
    ['Pie Jesu','Fauré','2027-01-18','cal repassar'],
    ['Sanctus','Fauré','2027-01-23','cal repassar'],
    ['Agnus Dei','Fauré','2027-01-25','a punt']]),
  instruments_prestats: rec(['instrument','qui_el_te','des_de','tornar_abans','valor'], [
    ['Violí','Núria','2026-12-18','2027-02-01',350],
    ['Flauta travessera','Àngel','2026-12-28','2027-01-29',400],
    ['Trompeta','Òscar','2027-01-04','2027-02-04',500],
    ['Guitarra','Úrsula','2027-01-08','2027-01-27',220],
    ['Clarinet','Íngrid','2027-01-12','2027-02-12',450],
    ['Violoncel','Èlia','2027-01-15','2027-03-01',900],
    ['Flabiol','Núria','2027-01-20','2027-02-03',60],
    ['Tible','Àngel','2027-01-22','2027-02-22',380]]),
  instruments_tornats: rec(['instrument','qui_l_ha_tornat','data_tornada','estat','dies_prestat'], [
    ['Violí','Òscar','2026-12-17','bo',30],
    ['Tenora','Àngel','2026-12-23','cal arreglar',14],
    ['Guitarra','Èlia','2027-01-02','bo',21],
    ['Trompeta','Íngrid','2027-01-03','cal arreglar',10],
    ['Clarinet','Núria','2027-01-09','bo',28],
    ['Flabiol','Úrsula','2027-01-19','bo',35],
    ['Tible','Núria','2027-01-21','cal arreglar',12],
    ['Fiscorn','Òscar','2027-01-24','bo',20],
    ['Gralla','Èlia','2027-01-25','bo',7]]),
  quotes_pendents: rec(['qui_deu','euros','concepte','data_limit'], [
    ['Núria',45,'quota trimestral','2027-01-31'],
    ['Àngel',45,'quota trimestral','2027-01-31'],
    ['Òscar',20,'samarreta','2027-01-28'],
    ['Úrsula',60,'excursió','2027-02-10'],
    ['Íngrid',45,'quota trimestral','2027-01-31'],
    ['Marta Puig',20,'samarreta','2027-02-05'],
    ['Jordi Serra',60,'excursió','2027-02-10'],
    ['Pau Vidal',45,'quota trimestral','2027-01-20']]),
  quotes_pagades: rec(['qui_ha_pagat','euros','concepte','data_pagament','forma'], [
    ['Èlia',45,'quota trimestral','2026-12-18','bizum'],
    ['Marc Roca',45,'quota trimestral','2026-12-20','transferència'],
    ['Laia Font',20,'samarreta','2026-12-29','efectiu'],
    ['Èlia',60,'excursió','2027-01-08','bizum'],
    ['Joan Pons',45,'quota trimestral','2027-01-11','transferència'],
    ['Anna Camps',20,'samarreta','2027-01-19','bizum'],
    ['Marc Roca',60,'excursió','2027-01-22','bizum'],
    ['Sílvia Vila',45,'quota trimestral','2027-01-25','efectiu'],
    ['Joan Pons',20,'samarreta','2027-01-26','bizum']]),
  voluntaris_necessaris: rec(['tasca','data','places','lloc'], [
    ['Vendre entrades','2027-01-28',2,'Església de Sant Pere'],
    ["Muntar l'escenari",'2027-01-30',4,'Teatre Municipal'],
    ['Repartir cartells','2027-02-01',2,'Pavelló de Manlleu'],
    ['Fer de guia','2027-02-06',3,'Auditori de Vic'],
    ['Servir el refrigeri','2027-02-06',5,'Auditori de Vic'],
    ["Desmuntar l'escenari",'2027-02-07',4,'Auditori de Vic'],
    ['Vendre entrades','2027-02-20',3,'Pavelló de Manlleu']]),
  voluntaris_apuntats: rec(['qui','tasca','data','confirmat'], [
    ['Marc Roca','Vendre entrades','2027-01-17',true],
    ['Anna Camps','Servir el refrigeri','2027-01-23',true],
    ['Núria','Vendre entrades','2027-01-28',true],
    ['Marta Puig',"Muntar l'escenari",'2027-01-30',true],
    ['Pau Vidal',"Muntar l'escenari",'2027-01-30',false],
    ['Marc Roca','Repartir cartells','2027-02-01',true],
    ['Jordi Serra','Fer de guia','2027-02-06',true],
    ['Laia Font','Servir el refrigeri','2027-02-06',true],
    ['Àngel','Servir el refrigeri','2027-02-06',false],
    ['Anna Camps',"Desmuntar l'escenari",'2027-02-07',false],
    ['Òscar','Vendre entrades','2027-02-20',true]]),
};

const DESC = {
  assajos_pendents: "Els assajos que encara toca fer: de cadascun, la data, l'hora, el lloc i la peça que s'hi treballarà.",
  assajos_fets: "Els assajos que ja s'han fet: de cadascun, la data, el lloc, la peça, quanta gent hi va assistir i qui el va dirigir.",
  concerts_programats: "Els concerts que encara s'han de fer: de cadascun, la data, el nom, el lloc, les places i el preu de l'entrada en euros.",
  concerts_fets: "Els concerts que ja s'han fet: de cadascun, la data, el nom, el lloc, el públic que hi va venir i els euros recaptats.",
  partitures_per_aprendre: "Les partitures que el cor encara ha d'aprendre: de cadascuna, el títol, el compositor, les pàgines i la data límit per saber-la.",
  partitures_apreses: "Les partitures que el cor ja sap: de cadascuna, el títol, el compositor, el dia que es va aprendre i l'estat (a punt o cal repassar).",
  instruments_prestats: "Els instruments que ara estan deixats a algú: de cadascun, quin és, qui el té, des de quin dia, abans de quan s'ha de tornar i el valor en euros.",
  instruments_tornats: "Els instruments que ja s'han tornat: de cadascun, quin és, qui l'ha tornat, el dia, en quin estat i quants dies es va deixar.",
  quotes_pendents: "Els pagaments que encara no s'han fet: de cadascun, qui els deu, els euros, el concepte i la data límit.",
  quotes_pagades: "Els pagaments que ja s'han fet: de cadascun, qui ha pagat, els euros, el concepte, el dia i la forma de pagament.",
  voluntaris_necessaris: "Les tasques que necessiten voluntaris: de cadascuna, què cal fer, el dia, quantes persones fan falta i on.",
  voluntaris_apuntats: "Les persones que s'han apuntat com a voluntàries: de cadascuna, qui és, la tasca, el dia i si ho té confirmat.",
};
const TOOLS = [
  ['Cor', ['assajos_pendents','assajos_fets']],
  ['Concerts', ['concerts_programats','concerts_fets']],
  ['Partitures', ['partitures_per_aprendre','partitures_apreses']],
  ["Préstec d'instruments", ['instruments_prestats','instruments_tornats']],
  ['Quotes', ['quotes_pendents','quotes_pagades']],
  ['Voluntariat', ['voluntaris_necessaris','voluntaris_apuntats']],
];

// helpers
const q = n => '.' + n;
const eq = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `.${f} | ascii_downcase | contains("${v}")`;
const is = (f, v) => `.${f} == "${v}"`;
const rng = (f, a, b) => `.${f} >= "${a}" and .${f} <= "${b}"`;
const first = (Qn, cond, m) => `first(${q(Qn)}[] | select(${cond})) | {${Object.entries(m).map(([k,v])=>k+': '+v).join(', ')}}`;
const cnt = (Qn, cond, key='total') => cond ? `{${key}: ([${q(Qn)}[] | select(${cond})] | length)}` : `{${key}: (${q(Qn)} | length)}`;
const sum = (Qn, cond, f, key) => `{${key}: (([${q(Qn)}[] | ${cond ? 'select('+cond+') | ' : ''}.${f}] | add) // 0)}`;
const avg = (Qn, cond, f, key) => `{${key}: ([${q(Qn)}[] | ${cond ? 'select('+cond+') | ' : ''}.${f}] | add / length)}`;
const lst = (Qn, cond, f, key) => `{${key}: [${q(Qn)}[] | ${cond ? 'select('+cond+') | ' : ''}.${f}]}`;
const any1 = (Qn, cond, key) => `{${key}: ([${q(Qn)}[] | select(${cond})] | length) > 0}`;
const TY = {s:{type:'string'},n:{type:'number'},i:{type:'integer'},b:{type:'boolean'},l:{type:'array',items:{type:'string'}},d:{type:'string',description:'AAAA-MM-DD'}};
const sch = p => ({type:'object',properties:Object.fromEntries(Object.entries(p).map(([k,t])=>[k,TY[t]])),required:Object.keys(p)});
const EX = [];
const ex = (question, props, queries, filter, expected) => EX.push({question, schema: sch(props), queries, filter, expected});
const un = question => EX.push({question, schema: sch({resposta:'s'}), queries: [], filter: null, expected: null});

const AP='assajos_pendents', AF='assajos_fets', CP='concerts_programats', CF='concerts_fets',
 PA='partitures_per_aprendre', PS='partitures_apreses', IP='instruments_prestats', IT='instruments_tornats',
 QP='quotes_pendents', QG='quotes_pagades', VN='voluntaris_necessaris', VA='voluntaris_apuntats';

// ---- Cor
ex("A quina hora és l'assaig del 3 de febrer?", {hora:'s'}, [AP], first(AP, is('data','2027-02-03'), {hora:'.hora'}), {hora:'21:00'});
ex("On assagem divendres que ve?", {lloc:'s'}, [AP], first(AP, is('data','2027-01-29'), {lloc:'.lloc'}), {lloc:'Església de Sant Pere'});
ex("Quina peça vam treballar dissabte passat?", {peca:'s'}, [AF], first(AF, is('data','2027-01-23'), {peca:'.peca'}), {peca:'Cançó de bressol'});
ex("Qui va dirigir l'assaig d'ahir?", {qui:'s'}, [AF], first(AF, is('data','2027-01-25'), {qui:'.qui_dirigeix'}), {qui:'Èlia'});
ex("Quanta gent va venir a l'assaig del 12 de gener?", {assistents:'i'}, [AF], first(AF, is('data','2027-01-12'), {assistents:'.assistents'}), {assistents:30});
ex("Què assagem demà?", {peca:'s'}, [AP], first(AP, is('data','2027-01-27'), {peca:'.peca'}), {peca:'Cançó de bressol'});
ex("On vam assajar el 14 de gener?", {lloc:'s'}, [AF], first(AF, is('data','2027-01-14'), {lloc:'.lloc'}), {lloc:'Sala Gran del Casal'});
ex("A quina hora toca assajar dilluns que ve?", {hora:'s'}, [AP], first(AP, is('data','2027-02-01'), {hora:'.hora'}), {hora:'19:30'});
ex("Quants assajos ens queden?", {total:'i'}, [AP], cnt(AP), {total:8});
ex("Quants assajos hem fet ja?", {total:'i'}, [AF], cnt(AF), {total:9});
ex("Quants assajos tenim a l'Auditori municipal?", {total:'i'}, [AP], cnt(AP, has('lloc','auditori')), {total:2});
ex("Quantes vegades ha portat l'assaig l'Òscar?", {total:'i'}, [AF], cnt(AF, eq('qui_dirigeix','òscar')), {total:4});
ex("Quanta gent ha passat pels assajos en total?", {total:'i'}, [AF], sum(AF, null, 'assistents', 'total'), {total:250});
ex("Quina és la mitjana de gent als assajos que hem fet?", {mitjana:'n'}, [AF], avg(AF, null, 'assistents', 'mitjana'), {mitjana:250/9});
ex("Quanta gent va venir en total als assajos de l'església?", {total:'i'}, [AF], sum(AF, has('lloc','església'), 'assistents', 'total'), {total:58});
ex("Quanta gent venia de mitjana quan dirigia l'Èlia?", {mitjana:'n'}, [AF], avg(AF, eq('qui_dirigeix','èlia'), 'assistents', 'mitjana'), {mitjana:29.6});
ex("Quins dies assagem al Casal?", {dies:'l'}, [AP], lst(AP, has('lloc','casal'), 'data', 'dies'), {dies:['2027-01-27','2027-02-01','2027-02-08','2027-02-24']});
ex("Quines peces hem treballat a l'Auditori?", {peces:'l'}, [AF], lst(AF, has('lloc','auditori'), 'peca', 'peces'), {peces:['Rèquiem de Fauré','Cançó de bressol']});
ex("A quines hores són els assajos de febrer?", {hores:'l'}, [AP], lst(AP, rng('data','2027-02-01','2027-02-28'), 'hora', 'hores'), {hores:['19:30','21:00','19:30','20:00','19:30','20:00']});
ex("Quins assajos tenim aquesta setmana?", {dies:'l'}, [AP], lst(AP, rng('data','2027-01-25','2027-01-31'), 'data', 'dies'), {dies:['2027-01-27','2027-01-29']});
ex("Quin assaig ha tingut més gent?", {data:'d', assistents:'i'}, [AF], `${q(AF)} | max_by(.assistents) | {data: .data, assistents: .assistents}`, {data:'2027-01-25', assistents:33});
ex("Quan i on és el proper assaig?", {data:'d', lloc:'s'}, [AP], `[${q(AP)}[] | select(.data >= "${DATE}")] | min_by(.data) | {data: .data, lloc: .lloc}`, {data:'2027-01-27', lloc:'Sala Gran del Casal'});
ex("Quina peça vam treballar l'última vegada?", {peca:'s'}, [AF], `${q(AF)} | max_by(.data) | {peca: .peca}`, {peca:'Rèquiem de Fauré'});
ex("Quants assajos vam fer la setmana passada?", {total:'i'}, [AF], cnt(AF, rng('data','2027-01-18','2027-01-24')), {total:3});
ex("Quanta gent va venir als assajos dels últims 7 dies?", {total:'i'}, [AF], sum(AF, rng('data','2027-01-19',DATE), 'assistents', 'total'), {total:115});
ex("Quines peces assagem la setmana que ve?", {peces:'l'}, [AP], lst(AP, rng('data','2027-02-01','2027-02-07'), 'peca', 'peces'), {peces:['El cant dels ocells','Rèquiem de Fauré']});
ex("D'aquí a tres dies hi ha assaig?", {hi_ha_assaig:'b'}, [AP], any1(AP, is('data','2027-01-29'), 'hi_ha_assaig'), {hi_ha_assaig:true});
ex("Quants assajos hem fet aquest mes i quanta gent hi ha anat en total?", {assajos:'i', persones:'i'}, [AF],
  `{assajos: ([${q(AF)}[] | select(${rng('data','2027-01-01','2027-01-31')})] | length), persones: (([${q(AF)}[] | select(${rng('data','2027-01-01','2027-01-31')}) | .assistents] | add) // 0)}`, {assajos:7, persones:191});
ex("Quin és el proper assaig i el proper concert?", {assaig:'d', concert:'d'}, [AP, CP],
  `{assaig: ([${q(AP)}[] | select(.data >= "${DATE}")] | min_by(.data) | .data), concert: ([${q(CP)}[] | select(.data >= "${DATE}")] | min_by(.data) | .data)}`, {assaig:'2027-01-27', concert:'2027-01-28'});
un("Qui porta les partitures a l'assaig?");

// ---- Concerts
ex("On és el concert del 14 de febrer?", {lloc:'s'}, [CP], first(CP, is('data','2027-02-14'), {lloc:'.lloc'}), {lloc:'Teatre Municipal'});
ex("Quant costa entrar a la Trobada de corals?", {euros:'n'}, [CP], first(CP, has('nom','trobada'), {euros:'.preu'}), {euros:5});
ex("Quanta gent va venir a la cantada de Reis?", {public:'i'}, [CF], first(CF, has('nom','reis'), {public:'.public'}), {public:460});
ex("Quant vam recaptar al concert de cap d'any?", {euros:'n'}, [CF], first(CF, has('nom',"cap d'any"), {euros:'.recaptat'}), {euros:4080});
ex("Quantes places té el concert del 6 de febrer?", {places:'i'}, [CP], first(CP, is('data','2027-02-06'), {places:'.places'}), {places:350});
ex("Com es diu el concert del 28 de gener?", {nom:'s'}, [CP], first(CP, is('data','2027-01-28'), {nom:'.nom'}), {nom:"Concert d'hivern"});
ex("On vam cantar dissabte passat?", {lloc:'s'}, [CF], first(CF, is('data','2027-01-23'), {lloc:'.lloc'}), {lloc:'Auditori de Vic'});
ex("A quin preu surt l'entrada de la Nit de Rèquiem?", {euros:'n'}, [CP], first(CP, has('nom','rèquiem'), {euros:'.preu'}), {euros:15});
ex("Quants concerts tenim programats?", {total:'i'}, [CP], cnt(CP), {total:7});
ex("Quants concerts hem fet ja?", {total:'i'}, [CF], cnt(CF), {total:8});
ex("Quants concerts farem a Vic?", {total:'i'}, [CP], cnt(CP, has('lloc','vic')), {total:2});
ex("Quants concerts vam fer a l'església?", {total:'i'}, [CF], cnt(CF, has('lloc','església')), {total:2});
ex("Quantes entrades es poden vendre en total als concerts que vénen?", {total:'i'}, [CP], sum(CP, null, 'places', 'total'), {total:1840});
ex("Quants diners hem recaptat amb tots els concerts?", {euros:'n'}, [CF], sum(CF, null, 'recaptat', 'euros'), {euros:16634});
ex("Quin és el preu mitjà de les entrades dels concerts que farem?", {euros:'n'}, [CP], avg(CP, null, 'preu', 'euros'), {euros:73/7});
ex("Quanta gent ha vingut als concerts de gener?", {public:'i'}, [CF], sum(CF, rng('data','2027-01-01','2027-01-31'), 'public', 'public'), {public:1235});
ex("Quins concerts hi ha al Teatre Municipal?", {noms:'l'}, [CP], lst(CP, has('lloc','teatre'), 'nom', 'noms'), {noms:['Matinal de Carnaval',"Cançons d'amor"]});
ex("Quins dies hem cantat a l'Auditori?", {dies:'l'}, [CF], lst(CF, has('lloc','auditori'), 'data', 'dies'), {dies:['2026-12-31','2027-01-23']});
ex("Quins concerts costen menys de 10 euros?", {noms:'l'}, [CP], lst(CP, '.preu < 10', 'nom', 'noms'), {noms:["Concert d'hivern",'Trobada de corals','Concert de primavera']});
ex("Què cantarem el mes que ve?", {noms:'l'}, [CP], lst(CP, rng('data','2027-02-01','2027-02-28'), 'nom', 'noms'), {noms:['Cantata de Carnestoltes',"Cançons d'amor",'Trobada de corals','Nit de Rèquiem']});
ex("Quin concert ha recaptat més?", {nom:'s', euros:'n'}, [CF], `${q(CF)} | max_by(.recaptat) | {nom: .nom, euros: .recaptat}`, {nom:"Concert de cap d'any", euros:4080});
ex("Quin és el pròxim concert i quin dia és?", {nom:'s', data:'d'}, [CP], `[${q(CP)}[] | select(.data >= "${DATE}")] | min_by(.data) | {nom: .nom, data: .data}`, {nom:"Concert d'hivern", data:'2027-01-28'});
ex("Quin concert va tenir menys públic?", {nom:'s', public:'i'}, [CF], `${q(CF)} | min_by(.public) | {nom: .nom, public: .public}`, {nom:"Havaneres d'hivern", public:110});
ex("Hi ha algun concert aquesta setmana?", {hi_ha_concert:'b'}, [CP], any1(CP, rng('data','2027-01-25','2027-01-31'), 'hi_ha_concert'), {hi_ha_concert:true});
ex("Quants concerts vam fer al desembre?", {total:'i'}, [CF], cnt(CF, rng('data','2026-12-01','2026-12-31')), {total:3});
ex("Quin concert tenim al març?", {nom:'s'}, [CP], first(CP, rng('data','2027-03-01','2027-03-31'), {nom:'.nom'}), {nom:'Concert de primavera'});
ex("Quanta gent va venir als concerts dels últims 7 dies?", {public:'i'}, [CF], sum(CF, rng('data','2027-01-19',DATE), 'public', 'public'), {public:310});
ex("Quants concerts hem fet i quant hem recaptat entre tots?", {concerts:'i', euros:'n'}, [CF],
  `{concerts: (${q(CF)} | length), euros: ((([${q(CF)}[] | .recaptat] | add)) // 0)}`, {concerts:8, euros:16634});
ex("Quantes partitures ens falta aprendre i quants concerts ens queden?", {partitures:'i', concerts:'i'}, [PA, CP],
  `{partitures: (${q(PA)} | length), concerts: (${q(CP)} | length)}`, {partitures:8, concerts:7});
un("Quin és el nom de la cantant solista?");

// ---- Partitures
ex("Per quan hem de tenir l'Ave Maria?", {data:'d'}, [PA], first(PA, has('titol','ave maria'), {data:'.data_limit'}), {data:'2027-02-05'});
ex("Qui va compondre el Locus iste?", {compositor:'s'}, [PA], first(PA, has('titol','locus iste'), {compositor:'.compositor'}), {compositor:'Bruckner'});
ex("Quantes pàgines té El rossinyol?", {pagines:'i'}, [PA], first(PA, has('titol','rossinyol'), {pagines:'.pagines'}), {pagines:5});
ex("Quan vam acabar d'aprendre el Sanctus?", {data:'d'}, [PS], first(PS, has('titol','sanctus'), {data:'.data_apresa'}), {data:'2027-01-23'});
ex("El Pie Jesu ja ens surt bé?", {a_punt:'b'}, [PS], first(PS, has('titol','pie jesu'), {a_punt:'(.estat == "a punt")'}), {a_punt:false});
ex("De qui és La filadora?", {compositor:'s'}, [PA], first(PA, has('titol','filadora'), {compositor:'.compositor'}), {compositor:'Lluís Millet'});
ex("Quin dia vam saber l'Agnus Dei?", {data:'d'}, [PS], first(PS, has('titol','agnus dei'), {data:'.data_apresa'}), {data:'2027-01-25'});
ex("Per quan és la Lacrimosa?", {data:'d'}, [PA], first(PA, has('titol','lacrimosa'), {data:'.data_limit'}), {data:'2027-02-26'});
ex("Quantes partitures ens falten?", {total:'i'}, [PA], cnt(PA), {total:8});
ex("Quantes obres ja sabem?", {total:'i'}, [PS], cnt(PS), {total:9});
ex("Quantes peces de Fauré hem après?", {total:'i'}, [PS], cnt(PS, has('compositor','fauré')), {total:5});
ex("Quantes peces ens queden de Mozart?", {total:'i'}, [PA], cnt(PA, eq('compositor','mozart')), {total:2});
ex("Quantes pàgines tenim encara per aprendre?", {total:'i'}, [PA], sum(PA, null, 'pagines', 'total'), {total:72});
ex("Quantes pàgines tenen de mitjana les partitures pendents?", {mitjana:'n'}, [PA], avg(PA, null, 'pagines', 'mitjana'), {mitjana:9});
ex("Quantes pàgines sumen les obres de Lluís Millet?", {total:'i'}, [PA], sum(PA, eq('compositor','lluís millet'), 'pagines', 'total'), {total:12});
ex("Quantes pàgines hem de saber abans de febrer?", {total:'i'}, [PA], sum(PA, '.data_limit <= "2027-01-31"', 'pagines', 'total'), {total:15});
ex("Quines peces de Mozart falten per aprendre?", {titols:'l'}, [PA], lst(PA, eq('compositor','mozart'), 'titol', 'titols'), {titols:['Exsultate jubilate','Lacrimosa']});
ex("Quines partitures s'han de saber aquesta setmana?", {titols:'l'}, [PA], lst(PA, rng('data_limit','2027-01-25','2027-01-31'), 'titol', 'titols'), {titols:['Locus iste','El rossinyol','Cançó de bressol']});
ex("Quines obres cal repassar?", {titols:'l'}, [PS], lst(PS, is('estat','cal repassar'), 'titol', 'titols'), {titols:['Introitus','Pie Jesu','Sanctus']});
ex("Quines tradicionals ja sabem?", {titols:'l'}, [PS], lst(PS, eq('compositor','tradicional'), 'titol', 'titols'), {titols:['Fum, fum, fum','Adeste fideles','El cant dels ocells']});
ex("Quina és la partitura més llarga que ens queda?", {titol:'s', pagines:'i'}, [PA], `${q(PA)} | max_by(.pagines) | {titol: .titol, pagines: .pagines}`, {titol:'Exsultate jubilate', pagines:20});
ex("Quina és la propera que hem de saber i per quan?", {titol:'s', data:'d'}, [PA], `[${q(PA)}[] | select(.data_limit >= "${DATE}")] | min_by(.data_limit) | {titol: .titol, data: .data_limit}`, {titol:'El rossinyol', data:'2027-01-27'});
ex("Quina vam aprendre l'última?", {titol:'s'}, [PS], `${q(PS)} | max_by(.data_apresa) | {titol: .titol}`, {titol:'Agnus Dei'});
ex("Què vam aprendre la setmana passada?", {titols:'l'}, [PS], lst(PS, rng('data_apresa','2027-01-18','2027-01-24'), 'titol', 'titols'), {titols:['Pie Jesu','Sanctus']});
ex("Quantes partitures hem après els últims 7 dies?", {total:'i'}, [PS], cnt(PS, rng('data_apresa','2027-01-19',DATE)), {total:2});
ex("Què hem de saber divendres que ve?", {titol:'s'}, [PA], first(PA, is('data_limit','2027-01-29'), {titol:'.titol'}), {titol:'Locus iste'});
ex("Hi ha alguna partitura que s'hagi de saber al març?", {n_hi_ha:'b'}, [PA], any1(PA, rng('data_limit','2027-03-01','2027-03-31'), 'n_hi_ha'), {n_hi_ha:true});
ex("Quantes partitures falten i quantes pàgines fan entre totes?", {partitures:'i', pagines:'i'}, [PA],
  `{partitures: (${q(PA)} | length), pagines: ((([${q(PA)}[] | .pagines] | add)) // 0)}`, {partitures:8, pagines:72});
ex("Quantes partitures falten per aprendre i quants assajos hem fet?", {partitures:'i', assajos:'i'}, [PA, AF],
  `{partitures: (${q(PA)} | length), assajos: (${q(AF)} | length)}`, {partitures:8, assajos:9});
un("Quin tenor canta el solo de l'Ave Maria?");

// ---- Instruments
ex("Qui té el violoncel?", {qui:'s'}, [IP], first(IP, has('instrument','violoncel'), {qui:'.qui_el_te'}), {qui:'Èlia'});
ex("Quan s'ha de tornar la guitarra?", {data:'d'}, [IP], first(IP, has('instrument','guitarra'), {data:'.tornar_abans'}), {data:'2027-01-27'});
ex("Des de quan té la trompeta l'Òscar?", {data:'d'}, [IP], first(IP, has('instrument','trompeta'), {data:'.des_de'}), {data:'2027-01-04'});
ex("Qui va tornar la gralla?", {qui:'s'}, [IT], first(IT, has('instrument','gralla'), {qui:'.qui_l_ha_tornat'}), {qui:'Èlia'});
ex("En quin estat va tornar el tible?", {estat:'s'}, [IT], first(IT, has('instrument','tible'), {estat:'.estat'}), {estat:'cal arreglar'});
ex("Què van tornar abans-d'ahir?", {instrument:'s'}, [IT], first(IT, is('data_tornada','2027-01-24'), {instrument:'.instrument'}), {instrument:'Fiscorn'});
ex("La trompeta que van tornar estava bé?", {estava_be:'b'}, [IT], first(IT, has('instrument','trompeta'), {estava_be:'(.estat == "bo")'}), {estava_be:false});
ex("Qui s'ha quedat el clarinet?", {qui:'s'}, [IP], first(IP, has('instrument','clarinet'), {qui:'.qui_el_te'}), {qui:'Íngrid'});
ex("Quants instruments tenim sortits?", {total:'i'}, [IP], cnt(IP), {total:8});
ex("Quants instruments ens han tornat?", {total:'i'}, [IT], cnt(IT), {total:9});
ex("Quants instruments té la Núria?", {total:'i'}, [IP], cnt(IP, eq('qui_el_te','núria')), {total:2});
ex("Quants instruments han tornat malmesos?", {total:'i'}, [IT], cnt(IT, is('estat','cal arreglar')), {total:3});
ex("Quin valor té tot el que tenim deixat?", {euros:'n'}, [IP], sum(IP, null, 'valor', 'euros'), {euros:3260});
ex("Quin és el valor mitjà dels instruments que tenim deixats?", {euros:'n'}, [IP], avg(IP, null, 'valor', 'euros'), {euros:407.5});
ex("Quants dies en total han estat deixats els instruments que ja han tornat?", {dies:'i'}, [IT], sum(IT, null, 'dies_prestat', 'dies'), {dies:177});
ex("Quant val tot el que porta l'Àngel?", {euros:'n'}, [IP], sum(IP, eq('qui_el_te','àngel'), 'valor', 'euros'), {euros:780});
ex("Què porta l'Àngel?", {instruments:'l'}, [IP], lst(IP, eq('qui_el_te','àngel'), 'instrument', 'instruments'), {instruments:['Flauta travessera','Tible']});
ex("Quins instruments s'han de tornar aquesta setmana?", {instruments:'l'}, [IP], lst(IP, rng('tornar_abans','2027-01-25','2027-01-31'), 'instrument', 'instruments'), {instruments:['Flauta travessera','Guitarra']});
ex("Quins instruments van tornar en mal estat?", {instruments:'l'}, [IT], lst(IT, is('estat','cal arreglar'), 'instrument', 'instruments'), {instruments:['Tenora','Trompeta','Tible']});
ex("Qui ha de tornar alguna cosa al febrer?", {persones:'l'}, [IP], `{persones: ([${q(IP)}[] | select(${rng('tornar_abans','2027-02-01','2027-02-28')}) | .qui_el_te] | unique)}`, {persones:['Núria','Àngel','Íngrid','Òscar']});
ex("Quin és l'instrument més car dels que tenim deixats?", {instrument:'s', valor:'n'}, [IP], `${q(IP)} | max_by(.valor) | {instrument: .instrument, valor: .valor}`, {instrument:'Violoncel', valor:900});
ex("Quin instrument s'ha de recuperar primer i quin dia?", {instrument:'s', data:'d'}, [IP], `${q(IP)} | min_by(.tornar_abans) | {instrument: .instrument, data: .tornar_abans}`, {instrument:'Guitarra', data:'2027-01-27'});
ex("Quin instrument es va tornar l'últim?", {instrument:'s'}, [IT], `${q(IT)} | max_by(.data_tornada) | {instrument: .instrument}`, {instrument:'Gralla'});
ex("Què ens han tornat ahir?", {instrument:'s'}, [IT], first(IT, is('data_tornada','2027-01-25'), {instrument:'.instrument'}), {instrument:'Gralla'});
ex("Quants instruments van tornar la setmana passada?", {total:'i'}, [IT], cnt(IT, rng('data_tornada','2027-01-18','2027-01-24')), {total:3});
ex("Hi ha algun instrument que s'hagi de tornar demà?", {n_hi_ha:'b'}, [IP], any1(IP, is('tornar_abans','2027-01-27'), 'n_hi_ha'), {n_hi_ha:true});
ex("Quins instruments vam deixar els últims 7 dies?", {instruments:'l'}, [IP], lst(IP, rng('des_de','2027-01-19',DATE), 'instrument', 'instruments'), {instruments:['Flabiol','Tible']});
ex("Quants instruments hi ha fora i quant valen entre tots?", {instruments:'i', euros:'n'}, [IP],
  `{instruments: (${q(IP)} | length), euros: ((([${q(IP)}[] | .valor] | add)) // 0)}`, {instruments:8, euros:3260});
ex("Quants instruments tenim deixats i quants concerts queden?", {instruments:'i', concerts:'i'}, [IP, CP],
  `{instruments: (${q(IP)} | length), concerts: (${q(CP)} | length)}`, {instruments:8, concerts:7});
un("Quin instrument és el més antic de la col·lecció?");

// ---- Quotes
ex("Quant deu l'Úrsula?", {euros:'n'}, [QP], first(QP, eq('qui_deu','úrsula'), {euros:'.euros'}), {euros:60});
ex("Per què deu diners el Jordi?", {concepte:'s'}, [QP], first(QP, has('qui_deu','jordi'), {concepte:'.concepte'}), {concepte:'excursió'});
ex("Fins quan té l'Àngel per pagar?", {data:'d'}, [QP], first(QP, eq('qui_deu','àngel'), {data:'.data_limit'}), {data:'2027-01-31'});
ex("Com va pagar l'Anna?", {forma:'s'}, [QG], first(QG, has('qui_ha_pagat','anna'), {forma:'.forma'}), {forma:'bizum'});
ex("Quan va pagar la Sílvia?", {data:'d'}, [QG], first(QG, has('qui_ha_pagat','sílvia'), {data:'.data_pagament'}), {data:'2027-01-25'});
ex("Quant va pagar el Marc de l'excursió?", {euros:'n'}, [QG], first(QG, `${eq('qui_ha_pagat','marc roca')} and ${is('concepte','excursió')}`, {euros:'.euros'}), {euros:60});
ex("L'Òscar ja ha pagat la samarreta?", {ha_pagat:'b'}, [QG], any1(QG, `${eq('qui_ha_pagat','òscar')} and ${is('concepte','samarreta')}`, 'ha_pagat'), {ha_pagat:false});
ex("La Laia ha pagat la samarreta?", {ha_pagat:'b'}, [QG], any1(QG, `${has('qui_ha_pagat','laia')} and ${is('concepte','samarreta')}`.replace(has('qui_ha_pagat','laia'), '(' + has('qui_ha_pagat','laia') + ')'), 'ha_pagat'), {ha_pagat:true});
ex("Quanta gent ens deu diners?", {total:'i'}, [QP], cnt(QP), {total:8});
ex("Quants pagaments tenim apuntats?", {total:'i'}, [QG], cnt(QG), {total:9});
ex("Quants han pagat per bizum?", {total:'i'}, [QG], cnt(QG, is('forma','bizum')), {total:5});
ex("Quantes samarretes falten per pagar?", {total:'i'}, [QP], cnt(QP, is('concepte','samarreta')), {total:2});
ex("Quants diners ens falten per cobrar?", {euros:'n'}, [QP], sum(QP, null, 'euros', 'euros'), {euros:340});
ex("Quant hem cobrat en total?", {euros:'n'}, [QG], sum(QG, null, 'euros', 'euros'), {euros:360});
ex("Quin és l'import mitjà del que ens han pagat?", {euros:'n'}, [QG], avg(QG, null, 'euros', 'euros'), {euros:40});
ex("Quant ens deuen de la quota trimestral?", {euros:'n'}, [QP], sum(QP, has('concepte','quota'), 'euros', 'euros'), {euros:180});
ex("Qui s'ha deixat de pagar l'excursió?", {noms:'l'}, [QP], lst(QP, is('concepte','excursió'), 'qui_deu', 'noms'), {noms:['Úrsula','Jordi Serra']});
ex("Què ha pagat l'Èlia?", {conceptes:'l'}, [QG], lst(QG, eq('qui_ha_pagat','èlia'), 'concepte', 'conceptes'), {conceptes:['quota trimestral','excursió']});
ex("Qui ha pagat en efectiu?", {noms:'l'}, [QG], lst(QG, is('forma','efectiu'), 'qui_ha_pagat', 'noms'), {noms:['Laia Font','Sílvia Vila']});
ex("Qui deu més de 40 euros?", {noms:'l'}, [QP], lst(QP, '.euros > 40', 'qui_deu', 'noms'), {noms:['Núria','Àngel','Úrsula','Íngrid','Jordi Serra','Pau Vidal']});
ex("Qui ha estat l'últim a pagar?", {qui:'s'}, [QG], `${q(QG)} | max_by(.data_pagament) | {qui: .qui_ha_pagat}`, {qui:'Joan Pons'});
ex("Quin és el primer venciment que ve i de qui?", {qui:'s', data:'d'}, [QP], `[${q(QP)}[] | select(.data_limit >= "${DATE}")] | min_by(.data_limit) | {qui: .qui_deu, data: .data_limit}`, {qui:'Òscar', data:'2027-01-28'});
ex("Qui s'ho ha deixat des de fa més temps?", {qui:'s'}, [QP], `${q(QP)} | min_by(.data_limit) | {qui: .qui_deu}`, {qui:'Pau Vidal'});
ex("Quant van pagar ahir?", {euros:'n'}, [QG], sum(QG, is('data_pagament','2027-01-25'), 'euros', 'euros'), {euros:45});
ex("Quant hem cobrat avui?", {euros:'n'}, [QG], sum(QG, is('data_pagament',DATE), 'euros', 'euros'), {euros:20});
ex("Quanta gent ha pagat aquesta setmana?", {total:'i'}, [QG], cnt(QG, rng('data_pagament','2027-01-25','2027-01-31')), {total:2});
ex("Quant s'ha de cobrar a finals de mes?", {euros:'n'}, [QP], sum(QP, rng('data_limit','2027-01-25','2027-01-31'), 'euros', 'euros'), {euros:155});
ex("Quants pagaments hem rebut i quant sumen?", {pagaments:'i', euros:'n'}, [QG],
  `{pagaments: (${q(QG)} | length), euros: ((([${q(QG)}[] | .euros] | add)) // 0)}`, {pagaments:9, euros:360});
ex("Quant hem recaptat amb els concerts i quant hem cobrat de quotes?", {concerts:'n', quotes:'n'}, [CF, QG],
  `{concerts: ((([${q(CF)}[] | .recaptat] | add)) // 0), quotes: ((([${q(QG)}[] | .euros] | add)) // 0)}`, {concerts:16634, quotes:360});
un("Quin és el compte bancari de l'associació?");

// ---- Voluntariat
ex("On cal servir el refrigeri?", {lloc:'s'}, [VN], first(VN, has('tasca','refrigeri'), {lloc:'.lloc'}), {lloc:'Auditori de Vic'});
ex("Quanta gent falta per muntar l'escenari?", {places:'i'}, [VN], first(VN, eq('tasca',"muntar l'escenari"), {places:'.places'}), {places:4});
ex("Quan s'han de repartir els cartells?", {data:'d'}, [VN], first(VN, has('tasca','cartells'), {data:'.data'}), {data:'2027-02-01'});
ex("Què farà la Laia?", {tasca:'s'}, [VA], first(VA, has('qui','laia'), {tasca:'.tasca'}), {tasca:'Servir el refrigeri'});
ex("Quan ajuda l'Òscar?", {data:'d'}, [VA], first(VA, eq('qui','òscar'), {data:'.data'}), {data:'2027-02-20'});
ex("El Pau ja ho té confirmat?", {confirmat:'b'}, [VA], first(VA, has('qui','pau'), {confirmat:'.confirmat'}), {confirmat:false});
ex("L'Àngel ve segur?", {confirmat:'b'}, [VA], first(VA, eq('qui','àngel'), {confirmat:'.confirmat'}), {confirmat:false});
ex("On cal vendre entrades el 20 de febrer?", {lloc:'s'}, [VN], first(VN, is('data','2027-02-20'), {lloc:'.lloc'}), {lloc:'Pavelló de Manlleu'});
ex("Quantes tasques hi ha per cobrir?", {total:'i'}, [VN], cnt(VN), {total:7});
ex("Quanta gent s'ha apuntat?", {total:'i'}, [VA], cnt(VA), {total:11});
ex("Quants s'han apuntat per servir el refrigeri?", {total:'i'}, [VA], cnt(VA, has('tasca','refrigeri')), {total:3});
ex("Quanta gent encara no ho ha confirmat?", {total:'i'}, [VA], cnt(VA, '.confirmat == false'), {total:3});
ex("Quants voluntaris ens falten en total?", {total:'i'}, [VN], sum(VN, null, 'places', 'total'), {total:23});
ex("Quantes persones necessitem de mitjana per tasca?", {mitjana:'n'}, [VN], avg(VN, null, 'places', 'mitjana'), {mitjana:23/7});
ex("Quants voluntaris calen a l'Auditori de Vic?", {total:'i'}, [VN], sum(VN, has('lloc','vic'), 'places', 'total'), {total:12});
ex("Quantes places hi ha per vendre entrades?", {total:'i'}, [VN], sum(VN, has('tasca','entrades'), 'places', 'total'), {total:5});
ex("Qui ajudarà a muntar l'escenari?", {noms:'l'}, [VA], lst(VA, eq('tasca',"muntar l'escenari"), 'qui', 'noms'), {noms:['Marta Puig','Pau Vidal']});
ex("Quins noms hi ha apuntats el 6 de febrer?", {noms:'l'}, [VA], lst(VA, is('data','2027-02-06'), 'qui', 'noms'), {noms:['Jordi Serra','Laia Font','Àngel']});
ex("Quines tasques tenen algú sense confirmar?", {tasques:'l'}, [VA], lst(VA, '.confirmat == false', 'tasca', 'tasques'), {tasques:["Muntar l'escenari",'Servir el refrigeri',"Desmuntar l'escenari"]});
ex("Què s'ha de fer aquesta setmana?", {tasques:'l'}, [VN], lst(VN, rng('data','2027-01-25','2027-01-31'), 'tasca', 'tasques'), {tasques:['Vendre entrades',"Muntar l'escenari"]});
ex("Quina tasca necessita més gent?", {tasca:'s', places:'i'}, [VN], `${q(VN)} | max_by(.places) | {tasca: .tasca, places: .places}`, {tasca:'Servir el refrigeri', places:5});
ex("Quina és la propera tasca i quin dia és?", {tasca:'s', data:'d'}, [VN], `[${q(VN)}[] | select(.data >= "${DATE}")] | min_by(.data) | {tasca: .tasca, data: .data}`, {tasca:'Vendre entrades', data:'2027-01-28'});
ex("Qui és l'apuntat que ajudarà més tard?", {qui:'s'}, [VA], `${q(VA)} | max_by(.data) | {qui: .qui}`, {qui:'Òscar'});
ex("Qui va ajudar dissabte passat?", {qui:'s'}, [VA], first(VA, is('data','2027-01-23'), {qui:'.qui'}), {qui:'Anna Camps'});
ex("Quanta gent necessitem dissabte?", {total:'i'}, [VN], sum(VN, is('data','2027-01-30'), 'places', 'total'), {total:4});
ex("Quanta gent ajudarà la setmana que ve?", {total:'i'}, [VA], cnt(VA, rng('data','2027-02-01','2027-02-07')), {total:5});
ex("Hi ha algú apuntat per demà?", {n_hi_ha:'b'}, [VA], any1(VA, is('data','2027-01-27'), 'n_hi_ha'), {n_hi_ha:false});
ex("Quantes tasques hi ha i quantes persones calen en total?", {tasques:'i', persones:'i'}, [VN],
  `{tasques: (${q(VN)} | length), persones: ((([${q(VN)}[] | .places] | add)) // 0)}`, {tasques:7, persones:23});
ex("Quant val l'entrada del concert del 6 de febrer i quanta gent cal aquell dia?", {euros:'n', voluntaris:'i'}, [CP, VN],
  `{euros: (first(${q(CP)}[] | select(.data == "2027-02-06")) | .preu), voluntaris: (([${q(VN)}[] | select(.data == "2027-02-06") | .places] | add) // 0)}`, {euros:15, voluntaris:8});
un("Quin telèfon té el Marc Roca?");

// ---- verify
const low = s => s.replace(/[ÀÈÉÍÒÓÚÇ]/g, c => c.toLowerCase());
const norm = v => typeof v === 'string' ? low(v) : Array.isArray(v) ? v.map(norm) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k,x])=>[k,norm(x)])) : v;
const same = (a, b) => typeof a === 'number' && typeof b === 'number' ? Math.abs(a-b) < 1e-9 : Array.isArray(a) ? Array.isArray(b) && a.length===b.length && a.every((x,i)=>same(x,b[i])) : a && typeof a === 'object' ? b && typeof b==='object' && JSON.stringify(Object.keys(a).sort())===JSON.stringify(Object.keys(b).sort()) && Object.keys(a).every(k=>same(a[k],b[k])) : a===b;
let kept = [], dropped = 0;
for (const e of EX) {
  if (e.filter === null) { kept.push({question:e.question, schema:e.schema, queries:[], filter:null}); continue; }
  const input = {}; for (const n of e.queries) input[n] = norm(Q[n]);
  const r = spawnSync('jq', ['-c', e.filter], {input: JSON.stringify(input), encoding:'utf8'});
  let ok = false, out;
  if (r.status === 0) { try { out = JSON.parse(r.stdout); ok = same(out, norm(e.expected)) && JSON.stringify(Object.keys(out).sort()) === JSON.stringify(Object.keys(e.schema.properties).sort()); } catch(x){} }
  if (!ok) { dropped++; console.error('FAIL', e.question, '\n  ', e.filter, '\n  ', r.stdout, r.stderr, JSON.stringify(e.expected)); }
  else kept.push({question:e.question, schema:e.schema, queries:e.queries, filter:e.filter});
}
const out = {date: DATE, tools: TOOLS.map(([name, qs]) => ({name, queries: qs.map(n => ({name:n, description:DESC[n], records:Q[n]}))})), examples: kept};
fs.writeFileSync(__dirname + '/t40.json', JSON.stringify(out, null, 1));
console.log('done', kept.length, 'dropped', dropped, 'total', EX.length);
