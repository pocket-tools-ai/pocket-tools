const fs = require('fs');
const { execFileSync } = require('child_process');
const DATE = '2026-08-25';
const Q = {
  R: 'reserves_acampada', F: 'feines_manteniment', V: 'vendes_botiga',
  I: 'inscripcions_activitats', L: 'lloguers_equip', T: 'torns_personal',
};
const data = {
  R: ['client','tipus','entrada','nits','euros','pagat',[
    ['Marta Puig','tenda','2026-08-14',3,66,true],
    ['Jordi Vilà','caravana','2026-08-20',7,245,true],
    ['Mercè Ferrer','autocaravana','2026-08-24',4,160,false],
    ['Oriol Serra','bungalou','2026-08-26',5,450,false],
    ['Núria Costa','tenda','2026-08-27',2,44,true],
    ['Pau Mas','caravana','2026-08-30',10,350,false],
    ['Gemma Roca','bungalou','2026-09-02',3,270,true],
    ['Joan Pons','tenda','2026-09-05',6,132,false],
    ['Sílvia Camps','autocaravana','2026-07-28',8,320,true],
    ['Marc Soler','tenda','2026-08-22',4,88,true],
    ['Laia Fabra','caravana','2026-09-12',5,175,false]]],
  F: ['feina','qui_ho_fa','hores','urgent','data_limit','feta',[
    ['Pintar la tanca','Raül Bosch',6,false,'2026-09-10',false],
    ['Arreglar la dutxa 3','Mercè Pla',2,true,'2026-08-25',false],
    ['Podar els til·lers','Raül Bosch',8,false,'2026-08-18',true],
    ['Canviar les bombetes del passadís','Joel Vidal',1,false,'2026-08-27',false],
    ['Netejar la piscina','Sílvia Camps',3,true,'2026-08-26',false],
    ['Revisar els extintors','Joel Vidal',1.5,true,'2026-08-30',false],
    ['Reparar la barrera d\'entrada','Pere Nadal',5,true,'2026-08-12',true],
    ['Segar la gespa del jardí','Raül Bosch',4,false,'2026-08-23',true],
    ['Revisar el tub de la cuina','Mercè Pla',2.5,false,'2026-09-03',false],
    ['Pintar la sala d\'activitats','Sílvia Camps',12,false,'2026-09-20',false],
    ['Desembussar la pica','Pere Nadal',1,true,'2026-08-24',true]]],
  V: ['producte','categoria','unitats','euros','data','venedor',[
    ['Gelat de maduixa','menjar',12,30,'2026-08-25','Laia'],
    ['Samarreta del càmping','roba',3,45,'2026-08-24','Pere'],
    ['Aigua d\'1,5 litres','begudes',40,40,'2026-08-23','Laia'],
    ['Clauer de fusta','souvenirs',8,28,'2026-08-20','Núria'],
    ['Cervesa artesana','begudes',24,72,'2026-08-22','Pere'],
    ['Pa de pagès','menjar',15,37.5,'2026-08-25','Laia'],
    ['Gorra','roba',5,60,'2026-08-14','Núria'],
    ['Postal','souvenirs',30,36,'2026-08-10','Laia'],
    ['Refresc de llimona','begudes',36,54,'2026-08-18','Pere'],
    ['Fruita de temporada','menjar',20,48,'2026-07-30','Núria'],
    ['Mocador','roba',4,32,'2026-07-22','Laia'],
    ['Mel de la comarca','souvenirs',6,54,'2026-08-24','Pere']]],
  I: ['activitat','participant','euros','data','confirmat','acompanyants',[
    ['Caiac al riu','Júlia Marsal',18,'2026-08-27',true,['Pol','Mireia']],
    ['Excursió al Montseny','Pol Ribes',12,'2026-08-29',true,['Anna']],
    ['Taller de ceràmica','Anna Vidal',25,'2026-08-26',false,[]],
    ['Caiac al riu','Hug Torrent',18,'2026-09-02',false,['Núria','Marc','Pol']],
    ['Tir amb arc','Mireia Sala',10,'2026-08-24',true,['Júlia']],
    ['Excursió al Montseny','Núria Casals',12,'2026-08-22',true,[]],
    ['Taller de ceràmica','Marc Pujol',25,'2026-09-05',true,['Hug']],
    ['Tir amb arc','Pol Ribes',10,'2026-08-19',true,['Anna','Hug']],
    ['Sessió d\'estrelles','Júlia Marsal',8,'2026-08-28',false,['Pol']],
    ['Sessió d\'estrelles','Anna Vidal',8,'2026-07-30',true,[]],
    ['Caiac al riu','Mireia Sala',18,'2026-09-14',true,['Anna']]]],
  L: ['equip','qui_ho_lloga','data_sortida','tornat','fianca','euros_lloguer',[
    ['Caiac doble','Hug Torrent','2026-08-20',false,50,30],
    ['Bicicleta de muntanya','Marta Puig','2026-08-22',true,40,15],
    ['Tenda de 4 places','Joan Pons','2026-08-10',true,60,20],
    ['Bastons de trekking','Núria Costa','2026-08-24',false,20,5],
    ['Paddle surf','Pol Ribes','2026-08-25',false,80,35],
    ['Bicicleta de muntanya','Laia Fabra','2026-08-18',false,40,15],
    ['Cadira de camp','Pau Mas','2026-08-05',true,10,3],
    ['Caiac doble','Sílvia Camps','2026-07-30',true,50,30],
    ['Paddle surf','Marc Soler','2026-08-23',true,80,35],
    ['Tenda de 4 places','Anna Vidal','2026-08-21',false,60,20],
    ['Bastons de trekking','Raül Bosch','2026-08-12',true,20,5]]],
  T: ['qui','lloc','data','hores','euros_hora','nocturn',[
    ['Laia Fabra','recepció','2026-08-25',8,12,false],
    ['Pere Nadal','bar','2026-08-25',6,11,true],
    ['Núria Costa','piscina','2026-08-24',7,10.5,false],
    ['Raül Bosch','neteja','2026-08-26',5,10,false],
    ['Sílvia Camps','recepció','2026-08-26',8,12,true],
    ['Joel Vidal','bar','2026-08-27',6,11,true],
    ['Laia Fabra','recepció','2026-08-28',8,12,false],
    ['Mercè Pla','piscina','2026-08-30',7,10.5,false],
    ['Pere Nadal','neteja','2026-09-02',5,10,false],
    ['Núria Costa','bar','2026-09-04',6,11,true],
    ['Joel Vidal','piscina','2026-08-19',7,10.5,false],
    ['Raül Bosch','recepció','2026-08-21',8,12,false]]],
};
const recs = {};
for (const k in data) {
  const d = data[k]; const names = d.slice(0, 6); const rows = d[6];
  recs[k] = rows.map(r => Object.fromEntries(names.map((n, i) => [n, r[i]])));
}
const desc = {
  R: 'Les reserves del càmping: client, tipus d\'allotjament (tenda, caravana, autocaravana o bungalou), data d\'entrada, nits, euros que costa la reserva i si ja està pagada.',
  F: 'Les feines de manteniment: la feina, qui la fa, hores que porta, si és urgent, la data límit i si ja està feta.',
  V: 'Les vendes de la botiga: producte, categoria, unitats venudes, euros que ha portat la venda, data i qui ha venut.',
  I: 'Les inscripcions a activitats: activitat, participant, euros que costa, data, si està confirmada i la llista d\'acompanyants.',
  L: 'Els lloguers d\'equip: equip, qui el lloga, data de sortida, si ja s\'ha tornat, fiança en euros i euros del lloguer.',
  T: 'Els torns del personal: qui el fa, lloc, data, hores, euros per hora i si és un torn de nit.',
};
const names = { R: 'Reserves del càmping', F: 'Feines de manteniment', V: 'Vendes de la botiga', I: 'Inscripcions a activitats', L: 'Lloguer d\'equips', T: 'Torns del personal' };
const TY = { s: {type:'string'}, n: {type:'number'}, i: {type:'integer'}, b: {type:'boolean'}, a: {type:'array', items:{type:'string'}}, d: {type:'string', description:'AAAA-MM-DD'} };
const ex = [];
function E(question, props, qs, filter) {
  const properties = {}; for (const p in props) properties[p] = TY[props[p]];
  const schema = { type:'object', properties, required:Object.keys(props) };
  let f = filter; if (f !== null) for (const k in Q) f = f.split('@'+k).join('.'+Q[k]);
  ex.push({ question, schema, queries: qs.map(k => Q[k]), filter: f });
}
const U = (q) => E(q, {}, [], null);
const W = ['2026-08-24','2026-08-30'], NW = ['2026-08-31','2026-09-06'], LW = ['2026-08-17','2026-08-23'], MO = ['2026-08-01','2026-08-31'], LM = ['2026-07-01','2026-07-31'], L7 = ['2026-08-18','2026-08-25'];
const rng = (f, r) => `${f} >= "${r[0]}" and ${f} <= "${r[1]}"`;
const nm = (f, v) => `(${f} | ascii_downcase) == "${v}"`;
const one = (k, cond, out) => `first(@${k}[] | select(${cond})) | {${out}}`;
const cnt = (k, cond) => `{total: ([@${k}[] | select(${cond})] | length)}`;
const sum = (k, cond, fld, key) => `{${key}: (([@${k}[] | select(${cond}) | .${fld}] | add) // 0)}`;

