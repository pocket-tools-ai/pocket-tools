const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2026-10-13';
const W = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const C = (f, v) => `(.${f} | ascii_downcase | contains("${v}"))`;
const AN = (...c) => c.join(' and ');
const DR = (a, b, f = 'data') => `.${f} >= "${a}" and .${f} <= "${b}"`;
const DE = (d, f = 'data') => `.${f} == "${d}"`;
const FI = (q, cond, obj) => `first(.${q}[] | select(${cond})) | {${obj}}`;
const CT = (n, q, cond) => cond ? `{${n}: ([.${q}[] | select(${cond})] | length)}` : `{${n}: (.${q} | length)}`;
const SM = (n, q, f, cond) => `{${n}: (([.${q}[]${cond ? ` | select(${cond})` : ''} | .${f}] | add) // 0)}`;
const AV = (n, q, f, cond) => `{${n}: ([.${q}[]${cond ? ` | select(${cond})` : ''} | .${f}] | add / length)}`;
const LS = (n, q, f, cond) => `{${n}: [.${q}[]${cond ? ` | select(${cond})` : ''} | .${f}]}`;
const LU = (n, q, f, cond) => `{${n}: ([.${q}[]${cond ? ` | select(${cond})` : ''} | .${f}] | unique)}`;
const EX = (n, q, cond) => `{${n}: (([.${q}[] | select(${cond})] | length) > 0)}`;
const MX = (q, f, obj, cond) => `${cond ? `[.${q}[] | select(${cond})]` : `.${q}`} | max_by(.${f}) | {${obj}}`;
const MN = (q, f, obj, cond) => `${cond ? `[.${q}[] | select(${cond})]` : `.${q}`} | min_by(.${f}) | {${obj}}`;
const TY = { s: {type:'string'}, n: {type:'number'}, i: {type:'integer'}, b: {type:'boolean'}, a: {type:'array', items:{type:'string'}}, d: {type:'string', description:'AAAA-MM-DD'} };
const sch = spec => { const p = {}; const r = []; for (const x of spec.split(',')) { const [k, t] = x.split(':'); p[k] = TY[t]; r.push(k); } return {type:'object', properties:p, required:r}; };

const data = {};
const tools = [];
const Q = (name, description, records) => { data[name] = records; return {name, description, records}; };
const R = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

// ---------- 1 health
const vp = 'visites_properes', vf = 'visites_fetes';
tools.push({name: 'Visites mèdiques', queries: [
 Q(vp, "Torna les visites mèdiques que encara estan per fer, amb qui hi va, l'especialista, el dia, l'hora i el lloc.",
  R(['qui','metge','data','hora','lloc'], [
  ['Èlia','pediatre','2026-10-14','09:30','CAP Gràcia'],
  ['Àngel','dentista','2026-10-16','17:00','Clínica Dental Mar'],
  ['Núria','ginecòloga','2026-10-20','11:15','CAP Sants'],
  ['Pau','oculista','2026-10-22','16:30','Òptica Vila'],
  ['Òscar','cardiòleg','2026-10-28','10:00','Hospital Clínic'],
  ['Èlia','dermatòloga','2026-11-04','12:45','CAP Gràcia'],
  ['Úrsula','fisioterapeuta','2026-11-10','18:00','Centre Fisio Pla'],
  ['Àngel','traumatòleg','2026-11-18','09:00','Hospital Clínic']])),
 Q(vf, "Torna les visites mèdiques que ja s'han fet, amb qui hi va anar, l'especialista, el dia, els euros que van costar i el resultat.",
  R(['qui','metge','data','euros','resultat'], [
  ['Pau','dentista','2026-09-08',45,'tot bé'],
  ['Núria','ginecòloga','2026-09-15',0,'tot bé'],
  ['Èlia','pediatre','2026-09-22',0,'cal repetir'],
  ['Òscar','cardiòleg','2026-09-29',120,'tractament nou'],
  ['Àngel','oculista','2026-10-02',60,'tot bé'],
  ['Úrsula','fisioterapeuta','2026-10-07',35,'cal repetir'],
  ['Núria','dermatòloga','2026-10-10',80,'tractament nou'],
  ['Pau','pediatre','2026-10-12',0,'tot bé']]))]});

// ---------- 2 medicines
const pp = 'per_prendre', ps = 'preses';
tools.push({name: 'Medicines', queries: [
 Q(pp, "Torna les preses de medicament que encara toca fer, amb qui les pren, el medicament, el motiu, el dia i l'hora.",
  R(['qui','medicament','motiu','data','hora'], [
  ['Núria','ibuprofè','mal de cap','2026-10-13','14:00'],
  ['Òscar','enalapril','tensió','2026-10-13','20:00'],
  ['Èlia','amoxicil·lina',"infecció d'orella",'2026-10-13','21:00'],
  ['Àngel','vitamina D','vitamines','2026-10-14','09:00'],
  ['Òscar','enalapril','tensió','2026-10-14','08:00'],
  ['Èlia','amoxicil·lina',"infecció d'orella",'2026-10-14','09:00'],
  ['Úrsula','paracetamol','febre','2026-10-15','22:00'],
  ['Íngrid','omeprazol','estómac','2026-10-17','07:30'],
  ['Núria','ibuprofè','mal de cap','2026-10-19','14:00']])),
 Q(ps, "Torna les preses de medicament que ja s'han fet, amb qui les va prendre, el medicament, el motiu, el dia i els mil·ligrams.",
  R(['qui','medicament','motiu','data','mg'], [
  ['Òscar','enalapril','tensió','2026-09-20',10],
  ['Èlia','amoxicil·lina',"infecció d'orella",'2026-10-11',250],
  ['Núria','ibuprofè','mal de cap','2026-10-06',400],
  ['Úrsula','paracetamol','febre','2026-10-02',500],
  ['Àngel','vitamina D','vitamines','2026-10-12',25],
  ['Òscar','enalapril','tensió','2026-10-12',10],
  ['Íngrid','omeprazol','estómac','2026-10-10',20],
  ['Èlia','amoxicil·lina',"infecció d'orella",'2026-10-12',250],
  ['Núria','ibuprofè','mal de cap','2026-10-09',400],
  ['Pau','antihistamínic','al·lèrgia','2026-09-27',10]]))]});