// ---------- T1 reserves
{
  const R='R';
  E("Quants euros paga la Núria Costa?", {euros:'n'}, [R], one(R, nm('.client','núria costa'), 'euros: .euros'));
  E("Quin dia arriba en Pau Mas?", {data:'d'}, [R], one(R, nm('.client','pau mas'), 'data: .entrada'));
  E("Quina mena d'allotjament ha triat la Sílvia?", {tipus:'s'}, [R], one(R, '.client | ascii_downcase | contains("sílvia")', 'tipus: .tipus'));
  E("L'Oriol ja ha pagat?", {ha_pagat:'b'}, [R], one(R, '.client | ascii_downcase | contains("oriol")', 'ha_pagat: .pagat'));
  E("Qui arriba demà?", {client:'s'}, [R], one(R, '.entrada == "2026-08-26"', 'client: .client'));
  E("Quantes nits es queda la Gemma?", {nits:'i'}, [R], one(R, '.client | ascii_downcase | contains("gemma")', 'nits: .nits'));
  E("Quantes reserves tenim en total?", {total:'i'}, [R], '{total: (@R | length)}');
  E("Quantes no han pagat encara?", {total:'i'}, [R], cnt(R, '.pagat | not'));
  E("Quantes tendes hi ha reservades?", {total:'i'}, [R], cnt(R, nm('.tipus','tenda')));
  E("Quantes reserves no són de tenda?", {total:'i'}, [R], cnt(R, '(.tipus | ascii_downcase) != "tenda"'));
  E("Quants diners entraran quan tothom hagi pagat?", {euros:'n'}, [R], sum(R, 'true', 'euros', 'euros'));
  E("Quant ens falta per cobrar?", {euros:'n'}, [R], sum(R, '.pagat | not', 'euros', 'euros'));
  E("Quantes nits sumen entre totes les caravanes?", {nits:'i'}, [R], sum(R, nm('.tipus','caravana'), 'nits', 'nits'));
  E("Quant puja de mitjana cada reserva?", {euros:'n'}, [R], '{euros: ([@R[] | .euros] | add / length)}');
  E("Qui no ha pagat?", {noms:'a'}, [R], '{noms: [@R[] | select(.pagat | not) | .client]}');
  E("De qui són els bungalous?", {noms:'a'}, [R], `{noms: [@R[] | select(${nm('.tipus','bungalou')}) | .client]}`);
  E("Qui té reserves de més de 200 euros?", {noms:'a'}, [R], '{noms: [@R[] | select(.euros > 200) | .client]}');
  E("Quines tendes encara no estan pagades?", {noms:'a'}, [R], `{noms: [@R[] | select(${nm('.tipus','tenda')} and (.pagat | not)) | .client]}`);
  E("Quina és la reserva més cara i de qui és?", {client:'s', euros:'n'}, [R], '@R | max_by(.euros) | {client: .client, euros: .euros}');
  E("Qui es queda menys nits i quantes?", {client:'s', nits:'i'}, [R], '@R | min_by(.nits) | {client: .client, nits: .nits}');
  E("Qui és el pròxim a arribar i quin dia?", {client:'s', data:'d'}, [R], '[@R[] | select(.entrada >= "2026-08-25")] | min_by(.entrada) | {client: .client, data: .entrada}');
  E("Qui va arribar l'últim?", {client:'s'}, [R], '[@R[] | select(.entrada <= "2026-08-25")] | max_by(.entrada) | {client: .client}');
  E("Quants arriben aquesta setmana?", {total:'i'}, [R], cnt(R, rng('.entrada', W)));
  E("Quants diners sumen les reserves de la setmana que ve?", {euros:'n'}, [R], sum(R, rng('.entrada', NW), 'euros', 'euros'));
  E("Quantes reserves van començar la setmana passada?", {total:'i'}, [R], cnt(R, rng('.entrada', LW)));
  E("Quant van deixar els que van arribar el mes passat?", {euros:'n'}, [R], sum(R, rng('.entrada', LM), 'euros', 'euros'));
  E("Quantes reserves hi ha aquest mes?", {total:'i'}, [R], cnt(R, rng('.entrada', MO)));
  E("Quants n'han arribat els últims 7 dies?", {total:'i'}, [R], cnt(R, rng('.entrada', L7)));
  E("Quantes reserves hi ha i quant sumen?", {total:'i', euros:'n'}, [R], '{total: (@R | length), euros: (([@R[] | .euros] | add) // 0)}');
  E("Quant hem facturat entre càmping i botiga?", {euros:'n'}, [R,'V'], '{euros: ((([@R[] | .euros] | add) // 0) + (([@V[] | .euros] | add) // 0))}');
  U("Quants nens hi ha al càmping?");
  U("Quin temps farà aquest cap de setmana?");
}
// ---------- T2 feines
{
  const F='F';
  E("Quin dia s'ha d'acabar de pintar la tanca?", {data:'d'}, [F], one(F, '.feina | ascii_downcase | contains("tanca")', 'data: .data_limit'));
  E("Qui s'encarrega de la barrera?", {qui:'s'}, [F], one(F, '.feina | ascii_downcase | contains("barrera")', 'qui: .qui_ho_fa'));
  E("Quantes hores porta desembussar la pica?", {hores:'n'}, [F], one(F, '.feina | ascii_downcase | contains("pica")', 'hores: .hores'));
  E("La neteja de la piscina és urgent?", {urgent:'b'}, [F], one(F, '.feina | ascii_downcase | contains("piscina")', 'urgent: .urgent'));
  E("Ja s'han podat els til·lers?", {feta:'b'}, [F], one(F, '.feina | ascii_downcase | contains("til·lers")', 'feta: .feta'));
  E("Què s'ha de fer avui?", {feina:'s'}, [F], one(F, '.data_limit == "2026-08-25"', 'feina: .feina'));
  E("Què caduca demà?", {feina:'s'}, [F], one(F, '.data_limit == "2026-08-26"', 'feina: .feina'));
  E("Quantes feines hi ha apuntades?", {total:'i'}, [F], '{total: (@F | length)}');
  E("Quantes encara no s'han fet?", {total:'i'}, [F], cnt(F, '.feta | not'));
  E("Quantes urgents hi ha?", {total:'i'}, [F], cnt(F, '.urgent'));
  E("Quantes no són urgents?", {total:'i'}, [F], cnt(F, '.urgent | not'));
  E("Quantes feines té en Raül Bosch?", {total:'i'}, [F], cnt(F, nm('.qui_ho_fa','raül bosch')));
  E("Quantes hores queden pendents en total?", {hores:'n'}, [F], sum(F, '.feta | not', 'hores', 'hores'));
  E("Quant sumen els urgents?", {hores:'n'}, [F], sum(F, '.urgent', 'hores', 'hores'));
  E("Quantes hores hi dedica la Sílvia?", {hores:'n'}, [F], sum(F, '.qui_ho_fa | ascii_downcase | contains("sílvia")', 'hores', 'hores'));
  E("Quantes hores s'han treballat ja?", {hores:'n'}, [F], sum(F, '.feta', 'hores', 'hores'));
  E("Quantes hores porta una feina de mitjana?", {hores:'n'}, [F], '{hores: ([@F[] | .hores] | add / length)}');
  E("Què em queda per fer?", {feines:'a'}, [F], '{feines: [@F[] | select(.feta | not) | .feina]}');
  E("Quines feines que no són urgents encara no s'han fet?", {feines:'a'}, [F], '{feines: [@F[] | select((.urgent | not) and (.feta | not)) | .feina]}');
  E("Què ha de fer en Joel?", {feines:'a'}, [F], `{feines: [@F[] | select(${nm('.qui_ho_fa','joel vidal')}) | .feina]}`);
  E("Quines feines passen de 4 hores?", {feines:'a'}, [F], '{feines: [@F[] | select(.hores > 4) | .feina]}');
  E("Quina és la feina més llarga i quantes hores té?", {feina:'s', hores:'n'}, [F], '@F | max_by(.hores) | {feina: .feina, hores: .hores}');
  E("Quina feina urgent porta més hores i quantes?", {feina:'s', hores:'n'}, [F], '[@F[] | select(.urgent)] | max_by(.hores) | {feina: .feina, hores: .hores}');
  E("Quina feina pendent caduca primer i quin dia?", {feina:'s', data:'d'}, [F], '[@F[] | select(.feta | not)] | min_by(.data_limit) | {feina: .feina, data: .data_limit}');
  E("Quina feina pendent té el termini més lluny?", {feina:'s', data:'d'}, [F], '[@F[] | select(.feta | not)] | max_by(.data_limit) | {feina: .feina, data: .data_limit}');
  E("Quantes feines tenen termini aquesta setmana?", {total:'i'}, [F], cnt(F, rng('.data_limit', W)));
  E("Quantes hores sumen les feines de la setmana que ve?", {hores:'n'}, [F], sum(F, rng('.data_limit', NW), 'hores', 'hores'));
  E("Quantes hores sumen les feines d'aquest mes?", {hores:'n'}, [F], sum(F, rng('.data_limit', MO), 'hores', 'hores'));
  E("Quantes hores tenien de termini la setmana passada?", {hores:'n'}, [F], sum(F, rng('.data_limit', LW), 'hores', 'hores'));
  E("Quantes feines van caducar els últims 7 dies?", {total:'i'}, [F], cnt(F, rng('.data_limit', L7)));
  E("Quantes feines hi ha pendents i quantes hores sumen?", {total:'i', hores:'n'}, [F], '{total: ([@F[] | select(.feta | not)] | length), hores: (([@F[] | select(.feta | not) | .hores] | add) // 0)}');
  E("Quantes hores té en Raül entre feines i torns?", {hores_feines:'n', hores_torns:'n'}, ['F','T'], `{hores_feines: (([@F[] | select(${nm('.qui_ho_fa','raül bosch')}) | .hores] | add) // 0), hores_torns: (([@T[] | select(${nm('.qui','raül bosch')}) | .hores] | add) // 0)}`);
  U("Quant costa el material de la tanca?");
  U("Qui va manar fer la feina de la piscina?");
}
// ---------- T3 vendes
{
  const V='V';
  E("Quant vam cobrar per les gorres?", {euros:'n'}, [V], one(V, '.producte | ascii_downcase | contains("gorra")', 'euros: .euros'));
  E("Quin dia vam vendre els clauers?", {data:'d'}, [V], one(V, '.producte | ascii_downcase | contains("clauer")', 'data: .data'));
  E("Qui va vendre la cervesa?", {venedor:'s'}, [V], one(V, '.producte | ascii_downcase | contains("cervesa")', 'venedor: .venedor'));
  E("Quantes postals en van sortir?", {unitats:'i'}, [V], one(V, '.producte | ascii_downcase | contains("postal")', 'unitats: .unitats'));
  E("De quin tipus és el pa de pagès?", {categoria:'s'}, [V], one(V, '.producte | ascii_downcase | contains("pa de pagès")', 'categoria: .categoria'));
  E("Què es va vendre ahir?", {productes:'a'}, [V], '{productes: [@V[] | select(.data == "2026-08-24") | .producte]}');
  E("Què hem venut avui?", {productes:'a'}, [V], '{productes: [@V[] | select(.data == "2026-08-25") | .producte]}');
  E("Quantes vendes tenim apuntades?", {total:'i'}, [V], '{total: (@V | length)}');
  E("Quantes vendes no són de begudes?", {total:'i'}, [V], cnt(V, '(.categoria | ascii_downcase) != "begudes"'));
  E("Quantes vendes ha fet la Laia?", {total:'i'}, [V], cnt(V, nm('.venedor','laia')));
  E("Quantes vendes no són de la Laia?", {total:'i'}, [V], cnt(V, '(.venedor | ascii_downcase) != "laia"'));
  E("Quant ha entrat per vendes?", {euros:'n'}, [V], sum(V, 'true', 'euros', 'euros'));
  E("Quantes unitats hem despatxat en total?", {unitats:'i'}, [V], sum(V, 'true', 'unitats', 'unitats'));
  E("Quant han portat les begudes?", {euros:'n'}, [V], sum(V, nm('.categoria','begudes'), 'euros', 'euros'));
  E("Quantes peces de roba hem venut?", {unitats:'i'}, [V], sum(V, nm('.categoria','roba'), 'unitats', 'unitats'));
  E("Quant ha cobrat la Núria?", {euros:'n'}, [V], sum(V, nm('.venedor','núria'), 'euros', 'euros'));
  E("Quin és l'import mitjà d'una venda?", {euros:'n'}, [V], '{euros: ([@V[] | .euros] | add / length)}');
  E("Què hem venut que no sigui menjar ni beguda?", {productes:'a'}, [V], '{productes: [@V[] | select((.categoria | ascii_downcase) != "menjar" and (.categoria | ascii_downcase) != "begudes") | .producte]}');
  E("Què ha venut la Laia?", {productes:'a'}, [V], `{productes: [@V[] | select(${nm('.venedor','laia')}) | .producte]}`);
  E("Quines vendes passen dels 50 euros?", {productes:'a'}, [V], '{productes: [@V[] | select(.euros > 50) | .producte]}');
  E("Quina venda ha portat més diners i quants?", {producte:'s', euros:'n'}, [V], '@V | max_by(.euros) | {producte: .producte, euros: .euros}');
  E("Quin producte ha sortit menys i quantes unitats?", {producte:'s', unitats:'i'}, [V], '@V | min_by(.unitats) | {producte: .producte, unitats: .unitats}');
  E("Quina és la venda més antiga i quin dia va ser?", {producte:'s', data:'d'}, [V], '@V | min_by(.data) | {producte: .producte, data: .data}');
  E("Quantes vendes hi ha aquesta setmana?", {total:'i'}, [V], cnt(V, rng('.data', W)));
  E("Quant hem ingressat aquesta setmana?", {euros:'n'}, [V], sum(V, rng('.data', W), 'euros', 'euros'));
  E("Quant va entrar la setmana passada?", {euros:'n'}, [V], sum(V, rng('.data', LW), 'euros', 'euros'));
  E("Quantes vendes vam fer el mes passat?", {total:'i'}, [V], cnt(V, rng('.data', LM)));
  E("Quantes unitats hem venut els últims 7 dies?", {unitats:'i'}, [V], sum(V, rng('.data', L7), 'unitats', 'unitats'));
  E("Quant hem ingressat aquest mes?", {euros:'n'}, [V], sum(V, rng('.data', MO), 'euros', 'euros'));
  E("Quant hem ingressat i quantes unitats hem venut?", {euros:'n', unitats:'i'}, [V], '{euros: (([@V[] | .euros] | add) // 0), unitats: (([@V[] | .unitats] | add) // 0)}');
  E("Quants torns té la Laia Fabra i quantes vendes ha fet?", {torns:'i', vendes:'i'}, ['T','V'], `{torns: ([@T[] | select(${nm('.qui','laia fabra')})] | length), vendes: ([@V[] | select(${nm('.venedor','laia')})] | length)}`);
  U("Quin benefici ens ha deixat la botiga?");
  U("Quanta gent ha comprat gelat?");
}
// ---------- T4 inscripcions
{
  const I='I';
  E("Quin dia fa el caiac en Hug?", {data:'d'}, [I], one(I, `${nm('.participant','hug torrent')}`, 'data: .data'));
  E("Quant val el taller de ceràmica?", {euros:'n'}, [I], one(I, '.activitat | ascii_downcase | contains("ceràmica")', 'euros: .euros'));
  E("A què s'apunta la Núria Casals?", {activitat:'s'}, [I], one(I, nm('.participant','núria casals'), 'activitat: .activitat'));
  E("Està confirmat en Hug?", {confirmat:'b'}, [I], one(I, nm('.participant','hug torrent'), 'confirmat: .confirmat'));
  E("Amb quanta gent ve en Hug Torrent?", {persones:'i'}, [I], one(I, nm('.participant','hug torrent'), 'persones: (.acompanyants | length)'));
  E("Amb qui va a l'excursió en Pol?", {noms:'a'}, [I], one(I, `${nm('.participant','pol ribes')} and (.activitat | ascii_downcase | contains("excursió"))`, 'noms: .acompanyants'));
  E("Què hi ha demà?", {activitat:'s'}, [I], one(I, '.data == "2026-08-26"', 'activitat: .activitat'));
  E("Qui s'apunta a la sessió del 28?", {participant:'s'}, [I], one(I, '.data == "2026-08-28"', 'participant: .participant'));
  E("Quantes inscripcions hi ha?", {total:'i'}, [I], '{total: (@I | length)}');
  E("Quantes encara no estan confirmades?", {total:'i'}, [I], cnt(I, '.confirmat | not'));
  E("Quantes inscripcions no són de caiac?", {total:'i'}, [I], cnt(I, '(.activitat | ascii_downcase | contains("caiac")) | not'));
  E("Quanta gent hi ha apuntada al caiac?", {total:'i'}, [I], cnt(I, '.activitat | ascii_downcase | contains("caiac")'));
  E("Quant sumen els caiacs?", {euros:'n'}, [I], sum(I, '.activitat | ascii_downcase | contains("caiac")', 'euros', 'euros'));
  E("Quants diners hem de cobrar en total?", {euros:'n'}, [I], sum(I, 'true', 'euros', 'euros'));
  E("Quant ens falta confirmar?", {euros:'n'}, [I], sum(I, '.confirmat | not', 'euros', 'euros'));
  E("Quant ha de pagar la Júlia Marsal en total?", {euros:'n'}, [I], sum(I, nm('.participant','júlia marsal'), 'euros', 'euros'));
  E("Quants acompanyants hi ha en total?", {total:'i'}, [I], '{total: (([@I[] | .acompanyants | length] | add) // 0)}');
  E("Quin preu mitjà té una activitat?", {euros:'n'}, [I], '{euros: ([@I[] | .euros] | add / length)}');
  E("Qui encara no ha confirmat?", {noms:'a'}, [I], '{noms: [@I[] | select(.confirmat | not) | .participant]}');
  E("Qui ve amb en Pol?", {noms:'a'}, [I], '{noms: ([@I[] | select(any(.acompanyants[]; ascii_downcase == "pol")) | .participant] | unique)}');
  E("Qui s'apunta al tir amb arc?", {noms:'a'}, [I], '{noms: [@I[] | select(.activitat | ascii_downcase | contains("tir amb arc")) | .participant]}');
  E("Quines activitats costen més de 15 euros?", {activitats:'a'}, [I], '{activitats: ([@I[] | select(.euros > 15) | .activitat] | unique)}');
  E("Quina activitat és la més cara i quant val?", {activitat:'s', euros:'n'}, [I], '@I | max_by(.euros) | {activitat: .activitat, euros: .euros}');
  E("Quina és la propera activitat i quin dia és?", {activitat:'s', data:'d'}, [I], '[@I[] | select(.data >= "2026-08-25")] | min_by(.data) | {activitat: .activitat, data: .data}');
  E("Quina inscripció té la data més llunyana i de qui és?", {activitat:'s', participant:'s'}, [I], '@I | max_by(.data) | {activitat: .activitat, participant: .participant}');
  E("Qui va fer l'última activitat abans d'avui i quina?", {participant:'s', activitat:'s'}, [I], '[@I[] | select(.data <= "2026-08-25")] | max_by(.data) | {participant: .participant, activitat: .activitat}');
  E("Quantes activitats hi ha aquesta setmana?", {total:'i'}, [I], cnt(I, rng('.data', W)));
  E("Quants diners sumen les activitats de la setmana que ve?", {euros:'n'}, [I], sum(I, rng('.data', NW), 'euros', 'euros'));
  E("Quantes n'hi va haver la setmana passada?", {total:'i'}, [I], cnt(I, rng('.data', LW)));
  E("Quant va ingressar el mes passat?", {euros:'n'}, [I], sum(I, rng('.data', LM), 'euros', 'euros'));
  E("Quantes activitats hi ha aquest mes?", {total:'i'}, [I], cnt(I, rng('.data', MO)));
  E("Quantes inscripcions hi ha i quantes sense confirmar?", {total:'i', pendents:'i'}, [I], '{total: (@I | length), pendents: ([@I[] | select(.confirmat | not)] | length)}');
  E("Quants diners té en joc en Pol entre activitats i fiances?", {activitats:'n', fiances:'n'}, ['I','L'], `{activitats: (([@I[] | select(${nm('.participant','pol ribes')}) | .euros] | add) // 0), fiances: (([@L[] | select(${nm('.qui_ho_lloga','pol ribes')}) | .fianca] | add) // 0)}`);
  U("Hi ha prou monitors per al caiac?");
}
// ---------- T5 lloguers
{
  const L='L';
  E("Quina fiança va deixar en Pol?", {fianca:'n'}, [L], one(L, '.qui_ho_lloga | ascii_downcase | contains("pol")', 'fianca: .fianca'));
  E("Quan es va emportar la tenda en Joan?", {data:'d'}, [L], one(L, nm('.qui_ho_lloga','joan pons'), 'data: .data_sortida'));
  E("Què s'ha endut la Núria?", {equip:'s'}, [L], one(L, '.qui_ho_lloga | ascii_downcase | contains("núria")', 'equip: .equip'));
  E("Ja ha tornat el caiac l'Hug?", {tornat:'b'}, [L], one(L, nm('.qui_ho_lloga','hug torrent'), 'tornat: .tornat'));
  E("Qui té el paddle surf ara?", {qui:'s'}, [L], one(L, '(.equip | ascii_downcase | contains("paddle")) and (.tornat | not)', 'qui: .qui_ho_lloga'));
  E("Quant paga la Laia pel lloguer?", {euros:'n'}, [L], one(L, '.qui_ho_lloga | ascii_downcase | contains("laia")', 'euros: .euros_lloguer'));
  E("Què es va emportar ahir?", {equip:'s'}, [L], one(L, '.data_sortida == "2026-08-24"', 'equip: .equip'));
  E("Qui ha agafat alguna cosa avui?", {qui:'s'}, [L], one(L, '.data_sortida == "2026-08-25"', 'qui: .qui_ho_lloga'));
  E("Quants lloguers hi ha apuntats?", {total:'i'}, [L], '{total: (@L | length)}');
  E("Quants encara no han tornat?", {total:'i'}, [L], cnt(L, '.tornat | not'));
  E("Quants lloguers ja han tornat?", {total:'i'}, [L], cnt(L, '.tornat'));
  E("Quantes bicis han sortit?", {total:'i'}, [L], cnt(L, '.equip | ascii_downcase | contains("bicicleta")'));
  E("Quanta fiança tenim en joc?", {euros:'n'}, [L], sum(L, '.tornat | not', 'fianca', 'euros'));
  E("Quanta fiança ja hem retornat?", {euros:'n'}, [L], sum(L, '.tornat', 'fianca', 'euros'));
  E("Quant han pagat de lloguer en total?", {euros:'n'}, [L], sum(L, 'true', 'euros_lloguer', 'euros'));
  E("Quant paga en Hug entre lloguer i fiança?", {euros:'n'}, [L], `first(@L[] | select(${nm('.qui_ho_lloga','hug torrent')})) | {euros: ([.euros_lloguer, .fianca] | add)}`);
  E("Quant han pagat de lloguer els que no han tornat l'equip?", {euros:'n'}, [L], sum(L, '.tornat | not', 'euros_lloguer', 'euros'));
  E("Quina fiança deixen de mitjana?", {euros:'n'}, [L], '{euros: ([@L[] | .fianca] | add / length)}');
  E("Qui ha de tornar encara l'equip?", {noms:'a'}, [L], '{noms: [@L[] | select(.tornat | not) | .qui_ho_lloga]}');
  E("Què no s'ha tornat encara?", {equips:'a'}, [L], '{equips: ([@L[] | select(.tornat | not) | .equip] | unique)}');
  E("Qui s'ha endut caiacs?", {noms:'a'}, [L], '{noms: [@L[] | select(.equip | ascii_downcase | contains("caiac")) | .qui_ho_lloga]}');
  E("Qui ha deixat més de 50 euros de fiança?", {noms:'a'}, [L], '{noms: [@L[] | select(.fianca > 50) | .qui_ho_lloga]}');
  E("Quina és la fiança més alta i de quin equip?", {equip:'s', fianca:'n'}, [L], '@L | max_by(.fianca) | {equip: .equip, fianca: .fianca}');
  E("Quin lloguer és el més barat i quant costa?", {equip:'s', euros:'n'}, [L], '@L | min_by(.euros_lloguer) | {equip: .equip, euros: .euros_lloguer}');
  E("Qui fa més temps que té una cosa sense tornar i què és?", {qui:'s', equip:'s'}, [L], '[@L[] | select(.tornat | not)] | min_by(.data_sortida) | {qui: .qui_ho_lloga, equip: .equip}');
  E("Quin va ser l'últim lloguer i de qui?", {equip:'s', qui:'s'}, [L], '[@L[] | select(.data_sortida <= "2026-08-25")] | max_by(.data_sortida) | {equip: .equip, qui: .qui_ho_lloga}');
  E("Quants lloguers han sortit aquesta setmana?", {total:'i'}, [L], cnt(L, rng('.data_sortida', W)));
  E("Quanta fiança sumen els lloguers de la setmana passada?", {euros:'n'}, [L], sum(L, rng('.data_sortida', LW), 'fianca', 'euros'));
  E("Quants lloguers es van fer el mes passat?", {total:'i'}, [L], cnt(L, rng('.data_sortida', LM)));
  E("Quants lloguers hi ha hagut aquest mes?", {total:'i'}, [L], cnt(L, rng('.data_sortida', MO)));
  E("Quants equips han sortit els últims 7 dies?", {total:'i'}, [L], cnt(L, rng('.data_sortida', L7)));
  E("Quants equips falten per tornar i quanta fiança hi ha?", {total:'i', euros:'n'}, [L], '{total: ([@L[] | select(.tornat | not)] | length), euros: (([@L[] | select(.tornat | not) | .fianca] | add) // 0)}');
  E("Quants lloguers i quantes reserves té la Marta Puig?", {lloguers:'i', reserves:'i'}, ['L','R'], `{lloguers: ([@L[] | select(${nm('.qui_ho_lloga','marta puig')})] | length), reserves: ([@R[] | select(${nm('.client','marta puig')})] | length)}`);
  U("De quina talla és el caiac?");
}
// ---------- T6 torns
{
  const T='T';
  E("Quin dia fa torn la Mercè?", {data:'d'}, [T], one(T, '.qui | ascii_downcase | contains("mercè")', 'data: .data'));
  E("On treballa en Raül el dia 26?", {lloc:'s'}, [T], one(T, `${nm('.qui','raül bosch')} and .data == "2026-08-26"`, 'lloc: .lloc'));
  E("Quantes hores fa en Joel el 27?", {hores:'n'}, [T], one(T, `${nm('.qui','joel vidal')} and .data == "2026-08-27"`, 'hores: .hores'));
  E("Qui hi ha avui a la recepció?", {qui:'s'}, [T], one(T, `${nm('.lloc','recepció')} and .data == "2026-08-25"`, 'qui: .qui'));
  E("Qui neteja demà?", {qui:'s'}, [T], one(T, `${nm('.lloc','neteja')} and .data == "2026-08-26"`, 'qui: .qui'));
  E("Quant cobra per hora la Sílvia?", {euros:'n'}, [T], one(T, '.qui | ascii_downcase | contains("sílvia")', 'euros: .euros_hora'));
  E("El torn de la Sílvia és de nit?", {nocturn:'b'}, [T], one(T, '.qui | ascii_downcase | contains("sílvia")', 'nocturn: .nocturn'));
  E("Quants torns hi ha apuntats?", {total:'i'}, [T], '{total: (@T | length)}');
  E("Quants torns no són de nit?", {total:'i'}, [T], cnt(T, '.nocturn | not'));
  E("Quants torns hi ha a la recepció?", {total:'i'}, [T], cnt(T, nm('.lloc','recepció')));
  E("Quants torns no són de recepció?", {total:'i'}, [T], cnt(T, '(.lloc | ascii_downcase) != "recepció"'));
  E("Quantes hores sumen tots els torns?", {hores:'n'}, [T], sum(T, 'true', 'hores', 'hores'));
  E("Quantes hores fa la Laia?", {hores:'n'}, [T], sum(T, '.qui | ascii_downcase | contains("laia")', 'hores', 'hores'));
  E("Quantes hores es treballen de nit?", {hores:'n'}, [T], sum(T, '.nocturn', 'hores', 'hores'));
  E("Quantes hores fa en Joel en total?", {hores:'n'}, [T], sum(T, '.qui | ascii_downcase | contains("joel")', 'hores', 'hores'));
  E("Quantes hores dura un torn de mitjana?", {hores:'n'}, [T], '{hores: ([@T[] | .hores] | add / length)}');
  E("Qui fa torn de nit?", {noms:'a'}, [T], '{noms: ([@T[] | select(.nocturn) | .qui] | unique)}');
  E("Qui treballa a la piscina?", {noms:'a'}, [T], `{noms: ([@T[] | select(${nm('.lloc','piscina')}) | .qui] | unique)}`);
  E("Qui té torns que no siguin de recepció?", {noms:'a'}, [T], '{noms: ([@T[] | select((.lloc | ascii_downcase) != "recepció") | .qui] | unique)}');
  E("Qui fa torns de més de 7 hores?", {noms:'a'}, [T], '{noms: ([@T[] | select(.hores > 7) | .qui] | unique)}');
  E("Quin lloc paga més l'hora i quant?", {lloc:'s', euros:'n'}, [T], '@T | max_by(.euros_hora) | {lloc: .lloc, euros: .euros_hora}');
  E("Qui té l'últim torn apuntat i on?", {qui:'s', lloc:'s'}, [T], '@T | max_by(.data) | {qui: .qui, lloc: .lloc}');
  E("Quin és el torn més antic i de qui?", {qui:'s', data:'d'}, [T], '@T | min_by(.data) | {qui: .qui, data: .data}');
  E("Quants torns hi ha aquesta setmana?", {total:'i'}, [T], cnt(T, rng('.data', W)));
  E("Quantes hores de treball hi ha la setmana que ve?", {hores:'n'}, [T], sum(T, rng('.data', NW), 'hores', 'hores'));
  E("Quantes hores es van fer la setmana passada?", {hores:'n'}, [T], sum(T, rng('.data', LW), 'hores', 'hores'));
  E("Quants torns hi ha avui?", {total:'i'}, [T], cnt(T, '.data == "2026-08-25"'));
  E("Quantes hores hi ha avui entre tots?", {hores:'n'}, [T], sum(T, '.data == "2026-08-25"', 'hores', 'hores'));
  E("Quants torns hi ha aquest mes?", {total:'i'}, [T], cnt(T, rng('.data', MO)));
  E("Quants torns hi ha i quantes hores sumen?", {total:'i', hores:'n'}, [T], '{total: (@T | length), hores: (([@T[] | .hores] | add) // 0)}');
  E("Quantes hores té en Pere entre torns i feines?", {hores_torns:'n', hores_feines:'n'}, ['T','F'], `{hores_torns: (([@T[] | select(${nm('.qui','pere nadal')}) | .hores] | add) // 0), hores_feines: (([@F[] | select(${nm('.qui_ho_fa','pere nadal')}) | .hores] | add) // 0)}`);
  U("Qui farà de socorrista el mes que ve?");
}