// ---------- 3 exercise
const sp = 'sessions_previstes', sf = 'sessions_fetes';
tools.push({name: 'Esport', queries: [
 Q(sp, "Torna les sessions d'esport que estan previstes, amb qui les fa, l'activitat, el dia, l'hora i el lloc.",
  R(['qui','activitat','data','hora','lloc'], [
  ['Marta','córrer','2026-10-14','07:00','Parc de la Ciutadella'],
  ['Jordi','natació','2026-10-15','20:00','Piscina Sant Jordi'],
  ['Laia','ioga','2026-10-16','18:30','Estudi Zen'],
  ['Cesc','bicicleta','2026-10-17','09:00','Via Verda'],
  ['Marta','pàdel','2026-10-18','11:00','Club Pàdel Vallès'],
  ['Jordi','córrer','2026-10-20','07:30','Parc de la Ciutadella'],
  ['Laia','ioga','2026-10-23','18:30','Estudi Zen'],
  ['Àngel','senderisme','2026-10-25','08:00','Montseny'],
  ['Cesc','natació','2026-11-02','20:00','Piscina Sant Jordi']])),
 Q(sf, "Torna les sessions d'esport que ja s'han fet, amb qui les va fer, l'activitat, el dia, els minuts que van durar i com es va sentir.",
  R(['qui','activitat','data','minuts','sensacio'], [
  ['Marta','córrer','2026-09-09',40,'còmode'],
  ['Jordi','natació','2026-09-16',45,'dur'],
  ['Laia','ioga','2026-09-23',60,'fàcil'],
  ['Cesc','bicicleta','2026-09-26',120,'dur'],
  ['Marta','córrer','2026-10-03',35,'còmode'],
  ['Jordi','córrer','2026-10-06',30,'dur'],
  ['Laia','ioga','2026-10-09',60,'fàcil'],
  ['Àngel','senderisme','2026-10-10',180,'còmode'],
  ['Marta','pàdel','2026-10-12',90,'dur']]))]});

// ---------- 4 symptoms
const so = 'simptomes_oberts', sr = 'simptomes_resolts';
tools.push({name: 'Símptomes', queries: [
 Q(so, "Torna els símptomes que encara duren, amb qui els té, quin és, des de quin dia, la intensitat d'1 a 5 i si cal anar al metge.",
  R(['qui','simptoma','data_inici','intensitat','cal_metge'], [
  ['Èlia','febre','2026-10-11',3,true],
  ['Òscar',"mal d'esquena",'2026-09-28',4,true],
  ['Núria','mal de cap','2026-10-12',2,false],
  ['Pau','tos seca','2026-10-08',2,false],
  ['Úrsula','mal de coll','2026-10-13',3,false],
  ['Àngel','picor als ulls','2026-10-01',1,false],
  ['Íngrid','vertigen','2026-10-05',4,true],
  ['Òscar','insomni','2026-10-02',3,false]])),
 Q(sr, "Torna els símptomes que ja han passat, amb qui els va tenir, quin era, el dia que van començar, el dia que van acabar i el remei que es va fer servir.",
  R(['qui','simptoma','data_inici','data_fi','remei'], [
  ['Pau',"mal de panxa",'2026-09-05','2026-09-07','infusió de camamilla'],
  ['Èlia','tos','2026-09-12','2026-09-20','xarop'],
  ['Núria','mal de cap','2026-09-25','2026-09-26','ibuprofè'],
  ['Òscar','mal de gola','2026-09-30','2026-10-04','mel i llimona'],
  ['Úrsula','febre','2026-10-01','2026-10-04','paracetamol'],
  ['Àngel','mareig','2026-10-06','2026-10-07','repòs'],
  ['Èlia','mocs','2026-10-05','2026-10-10','sèrum salí'],
  ['Íngrid',"mal d'estómac",'2026-10-09','2026-10-12','dieta suau']]))]});

// ---------- 5 vaccinations
const vpe = 'vacunes_pendents', vpo = 'vacunes_posades';
tools.push({name: 'Vacunes', queries: [
 Q(vpe, "Torna les vacunes que encara s'han de posar, amb qui, quina vacuna, el dia, el lloc i el nombre de dosis.",
  R(['qui','vacuna','data','lloc','dosi'], [
  ['Èlia','triple vírica','2026-10-15','CAP Gràcia',2],
  ['Àngel','tètanus','2026-10-19','CAP Sants',1],
  ['Núria','grip','2026-10-21','Farmàcia Vila',1],
  ['Òscar','grip','2026-10-21','Farmàcia Vila',1],
  ['Úrsula','hepatitis B','2026-10-30','CAP Sants',3],
  ['Íngrid','covid','2026-11-03','CAP Gràcia',1],
  ['Pau','papil·loma','2026-11-12','CAP Gràcia',2],
  ['Èlia','meningitis','2026-11-20','CAP Gràcia',1]])),
 Q(vpo, "Torna les vacunes que ja s'han posat, amb qui, quina vacuna, el dia, el lloc i la reacció que va tenir.",
  R(['qui','vacuna','data','lloc','reaccio'], [
  ['Pau','papil·loma','2026-09-10','CAP Gràcia','cap'],
  ['Èlia','triple vírica','2026-09-14','CAP Gràcia','febrícula'],
  ['Àngel','grip','2026-09-18','Farmàcia Vila','dolor al braç'],
  ['Núria','tètanus','2026-09-24','CAP Sants','cap'],
  ['Òscar','covid','2026-09-30','CAP Gràcia','dolor al braç'],
  ['Úrsula','hepatitis B','2026-10-01','CAP Sants','cap'],
  ['Íngrid','grip','2026-10-08','Farmàcia Vila','cap'],
  ['Pau','meningitis','2026-10-10','CAP Gràcia','febrícula']]))]});

// ---------- 6 meals
const mp = 'menjars_previstos', mf = 'menjars_fets';
tools.push({name: 'Menjars', queries: [
 Q(mp, "Torna els àpats que estan planejats, amb el dia, si és dinar o sopar, el plat i qui el cuina.",
  R(['dia','moment','plat','qui_cuina'], [
  ['2026-10-13','sopar','truita de patates','Núria'],
  ['2026-10-14','dinar','llenties estofades','Òscar'],
  ['2026-10-14','sopar','crema de carbassa','Núria'],
  ['2026-10-15','dinar','arròs amb verdures','Èlia'],
  ['2026-10-16','sopar','pizza casolana','Àngel'],
  ['2026-10-17','dinar','canelons','Òscar'],
  ['2026-10-18','dinar','paella','Núria'],
  ['2026-10-20','sopar','amanida de cigrons','Íngrid'],
  ['2026-10-24','dinar','fideuà','Òscar']])),
 Q(mf, "Torna els àpats que ja s'han fet, amb el dia, si va ser dinar o sopar, el plat, qui el va cuinar i els euros que va costar.",
  R(['dia','moment','plat','qui_ha_cuinat','euros'], [
  ['2026-09-27','dinar','escudella','Òscar',9],
  ['2026-10-01','sopar','pa amb tomàquet i embotit','Àngel',6],
  ['2026-10-04','dinar','canelons','Núria',14],
  ['2026-10-07','sopar','truita de patates','Íngrid',5],
  ['2026-10-09','dinar','mongetes amb botifarra','Òscar',11],
  ['2026-10-10','sopar','pizza casolana','Àngel',8],
  ['2026-10-11','dinar','paella','Núria',22],
  ['2026-10-12','dinar','llenties estofades','Òscar',7],
  ['2026-10-12','sopar','crema de carbassa','Núria',6]]))]});

const ex = [];
const E = (question, props, queries, filter) => ex.push({question, schema: sch(props), queries, filter});
const U = (question, props) => ex.push({question, schema: sch(props), queries: [], filter: null});
const o = (...ks) => ks.map(k => `${k}: .${k}`).join(', ');