const out = {
  date: DATE,
  tools: Object.keys(Q).map(k => ({ name: names[k], queries: [{ name: Q[k], description: desc[k], records: recs[k] }] })),
  examples: ex,
};
// verify
const kept = []; let dropped = 0;
for (const e of ex) {
  if (e.filter === null) { kept.push(e); continue; }
  const input = {}; for (const q of e.queries) { const k = Object.keys(Q).find(x => Q[x] === q); input[q] = recs[k]; }
  let res;
  try { res = JSON.parse(execFileSync('jq', ['-c', e.filter], { input: JSON.stringify(input) }).toString()); }
  catch (err) { console.log('FAIL', e.question, String(err.stderr||err).slice(0,200)); dropped++; continue; }
  const want = Object.keys(e.schema.properties).sort().join(',');
  const got = res && typeof res === 'object' ? Object.keys(res).sort().join(',') : 'x';
  const hasNull = JSON.stringify(res).includes('null');
  if (want !== got || hasNull) { console.log('BAD', e.question, JSON.stringify(res)); dropped++; continue; }
  console.log(e.question, '=>', JSON.stringify(res));
  kept.push(e);
}
out.examples = kept;
fs.writeFileSync(__dirname + '/t53.json', JSON.stringify(out, null, 1));
console.log('done', kept.length, 'dropped', dropped);