// ===== 1 health  P=vp F=vf
{ const P = vp, F = vf;
E("A quina hora té cita en Pau amb l'oculista?", 'hora:s', [P], FI(P, AN(W('qui','pau'), C('metge','oculista')), 'hora: .hora'));
E("On he d'anar per la visita d'en Òscar al cardiòleg?", 'lloc:s', [P], FI(P, AN(W('qui','òscar'), C('metge','cardiòleg')), 'lloc: .lloc'));
E("Què va sortir de la visita de la Núria a la dermatòloga?", 'resultat:s', [F], FI(F, AN(W('qui','núria'), C('metge','dermat')), 'resultat: .resultat'));
E("Quant va costar el cardiòleg d'en Òscar?", 'euros:n', [F], FI(F, AN(W('qui','òscar'), C('metge','cardi')), 'euros: .euros'));
E("Quin dia li toca la dermatòloga a l'Èlia?", 'dia:d', [P], FI(P, AN(W('qui','èlia'), C('metge','dermat')), 'dia: .data'));
E("L'Úrsula ha de repetir la visita de fisioterapeuta?", 'ha_de_repetir:b', [F], FI(F, AN(W('qui','úrsula'), C('metge','fisio')), 'ha_de_repetir: ((.resultat | ascii_downcase) == "cal repetir")'));
E("Amb quin especialista té hora en Pau el 22 d'octubre?", 'especialista:s', [P], FI(P, AN(W('qui','pau'), DE('2026-10-22')), 'especialista: .metge'));
E("Quantes visites hi ha apuntades per anar-hi?", 'total:i', [P], CT('total', P));
E("Quantes vegades hem anat al metge fins ara?", 'total:i', [F], CT('total', F));
E("Quantes visites li queden a l'Àngel?", 'total:i', [P], CT('total', P, W('qui','àngel')));
E("Quantes vegades ha anat en Pau al metge?", 'total:i', [F], CT('total', F, W('qui','pau')));
E("Quant ens hem gastat en metges?", 'euros:n', [F], SM('euros', F, 'euros'));
E("Quant ha pagat la Núria de visites?", 'euros:n', [F], SM('euros', F, 'euros', W('qui','núria')));
E("Quant costen de mitjana les visites que no són gratis?", 'mitjana:n', [F], AV('mitjana', F, 'euros', '.euros > 0'));
E("Quants euros ens han costat les visites d'aquest mes?", 'euros:n', [F], SM('euros', F, 'euros', DR('2026-10-01','2026-10-31')));
E("Qui s'ha de tornar a fer mirar?", 'persones:a', [F], LS('persones', F, 'qui', '(.resultat | ascii_downcase) == "cal repetir"'));
E("Amb quins metges ha d'anar l'Èlia?", 'especialistes:a', [P], LS('especialistes', P, 'metge', W('qui','èlia')));
E("Quins especialistes veurem al novembre?", 'especialistes:a', [P], LS('especialistes', P, 'metge', DR('2026-11-01','2026-11-30')));
E("Qui ha anat al metge la setmana passada?", 'persones:a', [F], LS('persones', F, 'qui', DR('2026-10-05','2026-10-11')));
E("Quina és la visita que tenim més a prop?", 'qui:s,dia:d', [P], MN(P, 'data', 'qui: .qui, dia: .data', '.data >= "2026-10-13"'));
E("Quina visita ens ha sortit més cara?", 'metge:s,euros:n', [F], MX(F, 'euros', 'metge: .metge, euros: .euros'));
E("Quan vam anar al metge l'última vegada?", 'dia:d', [F], MX(F, 'data', 'dia: .data', '.data <= "2026-10-13"'));
E("Qui té metge demà?", 'persones:a', [P], LS('persones', P, 'qui', DE('2026-10-14')));
E("Tenim alguna visita divendres que ve?", 'hi_ha_visita:b', [P], EX('hi_ha_visita', P, DE('2026-10-16')));
E("Qui va anar al metge dissabte passat?", 'persona:s', [F], FI(F, DE('2026-10-10'), 'persona: .qui'));
E("Quin metge toca d'aquí a tres dies?", 'metge:s', [P], FI(P, DE('2026-10-16'), 'metge: .metge'));
E("A quina hora i a quin lloc és la visita del traumatòleg?", 'hora:s,lloc:s', [P], FI(P, C('metge','traum'), 'hora: .hora, lloc: .lloc'));
E("Quantes visites hem fet i quant ens han costat?", 'total:i,euros:n', [F], `{total: (.${F} | length), euros: (([.${F}[] | .euros] | add) // 0)}`);
E("Amb quin metge va l'Èlia demà i a quina hora ha de prendre la medicina?", 'metge:s,hora:s', [P, pp], `{metge: (first(.${P}[] | select(${AN(W('qui','èlia'), DE('2026-10-14'))})) | .metge), hora: (first(.${pp}[] | select(${AN(W('qui','èlia'), DE('2026-10-14'))})) | .hora)}`);
U("Quin és el telèfon del dentista?", 'telefon:s');
}
// ===== 2 medicines P=pp F=ps
{ const P = pp, F = ps;
E("A quina hora ha de prendre demà l'Òscar l'enalapril?", 'hora:s', [P], FI(P, AN(W('qui','òscar'), C('medicament','enalapril'), DE('2026-10-14')), 'hora: .hora'));
E("Per què pren l'Èlia l'amoxicil·lina?", 'motiu:s', [P], FI(P, AN(W('qui','èlia'), C('medicament','amoxi')), 'motiu: .motiu'));
E("Quants mil·ligrams d'ibuprofè es va prendre la Núria?", 'mg:n', [F], FI(F, AN(W('qui','núria'), C('medicament','ibuprof')), 'mg: .mg'));
E("Quin medicament li toca a l'Úrsula?", 'medicament:s', [P], FI(P, W('qui','úrsula'), 'medicament: .medicament'));
E("Per què pren la Íngrid l'omeprazol?", 'motiu:s', [P], FI(P, W('qui','íngrid'), 'motiu: .motiu'));
E("Quin dia ha de prendre l'Àngel la vitamina?", 'dia:d', [P], FI(P, W('qui','àngel'), 'dia: .data'));
E("Quantes preses falten?", 'total:i', [P], CT('total', P));
E("Quantes dosis hem pres ja?", 'total:i', [F], CT('total', F));
E("Quantes preses té pendents l'Òscar?", 'total:i', [P], CT('total', P, W('qui','òscar')));
E("Quantes vegades s'ha pres ibuprofè la Núria?", 'total:i', [F], CT('total', F, AN(W('qui','núria'), C('medicament','ibuprof'))));
E("Quants mil·ligrams ha pres en total l'Èlia?", 'mg:n', [F], SM('mg', F, 'mg', W('qui','èlia')));
E("Quants mil·ligrams té de mitjana cada dosi que s'ha pres?", 'mitjana:n', [F], AV('mitjana', F, 'mg'));
E("Quants mg es va prendre l'Òscar en total?", 'mg:n', [F], SM('mg', F, 'mg', W('qui','òscar')));
E("Quants mil·ligrams ens hem pres els últims 7 dies?", 'mg:n', [F], SM('mg', F, 'mg', DR('2026-10-06','2026-10-13')));
E("Qui ha de prendre alguna cosa demà?", 'persones:a', [P], LU('persones', P, 'qui', DE('2026-10-14')));
E("Quins medicaments pren l'Òscar?", 'medicaments:a', [P], LU('medicaments', P, 'medicament', W('qui','òscar')));
E("Què es va prendre la gent dissabte passat?", 'medicaments:a', [F], LU('medicaments', F, 'medicament', DE('2026-10-10')));
E("Qui s'ha pres alguna cosa per la tensió?", 'persones:a', [F], LU('persones', F, 'qui', C('motiu','tensió')));
E("Quina és l'última presa que tenim programada?", 'qui:s,dia:d', [P], MX(P, 'data', 'qui: .qui, dia: .data'));
E("Quina ha estat la dosi més forta?", 'qui:s,medicament:s,mg:n', [F], MX(F, 'mg', 'qui: .qui, medicament: .medicament, mg: .mg'));
E("Quin és el dia més antic que hi ha al registre de preses?", 'dia:d', [F], MN(F, 'data', 'dia: .data'));
E("Hem de prendre alguna cosa avui?", 'hi_ha_presa:b', [P], EX('hi_ha_presa', P, DE('2026-10-13')));
E("Qui es va prendre alguna cosa ahir?", 'persones:a', [F], LU('persones', F, 'qui', DE('2026-10-12')));
E("Quantes preses hi ha la setmana que ve?", 'total:i', [P], CT('total', P, DR('2026-10-19','2026-10-25')));
E("Què ha de prendre l'Úrsula d'aquí a dos dies?", 'medicament:s', [P], FI(P, AN(W('qui','úrsula'), DE('2026-10-15')), 'medicament: .medicament'));
E("Quin medicament es va prendre abans-d'ahir?", 'medicament:s', [F], FI(F, DE('2026-10-11'), 'medicament: .medicament'));
E("A quina hora i per què pren la Núria l'ibuprofè?", 'hora:s,motiu:s', [P], FI(P, AN(W('qui','núria'), C('medicament','ibuprof')), 'hora: .hora, motiu: .motiu'));
E("Quantes preses falten i quantes se n'han fet?", 'pendents:i,fetes:i', [P, F], `{pendents: (.${P} | length), fetes: (.${F} | length)}`);
E("Quantes visites i quantes preses té l'Òscar pendents?", 'visites:i,preses:i', [vp, P], `{visites: ([.${vp}[] | select(${W('qui','òscar')})] | length), preses: ([.${P}[] | select(${W('qui','òscar')})] | length)}`);
U("Quina és la dosi recomanada d'ibuprofè per a un nen?", 'mg:n');
}
// ===== 3 exercise P=sp F=sf
{ const P = sp, F = sf;
E("A quina hora corre la Marta demà?", 'hora:s', [P], FI(P, AN(W('qui','marta'), C('activitat','córrer'), DE('2026-10-14')), 'hora: .hora'));
E("On fa ioga la Laia?", 'lloc:s', [P], FI(P, AN(W('qui','laia'), C('activitat','ioga')), 'lloc: .lloc'));
E("Quin dia surt amb bici en Cesc?", 'dia:d', [P], FI(P, AN(W('qui','cesc'), C('activitat','bici')), 'dia: .data'));
E("Com se li va fer a en Jordi l'últim cop que va córrer?", 'sensacio:s', [F], FI(F, AN(W('qui','jordi'), C('activitat','córrer')), 'sensacio: .sensacio'));
E("Quants minuts va durar el senderisme de l'Àngel?", 'minuts:n', [F], FI(F, W('qui','àngel'), 'minuts: .minuts'));
E("Va ser fàcil el ioga de la Laia del 9 d'octubre?", 'va_ser_facil:b', [F], FI(F, AN(W('qui','laia'), DE('2026-10-09')), 'va_ser_facil: ((.sensacio | ascii_downcase) == "fàcil")'));
E("Quantes sessions hi ha previstes?", 'total:i', [P], CT('total', P));
E("Quantes sessions hem fet ja?", 'total:i', [F], CT('total', F));
E("Quantes vegades ha corregut la Marta?", 'total:i', [F], CT('total', F, AN(W('qui','marta'), C('activitat','córrer'))));
E("Quantes sessions de ioga queden?", 'total:i', [P], CT('total', P, C('activitat','ioga')));
E("Quants minuts d'esport hem fet entre tots?", 'minuts:n', [F], SM('minuts', F, 'minuts'));
E("Quants minuts ha fet la Laia?", 'minuts:n', [F], SM('minuts', F, 'minuts', W('qui','laia')));
E("Quant dura de mitjana cada sessió que hem fet?", 'mitjana:n', [F], AV('mitjana', F, 'minuts'));
E("Quants minuts vam fer la setmana passada?", 'minuts:n', [F], SM('minuts', F, 'minuts', DR('2026-10-05','2026-10-11')));
E("Qui ha acabat esgotat alguna vegada?", 'persones:a', [F], LU('persones', F, 'qui', '(.sensacio | ascii_downcase) == "dur"'));
E("Quines activitats farem aquesta setmana?", 'activitats:a', [P], LS('activitats', P, 'activitat', DR('2026-10-12','2026-10-18')));
E("Qui té prevista alguna sessió de natació?", 'persones:a', [P], LU('persones', P, 'qui', C('activitat','natació')));
E("Què ha fet la Marta fins ara?", 'activitats:a', [F], LU('activitats', F, 'activitat', W('qui','marta')));
E("Quina ha estat la sessió més llarga?", 'qui:s,minuts:n', [F], MX(F, 'minuts', 'qui: .qui, minuts: .minuts'));
E("Quina és la sessió que ve ara?", 'qui:s,activitat:s', [P], MN(P, 'data', 'qui: .qui, activitat: .activitat', '.data >= "2026-10-13"'));
E("Quan va ser l'última sortida?", 'dia:d', [F], MX(F, 'data', 'dia: .data', '.data <= "2026-10-13"'));
E("Qui va fer esport ahir?", 'persona:s', [F], FI(F, DE('2026-10-12'), 'persona: .qui'));
E("Tenim alguna sessió dissabte que ve?", 'hi_ha_sessio:b', [P], EX('hi_ha_sessio', P, DE('2026-10-17')));
E("Què es va fer dissabte passat?", 'activitat:s', [F], FI(F, DE('2026-10-10'), 'activitat: .activitat'));
E("Quantes sessions tenim la setmana que ve?", 'total:i', [P], CT('total', P, DR('2026-10-19','2026-10-25')));
E("Qui fa esport d'aquí a tres dies?", 'persona:s', [P], FI(P, DE('2026-10-16'), 'persona: .qui'));
E("A quina hora i on juga a pàdel la Marta?", 'hora:s,lloc:s', [P], FI(P, AN(W('qui','marta'), C('activitat','pàdel')), 'hora: .hora, lloc: .lloc'));
E("Quantes sessions hem fet i quants minuts sumen?", 'total:i,minuts:n', [F], `{total: (.${F} | length), minuts: (([.${F}[] | .minuts] | add) // 0)}`);
E("Quants símptomes té oberts l'Àngel i quantes sessions té previstes?", 'simptomes:i,sessions:i', [so, P], `{simptomes: ([.${so}[] | select(${W('qui','àngel')})] | length), sessions: ([.${P}[] | select(${W('qui','àngel')})] | length)}`);
U("Quantes calories ha cremat la Marta corrent?", 'calories:n');
}
// ===== 4 symptoms P=so F=sr
{ const P = so, F = sr;
E("Com de fort és la febre de l'Èlia?", 'intensitat:n', [P], FI(P, AN(W('qui','èlia'), C('simptoma','febre')), 'intensitat: .intensitat'));
E("Des de quan té mal d'esquena l'Òscar?", 'dia:d', [P], FI(P, AN(W('qui','òscar'), C('simptoma','esquena')), 'dia: .data_inici'));
E("Cal portar la Íngrid al metge pel vertigen?", 'cal_metge:b', [P], FI(P, W('qui','íngrid'), 'cal_metge: .cal_metge'));
E("Amb què se li va passar el mal de cap a la Núria?", 'remei:s', [F], FI(F, AN(W('qui','núria'), C('simptoma','cap')), 'remei: .remei'));
E("Quan va acabar la febre de l'Úrsula?", 'dia:d', [F], FI(F, AN(W('qui','úrsula'), C('simptoma','febre')), 'dia: .data_fi'));
E("Què li passa ara a en Pau?", 'simptoma:s', [P], FI(P, W('qui','pau'), 'simptoma: .simptoma'));
E("Quants símptomes tenim oberts?", 'total:i', [P], CT('total', P));
E("Quantes coses ja s'han resolt?", 'total:i', [F], CT('total', F));
E("Quants símptomes té ara l'Òscar?", 'total:i', [P], CT('total', P, W('qui','òscar')));
E("Quanta gent ha d'anar al metge?", 'total:i', [P], CT('total', P, '.cal_metge == true'));
E("Quina és la intensitat mitjana del que tenim ara?", 'mitjana:n', [P], AV('mitjana', P, 'intensitat'));
E("Quina intensitat sumen els símptomes de l'Òscar?", 'intensitat:n', [P], SM('intensitat', P, 'intensitat', W('qui','òscar')));
E("Quina intensitat sumen els que cal que vegi un metge?", 'intensitat:n', [P], SM('intensitat', P, 'intensitat', '.cal_metge == true'));
E("Quin és el total d'intensitat de tot el que està obert?", 'intensitat:n', [P], SM('intensitat', P, 'intensitat'));
E("Qui té símptomes que cal mirar-se?", 'persones:a', [P], LS('persones', P, 'qui', '.cal_metge == true'));
E("Quins símptomes va tenir l'Èlia que ja han passat?", 'simptomes:a', [F], LS('simptomes', F, 'simptoma', W('qui','èlia')));
E("Qui s\'ha posat malalt des d\'ahir?", 'persones:a', [P], LS('persones', P, 'qui', '.data_inici >= "2026-10-12"'));
E("Quin és el símptoma més suau?", 'qui:s,simptoma:s', [P], MN(P, 'intensitat', 'qui: .qui, simptoma: .simptoma'));
E("Qui fa més temps que arrossega alguna cosa?", 'qui:s,simptoma:s', [P], MN(P, 'data_inici', 'qui: .qui, simptoma: .simptoma'));
E("Qui es va curar l'últim?", 'qui:s,simptoma:s', [F], MX(F, 'data_fi', 'qui: .qui, simptoma: .simptoma'));
E("Algú s'ha posat malalt avui?", 'hi_ha_nou:b', [P], EX('hi_ha_nou', P, DE('2026-10-13', 'data_inici')));
E("Qui es va posar malalt ahir?", 'persona:s', [P], FI(P, DE('2026-10-12', 'data_inici'), 'persona: .qui'));
E("Quants símptomes han començat els últims 7 dies?", 'total:i', [P], CT('total', P, DR('2026-10-06','2026-10-13','data_inici')));
E("Què es va resoldre dissabte passat?", 'simptoma:s', [F], FI(F, DE('2026-10-10','data_fi'), 'simptoma: .simptoma'));
E("Quins símptomes van començar al setembre?", 'simptomes:a', [F], LS('simptomes', F, 'simptoma', DR('2026-09-01','2026-09-30','data_inici')));
E("Des de quan i amb quina intensitat té mal de coll l'Úrsula?", 'dia:d,intensitat:n', [P], FI(P, AN(W('qui','úrsula'), C('simptoma','coll')), 'dia: .data_inici, intensitat: .intensitat'));
E("Quants símptomes han passat i quants en queden?", 'resolts:i,oberts:i', [P, F], `{resolts: (.${F} | length), oberts: (.${P} | length)}`);
E("Quants símptomes té oberts l'Èlia i quantes vacunes té pendents?", 'simptomes:i,vacunes:i', [P, vpe], `{simptomes: ([.${P}[] | select(${W('qui','èlia')})] | length), vacunes: ([.${vpe}[] | select(${W('qui','èlia')})] | length)}`);
E("Algú s'ha curat aquesta setmana?", 'hi_ha_curats:b', [F], EX('hi_ha_curats', F, DR('2026-10-12','2026-10-18','data_fi')));
U("Quina temperatura té l'Èlia?", 'graus:n');
}
// ===== 5 vaccines P=vpe F=vpo
{ const P = vpe, F = vpo;
E("On s'ha de posar l'Èlia la triple vírica?", 'lloc:s', [P], FI(P, AN(W('qui','èlia'), C('vacuna','vírica')), 'lloc: .lloc'));
E("Quin dia li toca el tètanus a l'Àngel?", 'dia:d', [P], FI(P, AN(W('qui','àngel'), C('vacuna','tètanus')), 'dia: .data'));
E("Quantes dosis té la vacuna de la hepatitis de l'Úrsula?", 'dosis:i', [P], FI(P, W('qui','úrsula'), 'dosis: .dosi'));
E("Va tenir febre l'Èlia amb la triple vírica?", 'va_tenir_febre:b', [F], FI(F, AN(W('qui','èlia'), C('vacuna','vírica')), 'va_tenir_febre: (.reaccio | ascii_downcase | contains("febr"))'));
E("Com li va anar al Pau la meningitis?", 'reaccio:s', [F], FI(F, AN(W('qui','pau'), C('vacuna','mening')), 'reaccio: .reaccio'));
E("Què s'ha de vacunar la Íngrid?", 'vacuna:s', [P], FI(P, W('qui','íngrid'), 'vacuna: .vacuna'));
E("Quantes vacunes falten?", 'total:i', [P], CT('total', P));
E("Quantes se n'han posat?", 'total:i', [F], CT('total', F));
E("Quantes vacunes de la grip tenim pendents?", 'total:i', [P], CT('total', P, C('vacuna','grip')));
E("Quantes vacunes s'ha posat el Pau?", 'total:i', [F], CT('total', F, W('qui','pau')));
E("Quantes dosis queden en total?", 'dosis:i', [P], SM('dosis', P, 'dosi'));
E("Quantes dosis té pendents l'Èlia?", 'dosis:i', [P], SM('dosis', P, 'dosi', W('qui','èlia')));
E("Quantes dosis té de mitjana cada vacuna que falta?", 'mitjana:n', [P], AV('mitjana', P, 'dosi'));
E("Quantes dosis queden per al novembre?", 'dosis:i', [P], SM('dosis', P, 'dosi', DR('2026-11-01','2026-11-30')));
E("Qui s'ha de vacunar de la grip?", 'persones:a', [P], LS('persones', P, 'qui', C('vacuna','grip')));
E("Qui ha tingut alguna molèstia després de la vacuna?", 'persones:a', [F], LU('persones', F, 'qui', '(.reaccio | ascii_downcase) != "cap"'));
E("Quines vacunes té pendents l'Èlia?", 'vacunes:a', [P], LS('vacunes', P, 'vacuna', W('qui','èlia')));
E("Quina és la propera vacuna?", 'qui:s,vacuna:s', [P], MN(P, 'data', 'qui: .qui, vacuna: .vacuna', '.data >= "2026-10-13"'));
E("Quina vacuna és la que queda més lluny?", 'qui:s,vacuna:s', [P], MX(P, 'data', 'qui: .qui, vacuna: .vacuna'));
E("Qui es va posar l'última vacuna?", 'qui:s,vacuna:s', [F], MX(F, 'data', 'qui: .qui, vacuna: .vacuna', '.data <= "2026-10-13"'));
E("Algú es vacuna demà?", 'hi_ha_vacuna:b', [P], EX('hi_ha_vacuna', P, DE('2026-10-14')));
E("Qui es va vacunar dissabte passat?", 'persona:s', [F], FI(F, DE('2026-10-10'), 'persona: .qui'));
E("Quantes vacunes tenim la setmana que ve?", 'total:i', [P], CT('total', P, DR('2026-10-19','2026-10-25')));
E("Qui es va vacunar al setembre?", 'persones:a', [F], LS('persones', F, 'qui', DR('2026-09-01','2026-09-30')));
E("Què toca el 21 d'octubre?", 'vacuna:s', [P], FI(P, DE('2026-10-21'), 'vacuna: .vacuna'));
E("Quan i on es posa el tètanus l'Àngel?", 'dia:d,lloc:s', [P], FI(P, AN(W('qui','àngel'), C('vacuna','tètanus')), 'dia: .data, lloc: .lloc'));
E("Quantes vacunes falten i quantes ja s'han posat?", 'pendents:i,posades:i', [P, F], `{pendents: (.${P} | length), posades: (.${F} | length)}`);
E("Quantes visites i quantes vacunes té pendents l'Èlia?", 'visites:i,vacunes:i', [vp, P], `{visites: ([.${vp}[] | select(${W('qui','èlia')})] | length), vacunes: ([.${P}[] | select(${W('qui','èlia')})] | length)}`);
E("Quanta gent s'ha vacunat els últims 7 dies?", 'total:i', [F], CT('total', F, DR('2026-10-06','2026-10-13')));
U("Quin és el fabricant de la vacuna de la grip?", 'fabricant:s');
}
// ===== 6 meals P=mp F=mf
{ const P = mp, F = mf;
E("Qui farà la paella?", 'qui:s', [P], FI(P, C('plat','paella'), 'qui: .qui_cuina'));
E("Què hi ha per sopar demà?", 'plat:s', [P], FI(P, AN(DE('2026-10-14','dia'), W('moment','sopar')), 'plat: .plat'));
E("Quant va costar la paella?", 'euros:n', [F], FI(F, C('plat','paella'), 'euros: .euros'));
E("Quan farem els canelons?", 'dia:d', [P], FI(P, C('plat','canelons'), 'dia: .dia'));
E("Qui va fer la pizza?", 'qui:s', [F], FI(F, C('plat','pizza'), 'qui: .qui_ha_cuinat'));
E("Què va cuinar l'Òscar ahir?", 'plat:s', [F], FI(F, AN(W('qui_ha_cuinat','òscar'), DE('2026-10-12','dia')), 'plat: .plat'));
E("Què cuina la Íngrid el 20 d'octubre?", 'plat:s', [P], FI(P, AN(W('qui_cuina','íngrid'), DE('2026-10-20','dia')), 'plat: .plat'));
E("Quantes coses hi ha planejades?", 'total:i', [P], CT('total', P));
E("Quants àpats hem fet?", 'total:i', [F], CT('total', F));
E("Quantes vegades ha cuinat l'Òscar?", 'total:i', [F], CT('total', F, W('qui_ha_cuinat','òscar')));
E("Quants sopars queden?", 'total:i', [P], CT('total', P, W('moment','sopar')));
E("Quant hem gastat en menjar?", 'euros:n', [F], SM('euros', F, 'euros'));
E("Quant ha gastat la Núria cuinant?", 'euros:n', [F], SM('euros', F, 'euros', W('qui_ha_cuinat','núria')));
E("Quant ens costa de mitjana cada àpat?", 'mitjana:n', [F], AV('mitjana', F, 'euros'));
E("Quants euros vam gastar la setmana passada?", 'euros:n', [F], SM('euros', F, 'euros', DR('2026-10-05','2026-10-11','dia')));
E("Què mengem aquesta setmana?", 'plats:a', [P], LS('plats', P, 'plat', DR('2026-10-12','2026-10-18','dia')));
E("Qui ha preparat algun sopar?", 'persones:a', [F], LU('persones', F, 'qui_ha_cuinat', W('moment','sopar')));
E("Quins plats fa l'Òscar?", 'plats:a', [P], LS('plats', P, 'plat', W('qui_cuina','òscar')));
E("Quin àpat va sortir més car?", 'plat:s,euros:n', [F], MX(F, 'euros', 'plat: .plat, euros: .euros'));
E("Quin és el proper àpat?", 'plat:s,moment:s', [P], MN(P, 'dia', 'plat: .plat, moment: .moment', '.dia >= "2026-10-13"'));
E("Quin ha estat l'àpat més barat?", 'plat:s,euros:n', [F], MN(F, 'euros', 'plat: .plat, euros: .euros'));
E("Què hi ha per sopar avui?", 'plat:s', [P], FI(P, AN(DE('2026-10-13','dia'), W('moment','sopar')), 'plat: .plat'));
E("Qui va cuinar abans-d'ahir?", 'persona:s', [F], FI(F, DE('2026-10-11','dia'), 'persona: .qui_ha_cuinat'));
E("Hi ha dinar planejat divendres que ve?", 'hi_ha_dinar:b', [P], EX('hi_ha_dinar', P, AN(DE('2026-10-16','dia'), W('moment','dinar'))));
E("Quants àpats farem la setmana que ve?", 'total:i', [P], CT('total', P, DR('2026-10-19','2026-10-25','dia')));
E("Què es va menjar dissabte passat?", 'plat:s', [F], FI(F, DE('2026-10-10','dia'), 'plat: .plat'));
E("Què es cuina demà per dinar i qui ho fa?", 'plat:s,qui:s', [P], FI(P, AN(DE('2026-10-14','dia'), W('moment','dinar')), 'plat: .plat, qui: .qui_cuina'));
E("Quants àpats hem fet i quants en queden?", 'fets:i,previstos:i', [P, F], `{fets: (.${F} | length), previstos: (.${P} | length)}`);
E("Quant ha gastat la Núria en menjar i quantes pastilles té per prendre?", 'euros:n,preses:i', [F, pp], `{euros: (([.${F}[] | select(${W('qui_ha_cuinat','núria')}) | .euros] | add) // 0), preses: ([.${pp}[] | select(${W('qui','núria')})] | length)}`);
U("Quantes calories té la paella?", 'calories:n');
}

// ---------- verify
const prelude = 'def ascii_downcase: explode | map(if (. >= 65 and . <= 90) or (. >= 192 and . <= 222 and . != 215) then . + 32 else . end) | implode; ';
const kept = []; let dropped = 0;
ex.forEach((e, idx) => {
  if (e.filter === null) { kept.push(e); return; }
  const input = {}; for (const q of e.queries) input[q] = data[q];
  const r = spawnSync('jq', ['-c', prelude + e.filter], {input: JSON.stringify(input), encoding: 'utf8'});
  let ok = r.status === 0 && r.stdout.trim().split('\n').length === 1 && r.stdout.trim() !== '';
  let out; if (ok) { out = JSON.parse(r.stdout); const ks = Object.keys(e.schema.properties).sort().join(); ok = out && typeof out === 'object' && !Array.isArray(out) && Object.keys(out).sort().join() === ks && Object.values(out).every(v => v !== null);
    if (ok) for (const [k, p] of Object.entries(e.schema.properties)) { const v = out[k]; const t = p.type; if (t==='string'&&typeof v!=='string' || t==='number'&&typeof v!=='number' || t==='integer'&&!Number.isInteger(v) || t==='boolean'&&typeof v!=='boolean' || t==='array'&&!Array.isArray(v)) ok = false; } }
  console.log((ok ? 'OK  ' : 'FAIL') + ' ' + (idx+1) + ' ' + e.question + '  =>  ' + (r.stdout.trim() || r.stderr.trim()));
  if (ok) kept.push(e); else dropped++;
});
const out = {date: DATE, tools, examples: kept};
fs.writeFileSync(__dirname + '/t39.json', JSON.stringify(out, null, 1));
console.log('kept', kept.length, 'dropped', dropped, 'total', ex.length);
