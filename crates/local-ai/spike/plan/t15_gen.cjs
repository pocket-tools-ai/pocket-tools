const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2026-12-15';
const ALL4 = ['Laia','Arnau','Biel','Carla'];

const tools = [];
const examples = [];
const data = {};

function tool(name, qname, description, records) {
  tools.push({ name, queries: [{ name: qname, description, records }] });
  data[qname] = records;
}
function sch(...props) {
  const properties = {}; const required = [];
  for (const [n, t, d] of props) { properties[n] = t === 'list' ? { type: 'array', items: { type: 'string' } } : { type: t }; if (d) properties[n].description = d; required.push(n); }
  return { type: 'object', properties, required };
}
function ex(question, props, queries, filter) { examples.push({ question, schema: sch(...props), queries, filter }); }

// helpers for filter pieces
const eq = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `(.${f} | ascii_downcase | contains("${v}"))`;
const inl = (f, v) => `any(.${f}[]; ascii_downcase == "${v}")`;
const one = (q, sel, body) => `first(.${q}[] | select(${sel})) | {${body}}`;
const cnt = (q, sel, n = 'total') => sel ? `{${n}: ([.${q}[] | select(${sel})] | length)}` : `{${n}: (.${q} | length)}`;
const sum = (q, sel, f, n) => `{${n}: (([.${q}[] | ${sel ? `select(${sel}) | ` : ''}.${f}] | add) // 0)}`;
const lst = (q, sel, f, n) => `{${n}: [.${q}[] | select(${sel}) | .${f}]}`;
const rng = (f, a, b) => `${f} >= "${a}" and .${f} <= "${b}"`; // use as select(.${rng})
const W = ['2026-12-14', '2026-12-20'], NW = ['2026-12-21', '2026-12-27'], LW = ['2026-12-07', '2026-12-13'], M = ['2026-12-01', '2026-12-31'];
const TODAY = '2026-12-15', YEST = '2026-12-14', TOM = '2026-12-16';

// ============ 1. Llista de la compra
const C = 'llista_compra';
tool('Llista de la compra', C, 'Els productes de la llista de la compra de casa, amb la categoria, el preu en euros, qui l\'ha demanat, el dia que s\'ha apuntat i si ja s\'ha comprat.', [
  { producte: 'Llet', categoria: 'lactis', euros: 5.4, qui_ho_ha_demanat: 'Marta', afegit: '2026-12-14', comprat: true },
  { producte: 'Pa de pagès', categoria: 'forn', euros: 4.2, qui_ho_ha_demanat: 'Jordi', afegit: '2026-12-15', comprat: true },
  { producte: 'Pomes', categoria: 'fruita', euros: 3.9, qui_ho_ha_demanat: 'Marta', afegit: '2026-12-10', comprat: false },
  { producte: 'Mandarines', categoria: 'fruita', euros: 2.8, qui_ho_ha_demanat: 'Núria', afegit: '2026-12-15', comprat: false },
  { producte: 'Iogurts naturals', categoria: 'lactis', euros: 3.6, qui_ho_ha_demanat: 'Jordi', afegit: '2026-12-12', comprat: false },
  { producte: 'Arròs bomba', categoria: 'assecs', euros: 2.5, qui_ho_ha_demanat: 'Núria', afegit: '2026-12-03', comprat: true },
  { producte: 'Detergent', categoria: 'neteja', euros: 8.9, qui_ho_ha_demanat: 'Marta', afegit: '2026-12-08', comprat: false },
  { producte: 'Torró de xocolata', categoria: 'dolços', euros: 7.5, qui_ho_ha_demanat: 'Pau', afegit: '2026-12-13', comprat: false },
  { producte: 'Ous', categoria: 'lactis', euros: 3.3, qui_ho_ha_demanat: 'Jordi', afegit: '2026-12-14', comprat: true },
  { producte: 'Cafè', categoria: 'assecs', euros: 6.2, qui_ho_ha_demanat: 'Pau', afegit: '2026-11-28', comprat: false },
]);
const cd = 'AAAA-MM-DD';
ex('Quant val el detergent?', [['euros','number']], [C], one(C, eq('producte','detergent'), 'euros: .euros'));
ex('Qui ha demanat el torró?', [['qui','string']], [C], one(C, has('producte','torró'), 'qui: .qui_ho_ha_demanat'));
ex('Ja hem comprat els ous?', [['comprat','boolean']], [C], one(C, eq('producte','ous'), 'comprat: .comprat'));
ex('De quina secció són els iogurts?', [['seccio','string']], [C], one(C, has('producte','iogurt'), 'seccio: .categoria'));
ex('Quan es va apuntar el cafè?', [['data','string',cd]], [C], one(C, eq('producte','cafè'), 'data: .afegit'));
ex("Qui volia l'arròs?", [['persona','string']], [C], one(C, has('producte','arròs'), 'persona: .qui_ho_ha_demanat'));
ex('A quant surt el pa?', [['preu','number']], [C], one(C, eq('producte','pa de pagès'), 'preu: .euros'));
ex('Quants productes hi ha a la llista?', [['total','integer']], [C], cnt(C));
ex('Quantes coses falten per comprar?', [['pendents','integer']], [C], cnt(C, '.comprat | not', 'pendents'));
ex("Quantes coses ha apuntat la Marta?", [['total','integer']], [C], cnt(C, eq('qui_ho_ha_demanat','marta')));
ex('Quants productes de fruita tenim a la llista?', [['total','integer']], [C], cnt(C, eq('categoria','fruita')));
ex('Quant costarà tot el que falta?', [['euros','number']], [C], sum(C, '.comprat | not', 'euros', 'euros'));
ex('Quant ens hem gastat ja?', [['euros','number']], [C], sum(C, '.comprat', 'euros', 'euros'));
ex('Quant val de mitjana cada producte?', [['euros','number']], [C], `{euros: ([.${C}[] | .euros] | add / length)}`);
ex('Quant costen tots els lactis?', [['euros','number']], [C], sum(C, eq('categoria','lactis'), 'euros', 'euros'));
ex('Què falta per comprar?', [['productes','list']], [C], lst(C, '.comprat | not', 'producte', 'productes'));
ex("Digues què ha demanat en Jordi", [['productes','list']], [C], lst(C, eq('qui_ho_ha_demanat','jordi'), 'producte', 'productes'));
ex('Quins productes surten per més de 5 euros?', [['productes','list']], [C], lst(C, '.euros > 5', 'producte', 'productes'));
ex('Què tenim de lactis?', [['productes','list']], [C], lst(C, eq('categoria','lactis'), 'producte', 'productes'));
ex('Quin és el producte més car?', [['producte','string'],['euros','number']], [C], `.${C} | max_by(.euros) | {producte: .producte, euros: .euros}`);
ex('Què és el que surt més barat?', [['producte','string'],['euros','number']], [C], `.${C} | min_by(.euros) | {producte: .producte, euros: .euros}`);
ex('Quin producte fa més temps que està apuntat?', [['producte','string']], [C], `.${C} | min_by(.afegit) | {producte: .producte}`);
ex('Què s\'ha apuntat avui?', [['productes','list']], [C], lst(C, `.afegit == "${TODAY}"`, 'producte', 'productes'));
ex('Quantes coses es van apuntar ahir?', [['total','integer']], [C], cnt(C, `.afegit == "${YEST}"`));
ex("Quant val el que s'ha afegit aquesta setmana?", [['euros','number']], [C], sum(C, `.afegit >= "${W[0]}" and .afegit <= "${W[1]}"`, 'euros', 'euros'));
ex("Què es va afegir la setmana passada?", [['productes','list']], [C], lst(C, `.afegit >= "${LW[0]}" and .afegit <= "${LW[1]}"`, 'producte', 'productes'));
ex('El pa, qui el vol i quant costa?', [['qui','string'],['euros','number']], [C], one(C, eq('producte','pa de pagès'), 'qui: .qui_ho_ha_demanat, euros: .euros'));
ex('Quantes coses falten i quant costaran?', [['total','integer'],['euros','number']], [C], `{total: ([.${C}[] | select(.comprat | not)] | length), euros: (([.${C}[] | select(.comprat | not) | .euros] | add) // 0)}`);
ex('Quant val el que falta de la compra i quant va costar la llum?', [['compra','number'],['llum','number']], [C,'despeses_pis'],
  `{compra: (([.${C}[] | select(.comprat | not) | .euros] | add) // 0), llum: (first(.despeses_pis[] | select(${has('concepte','llum')})) | .euros)}`);
ex('Quin supermercat té les millors ofertes?', [['supermercat','string']], [], null);

// ============ 2. Despeses del pis
const D = 'despeses_pis';
tool('Despeses del pis', D, 'Les despeses compartides del pis, amb el concepte, la categoria, els euros, el dia, qui les ha pagat i entre qui es reparteixen.', [
  { concepte: 'Lloguer de desembre', categoria: 'lloguer', euros: 1250, data: '2026-12-01', qui_ha_pagat: 'Laia', repartida_entre: ALL4 },
  { concepte: 'Factura de la llum', categoria: 'subministraments', euros: 86.4, data: '2026-12-05', qui_ha_pagat: 'Arnau', repartida_entre: ALL4 },
  { concepte: 'Internet', categoria: 'subministraments', euros: 39.9, data: '2026-12-03', qui_ha_pagat: 'Biel', repartida_entre: ALL4 },
  { concepte: 'Compra del súper', categoria: 'menjar', euros: 74.25, data: '2026-12-09', qui_ha_pagat: 'Carla', repartida_entre: ALL4 },
  { concepte: "Factura de l'aigua", categoria: 'subministraments', euros: 42.1, data: '2026-11-28', qui_ha_pagat: 'Laia', repartida_entre: ALL4 },
  { concepte: 'Pizzes de dissabte', categoria: 'menjar', euros: 38, data: '2026-12-12', qui_ha_pagat: 'Arnau', repartida_entre: ['Arnau','Biel','Carla'] },
  { concepte: 'Paper de cuina i neteja', categoria: 'neteja', euros: 21.3, data: '2026-12-14', qui_ha_pagat: 'Biel', repartida_entre: ALL4 },
  { concepte: 'Factura del gas', categoria: 'subministraments', euros: 63.8, data: '2026-12-10', qui_ha_pagat: 'Carla', repartida_entre: ALL4 },
  { concepte: 'Bombeta del passadís', categoria: 'manteniment', euros: 6.5, data: '2026-12-15', qui_ha_pagat: 'Laia', repartida_entre: ALL4 },
  { concepte: 'Arreglar la persiana', categoria: 'manteniment', euros: 55, data: '2026-12-02', qui_ha_pagat: 'Arnau', repartida_entre: ALL4 },
  { concepte: 'Sopar de Nadal', categoria: 'menjar', euros: 120, data: '2026-12-13', qui_ha_pagat: 'Carla', repartida_entre: ALL4 },
  { concepte: 'Lloguer de novembre', categoria: 'lloguer', euros: 1200, data: '2026-11-02', qui_ha_pagat: 'Laia', repartida_entre: ALL4 },
]);
ex('Quant va costar la llum?', [['euros','number']], [D], one(D, has('concepte','llum'), 'euros: .euros'));
ex('Qui va pagar internet?', [['qui','string']], [D], one(D, has('concepte','internet'), 'qui: .qui_ha_pagat'));
ex('Quin dia es va pagar el gas?', [['data','string',cd]], [D], one(D, has('concepte','gas'), 'data: .data'));
ex('Amb qui vam repartir les pizzes?', [['entre','list']], [D], one(D, has('concepte','pizzes'), 'entre: .repartida_entre'));
ex("De quin tipus és la factura de l'aigua?", [['tipus','string']], [D], one(D, has('concepte','aigua'), 'tipus: .categoria'));
ex('Qui va avançar el sopar de Nadal?', [['qui','string']], [D], one(D, has('concepte','sopar'), 'qui: .qui_ha_pagat'));
ex('Quant va costar arreglar la persiana?', [['euros','number']], [D], one(D, has('concepte','persiana'), 'euros: .euros'));
ex('Quantes despeses hi ha apuntades?', [['total','integer']], [D], cnt(D));
ex("Quantes coses ha pagat l'Arnau?", [['total','integer']], [D], cnt(D, eq('qui_ha_pagat','arnau')));
ex('Quantes despeses són de menjar?', [['total','integer']], [D], cnt(D, eq('categoria','menjar')));
ex('Quantes factures de subministraments tenim?', [['total','integer']], [D], cnt(D, eq('categoria','subministraments')));
ex('Quant ha avançat la Carla en total?', [['euros','number']], [D], sum(D, eq('qui_ha_pagat','carla'), 'euros', 'euros'));
ex('Quant gastem en subministraments?', [['euros','number']], [D], sum(D, eq('categoria','subministraments'), 'euros', 'euros'));
ex('Quant costa de mitjana una despesa de menjar?', [['euros','number']], [D], `{euros: ([.${D}[] | select(${eq('categoria','menjar')}) | .euros] | add / length)}`);
ex('Quant ha posat en Biel?', [['euros','number']], [D], sum(D, eq('qui_ha_pagat','biel'), 'euros', 'euros'));
ex('Quines despeses passen de 70 euros?', [['conceptes','list']], [D], lst(D, '.euros > 70', 'concepte', 'conceptes'));
ex('Què ha pagat la Laia?', [['conceptes','list']], [D], lst(D, eq('qui_ha_pagat','laia'), 'concepte', 'conceptes'));
ex('Quines despeses no es van repartir entre tots?', [['conceptes','list']], [D], lst(D, '(.repartida_entre | length) < 4', 'concepte', 'conceptes'));
ex('Quines coses de manteniment hi ha?', [['conceptes','list']], [D], lst(D, eq('categoria','manteniment'), 'concepte', 'conceptes'));
ex('Quina és la despesa més grossa?', [['concepte','string'],['euros','number']], [D], `.${D} | max_by(.euros) | {concepte: .concepte, euros: .euros}`);
ex('I la més petita?', [['concepte','string'],['euros','number']], [D], `.${D} | min_by(.euros) | {concepte: .concepte, euros: .euros}`);
ex("Quina ha estat l'última despesa?", [['concepte','string'],['data','string',cd]], [D], `[.${D}[] | select(.data <= "${TODAY}")] | max_by(.data) | {concepte: .concepte, data: .data}`);
ex("Què s'ha pagat avui?", [['conceptes','list']], [D], lst(D, `.data == "${TODAY}"`, 'concepte', 'conceptes'));
ex('Quant vam gastar ahir?', [['euros','number']], [D], sum(D, `.data == "${YEST}"`, 'euros', 'euros'));
ex('Quantes despeses hi va haver la setmana passada?', [['total','integer']], [D], cnt(D, `.data >= "${LW[0]}" and .data <= "${LW[1]}"`));
ex('Quant hem gastat aquest mes?', [['euros','number']], [D], sum(D, `.data >= "${M[0]}" and .data <= "${M[1]}"`, 'euros', 'euros'));
ex('Quant va costar el gas i qui el va pagar?', [['euros','number'],['qui','string']], [D], one(D, has('concepte','gas'), 'euros: .euros, qui: .qui_ha_pagat'));
ex('Quantes despeses hi ha i quant sumen?', [['total','integer'],['euros','number']], [D], `{total: (.${D} | length), euros: ([.${D}[] | .euros] | add)}`);
ex('Quant va costar la llum i a quina hora és la reunió de comunitat?', [['euros','number'],['hora','string']], [D,'agenda_setmanal'],
  `{euros: (first(.${D}[] | select(${has('concepte','llum')})) | .euros), hora: (first(.agenda_setmanal[] | select(${has('titol','comunitat')})) | .hora)}`);
ex('Quina companyia ens fa la llum?', [['companyia','string']], [], null);

// ============ 3. Agenda
const A = 'agenda_setmanal';
const FAM = ['Joana','Ramon','Aina','Pol'];
tool('Agenda de la setmana', A, 'Els plans de la família, amb el títol, el dia, l\'hora, el lloc, qui hi va i quants minuts duren.', [
  { titol: "Dentista de l'Aina", data: '2026-12-14', hora: '09:30', lloc: 'CAP Sant Martí', amb: ['Aina'], minuts: 45 },
  { titol: "Reunió de l'escola", data: '2026-12-15', hora: '18:00', lloc: 'Escola Pau Casals', amb: ['Joana','Ramon'], minuts: 60 },
  { titol: 'Natació del Pol', data: '2026-12-16', hora: '17:15', lloc: 'Piscina Municipal', amb: ['Pol'], minuts: 60 },
  { titol: 'Classe de piano', data: '2026-12-17', hora: '16:30', lloc: 'Escola de Música', amb: ['Aina'], minuts: 45 },
  { titol: 'Reunió de comunitat', data: '2026-12-17', hora: '20:00', lloc: 'Local de veïns', amb: ['Ramon'], minuts: 90 },
  { titol: 'Concert de Nadal', data: '2026-12-18', hora: '19:30', lloc: 'Teatre Municipal', amb: ['Aina','Joana'], minuts: 90 },
  { titol: 'Partit de futbol', data: '2026-12-19', hora: '10:00', lloc: 'Camp de Futbol', amb: ['Pol','Ramon'], minuts: 90 },
  { titol: 'Dinar amb els avis', data: '2026-12-20', hora: '14:00', lloc: 'Casa dels avis', amb: FAM, minuts: 180 },
  { titol: 'Visita al metge', data: '2026-12-22', hora: '08:45', lloc: 'CAP Sant Martí', amb: ['Ramon'], minuts: 30 },
  { titol: 'Dinar de Nadal', data: '2026-12-25', hora: '14:30', lloc: 'Casa de la tia Roser', amb: FAM, minuts: 240 },
  { titol: 'Fisioterapeuta', data: '2026-12-09', hora: '11:00', lloc: 'Clínica Vallès', amb: ['Joana'], minuts: 40 },
  { titol: "Festa de l'escola", data: '2026-12-12', hora: '11:30', lloc: 'Escola Pau Casals', amb: ['Aina','Pol'], minuts: 120 },
]);
ex("A quina hora és la reunió de l'escola?", [['hora','string']], [A], one(A, has('titol',"reunió de l'escola"), 'hora: .hora'));
ex('On és el concert de Nadal?', [['lloc','string']], [A], one(A, has('titol','concert'), 'lloc: .lloc'));
ex('Quin dia és el dinar de Nadal?', [['data','string',cd]], [A], one(A, has('titol','dinar de nadal'), 'data: .data'));
ex('Qui va a natació?', [['persones','list']], [A], one(A, has('titol','natació'), 'persones: .amb'));
ex("A quina hora fa piano l'Aina?", [['hora','string']], [A], one(A, has('titol','piano'), 'hora: .hora'));
ex('On és el dentista?', [['lloc','string']], [A], one(A, has('titol','dentista'), 'lloc: .lloc'));
ex('Quan és el partit de futbol?', [['data','string',cd]], [A], one(A, has('titol','futbol'), 'data: .data'));
ex("Quantes coses hi ha a l'agenda?", [['total','integer']], [A], cnt(A));
ex('Quants plans té en Ramon?', [['total','integer']], [A], cnt(A, inl('amb','ramon')));
ex('Quantes vegades hi va la Joana?', [['total','integer']], [A], cnt(A, inl('amb','joana')));
ex('Quantes cites hi ha al CAP?', [['total','integer']], [A], cnt(A, eq('lloc','cap sant martí')));
ex('Quants minuts té ocupats en Pol en total?', [['minuts','integer']], [A], sum(A, inl('amb','pol'), 'minuts', 'minuts'));
ex("Quant dura de mitjana un pla de l'agenda?", [['minuts','number']], [A], `{minuts: ([.${A}[] | .minuts] | add / length)}`);
ex('Quants minuts sumen els dinars?', [['minuts','integer']], [A], sum(A, has('titol','dinar'), 'minuts', 'minuts'));
ex("Quant dura de mitjana el que fa l'Aina?", [['minuts','number']], [A], `{minuts: ([.${A}[] | select(${inl('amb','aina')}) | .minuts] | add / length)}`);
ex("Què fa l'Aina?", [['plans','list']], [A], lst(A, inl('amb','aina'), 'titol', 'plans'));
ex("Quines coses duren més d'una hora?", [['plans','list']], [A], lst(A, '.minuts > 60', 'titol', 'plans'));
ex('Què hi ha després de les 18h?', [['plans','list']], [A], lst(A, '.hora >= "18:00"', 'titol', 'plans'));
ex('Què tenim abans de les 10 del matí?', [['plans','list']], [A], lst(A, '.hora < "10:00"', 'titol', 'plans'));
ex('Quin és el pla que dura més?', [['titol','string'],['minuts','integer']], [A], `.${A} | max_by(.minuts) | {titol: .titol, minuts: .minuts}`);
ex('I el que dura menys?', [['titol','string'],['minuts','integer']], [A], `.${A} | min_by(.minuts) | {titol: .titol, minuts: .minuts}`);
ex('Quina és la propera cita?', [['titol','string'],['data','string',cd],['hora','string']], [A], `[.${A}[] | select(.data >= "${TODAY}")] | min_by(.data) | {titol: .titol, data: .data, hora: .hora}`);
ex('Què tinc avui?', [['plans','list']], [A], lst(A, `.data == "${TODAY}"`, 'titol', 'plans'));
ex('Què hi ha demà?', [['plans','list']], [A], lst(A, `.data == "${TOM}"`, 'titol', 'plans'));
ex('Què tenim aquesta setmana?', [['plans','list']], [A], lst(A, `.data >= "${W[0]}" and .data <= "${W[1]}"`, 'titol', 'plans'));
ex('Quantes coses hi ha la setmana que ve?', [['total','integer']], [A], cnt(A, `.data >= "${NW[0]}" and .data <= "${NW[1]}"`));
ex('A quina hora i on és el concert?', [['hora','string'],['lloc','string']], [A], one(A, has('titol','concert'), 'hora: .hora, lloc: .lloc'));
ex('Quantes coses té en Pol i quant duren en total?', [['total','integer'],['minuts','integer']], [A],
  `{total: ([.${A}[] | select(${inl('amb','pol')})] | length), minuts: (([.${A}[] | select(${inl('amb','pol')}) | .minuts] | add) // 0)}`);
ex("Quants plans hi ha aquesta setmana i quantes tasques de casa queden per fer?", [['plans','integer'],['tasques','integer']], [A,'tasques_casa'],
  `{plans: ([.${A}[] | select(.data >= "${W[0]}" and .data <= "${W[1]}")] | length), tasques: ([.tasques_casa[] | select(.feta | not)] | length)}`);
ex("Quant val l'entrada del concert?", [['euros','number']], [], null);

// ============ 4. Tasques de la casa
const T = 'tasques_casa';
tool('Tasques de la casa', T, 'Les tasques de la casa, amb qui li toca, el dia límit, si ja està feta i quants minuts es triga.', [
  { tasca: 'Rentar els plats del sopar', qui_toca: 'Marc', data_limit: '2026-12-14', feta: true, minuts: 20 },
  { tasca: 'Treure les escombraries', qui_toca: 'Eva', data_limit: '2026-12-15', feta: false, minuts: 5 },
  { tasca: 'Aspirar el menjador', qui_toca: 'Oriol', data_limit: '2026-12-16', feta: false, minuts: 25 },
  { tasca: 'Netejar el bany', qui_toca: 'Mireia', data_limit: '2026-12-18', feta: false, minuts: 40 },
  { tasca: 'Posar una rentadora', qui_toca: 'Marc', data_limit: '2026-12-21', feta: false, minuts: 10 },
  { tasca: 'Fregar el terra de la cuina', qui_toca: 'Eva', data_limit: '2026-12-12', feta: true, minuts: 30 },
  { tasca: 'Planxar la roba', qui_toca: 'Mireia', data_limit: '2026-12-20', feta: false, minuts: 45 },
  { tasca: 'Canviar els llençols', qui_toca: 'Oriol', data_limit: '2026-12-13', feta: true, minuts: 25 },
  { tasca: 'Regar les plantes', qui_toca: 'Eva', data_limit: '2026-12-17', feta: false, minuts: 10 },
  { tasca: 'Fer la compra gran', qui_toca: 'Marc', data_limit: '2026-12-19', feta: false, minuts: 90 },
  { tasca: 'Netejar la nevera', qui_toca: 'Oriol', data_limit: '2026-12-09', feta: true, minuts: 35 },
  { tasca: 'Buidar el rentaplats', qui_toca: 'Mireia', data_limit: '2026-12-22', feta: false, minuts: 15 },
]);
ex('A qui toca netejar el bany?', [['qui','string']], [T], one(T, has('tasca','bany'), 'qui: .qui_toca'));
ex('Per quan s\'ha de planxar?', [['data','string',cd]], [T], one(T, has('tasca','planxar'), 'data: .data_limit'));
ex('Quant es triga a regar les plantes?', [['minuts','integer']], [T], one(T, has('tasca','plantes'), 'minuts: .minuts'));
ex('Ja està neta la nevera?', [['feta','boolean']], [T], one(T, has('tasca','nevera'), 'feta: .feta'));
ex('Qui s\'encarrega de la compra gran?', [['qui','string']], [T], one(T, has('tasca','compra'), 'qui: .qui_toca'));
ex('Ja han tret les escombraries?', [['feta','boolean']], [T], one(T, has('tasca','escombraries'), 'feta: .feta'));
ex('Quan s\'ha d\'aspirar el menjador?', [['data','string',cd]], [T], one(T, has('tasca','aspirar'), 'data: .data_limit'));
ex('Quantes tasques hi ha en total?', [['total','integer']], [T], cnt(T));
ex('Quantes tasques queden per fer?', [['pendents','integer']], [T], cnt(T, '.feta | not', 'pendents'));
ex("Quantes tasques té l'Eva?", [['total','integer']], [T], cnt(T, eq('qui_toca','eva')));
ex("Quantes tasques ha fet ja l'Oriol?", [['total','integer']], [T], cnt(T, `${eq('qui_toca','oriol')} and .feta`));
ex('Quants minuts de feina queden?', [['minuts','integer']], [T], sum(T, '.feta | not', 'minuts', 'minuts'));
ex('Quant triga la Mireia en total?', [['minuts','integer']], [T], sum(T, eq('qui_toca','mireia'), 'minuts', 'minuts'));
ex('Quant dura de mitjana una tasca?', [['minuts','number']], [T], `{minuts: ([.${T}[] | .minuts] | add / length)}`);
ex("Quants minuts ha dedicat en Marc a les tasques que ja ha fet?", [['minuts','integer']], [T], sum(T, `${eq('qui_toca','marc')} and .feta`, 'minuts', 'minuts'));
ex('Què queda per fer?', [['tasques','list']], [T], lst(T, '.feta | not', 'tasca', 'tasques'));
ex("Què ha de fer l'Eva?", [['tasques','list']], [T], lst(T, eq('qui_toca','eva'), 'tasca', 'tasques'));
ex('Quines tasques duren més de mitja hora?', [['tasques','list']], [T], lst(T, '.minuts > 30', 'tasca', 'tasques'));
ex('Qui té encara feina pendent?', [['persones','list']], [T], `{persones: ([.${T}[] | select(.feta | not) | .qui_toca] | unique)}`);
ex('Quina és la tasca més pesada?', [['tasca','string'],['minuts','integer']], [T], `.${T} | max_by(.minuts) | {tasca: .tasca, minuts: .minuts}`);
ex('Quina és la tasca més ràpida?', [['tasca','string'],['minuts','integer']], [T], `.${T} | min_by(.minuts) | {tasca: .tasca, minuts: .minuts}`);
ex('Quina és la següent tasca que caduca?', [['tasca','string'],['data','string',cd]], [T], `[.${T}[] | select(.data_limit >= "${TODAY}" and (.feta | not))] | min_by(.data_limit) | {tasca: .tasca, data: .data_limit}`);
ex('Què s\'ha de fer avui?', [['tasques','list']], [T], lst(T, `.data_limit == "${TODAY}"`, 'tasca', 'tasques'));
ex('Quantes tasques s\'han d\'acabar demà?', [['total','integer']], [T], cnt(T, `.data_limit == "${TOM}"`));
ex('Què caduca aquesta setmana?', [['tasques','list']], [T], lst(T, `.data_limit >= "${W[0]}" and .data_limit <= "${W[1]}"`, 'tasca', 'tasques'));
ex('Quantes tasques tenien el límit la setmana passada?', [['total','integer']], [T], cnt(T, `.data_limit >= "${LW[0]}" and .data_limit <= "${LW[1]}"`));
ex('Qui ha de planxar i quant triga?', [['qui','string'],['minuts','integer']], [T], one(T, has('tasca','planxar'), 'qui: .qui_toca, minuts: .minuts'));
ex('Quantes tasques queden i quants minuts són?', [['total','integer'],['minuts','integer']], [T],
  `{total: ([.${T}[] | select(.feta | not)] | length), minuts: (([.${T}[] | select(.feta | not) | .minuts] | add) // 0)}`);
ex('Quantes tasques queden i quants aniversaris hi ha aquest mes?', [['tasques','integer'],['aniversaris','integer']], [T,'aniversaris'],
  `{tasques: ([.${T}[] | select(.feta | not)] | length), aniversaris: ([.aniversaris[] | select(.data >= "${M[0]}" and .data <= "${M[1]}")] | length)}`);
ex('Quin producte de neteja fem servir al bany?', [['producte','string']], [], null);

// ============ 5. Aniversaris i regals
const B = 'aniversaris';
tool('Aniversaris i regals', B, 'Els propers aniversaris de la gent propera, amb el nom, el dia, els anys que fa, una idea de regal, el preu màxim en euros i si el regal ja està comprat.', [
  { nom: 'Iaia Roser', data: '2026-12-18', edat: 82, idea_regal: 'Un mocador de seda', preu_maxim: 30, ja_comprat: false },
  { nom: 'Pere', data: '2026-12-10', edat: 45, idea_regal: 'Entrades de futbol', preu_maxim: 60, ja_comprat: true },
  { nom: 'Clara', data: '2026-12-15', edat: 9, idea_regal: 'Un joc de cartes', preu_maxim: 15, ja_comprat: true },
  { nom: 'Quim', data: '2026-12-26', edat: 12, idea_regal: 'Una pilota de bàsquet', preu_maxim: 25, ja_comprat: false },
  { nom: 'Neus', data: '2026-12-31', edat: 38, idea_regal: 'Un llibre de cuina', preu_maxim: 22, ja_comprat: false },
  { nom: 'Ton', data: '2026-11-25', edat: 7, idea_regal: 'Un trencaclosques', preu_maxim: 18, ja_comprat: true },
  { nom: 'Jaume', data: '2026-12-22', edat: 50, idea_regal: 'Una ampolla de vi', preu_maxim: 20, ja_comprat: false },
  { nom: 'Anna', data: '2027-01-08', edat: 61, idea_regal: 'Una planta', preu_maxim: 12, ja_comprat: false },
  { nom: 'Lluc', data: '2026-12-16', edat: 15, idea_regal: 'Uns auriculars', preu_maxim: 40, ja_comprat: false },
  { nom: 'Maria', data: '2026-12-29', edat: 33, idea_regal: 'Un perfum', preu_maxim: 45, ja_comprat: false },
  { nom: 'Sergi', data: '2027-01-14', edat: 29, idea_regal: 'Una samarreta del Barça', preu_maxim: 35, ja_comprat: false },
]);
ex('Quants anys fa la Clara?', [['edat','integer']], [B], one(B, eq('nom','clara'), 'edat: .edat'));
ex('Què li podem regalar al Quim?', [['regal','string']], [B], one(B, eq('nom','quim'), 'regal: .idea_regal'));
ex('Quan fa anys la Neus?', [['data','string',cd]], [B], one(B, eq('nom','neus'), 'data: .data'));
ex('Quant ens podem gastar pel Jaume?', [['euros','number']], [B], one(B, eq('nom','jaume'), 'euros: .preu_maxim'));
ex('El regal del Pere, ja el tenim?', [['comprat','boolean']], [B], one(B, eq('nom','pere'), 'comprat: .ja_comprat'));
ex('Qui fa anys el 16 de desembre?', [['nom','string']], [B], one(B, '.data == "2026-12-16"', 'nom: .nom'));
ex('Quants anys farà la iaia?', [['edat','integer']], [B], one(B, has('nom','iaia'), 'edat: .edat'));
ex('Quanta gent tenim apuntada?', [['total','integer']], [B], cnt(B));
ex('Quants regals falten per comprar?', [['total','integer']], [B], cnt(B, '.ja_comprat | not'));
ex('Quants regals ja estan comprats?', [['total','integer']], [B], cnt(B, '.ja_comprat'));
ex('Quants menors de 16 anys hi ha?', [['total','integer']], [B], cnt(B, '.edat < 16'));
ex('Quant ens gastarem si comprem tots els regals que falten?', [['euros','number']], [B], sum(B, '.ja_comprat | not', 'preu_maxim', 'euros'));
ex('Quant val de mitjana un regal?', [['euros','number']], [B], `{euros: ([.${B}[] | .preu_maxim] | add / length)}`);
ex('Quina edat mitjana tenen?', [['edat','number']], [B], `{edat: ([.${B}[] | .edat] | add / length)}`);
ex('Quant hem previst gastar en els regals que ja tenim?', [['euros','number']], [B], sum(B, '.ja_comprat', 'preu_maxim', 'euros'));
ex('De qui falta el regal?', [['noms','list']], [B], lst(B, '.ja_comprat | not', 'nom', 'noms'));
ex('Qui té més de 40 anys?', [['noms','list']], [B], lst(B, '.edat > 40', 'nom', 'noms'));
ex('Quins regals costen menys de 20 euros?', [['regals','list']], [B], lst(B, '.preu_maxim < 20', 'idea_regal', 'regals'));
ex('Qui fa anys al gener?', [['noms','list']], [B], lst(B, '.data >= "2027-01-01" and .data <= "2027-01-31"', 'nom', 'noms'));
ex('Qui és el més gran?', [['nom','string'],['edat','integer']], [B], `.${B} | max_by(.edat) | {nom: .nom, edat: .edat}`);
ex('Quin és el regal més car?', [['regal','string'],['nom','string']], [B], `.${B} | max_by(.preu_maxim) | {regal: .idea_regal, nom: .nom}`);
ex('Qui és el proper a fer anys?', [['nom','string'],['data','string',cd]], [B], `[.${B}[] | select(.data >= "${TODAY}")] | min_by(.data) | {nom: .nom, data: .data}`);
ex('Qui fa anys avui?', [['noms','list']], [B], lst(B, `.data == "${TODAY}"`, 'nom', 'noms'));
ex('Qui fa anys demà?', [['noms','list']], [B], lst(B, `.data == "${TOM}"`, 'nom', 'noms'));
ex('Qui fa anys aquesta setmana?', [['noms','list']], [B], lst(B, `.data >= "${W[0]}" and .data <= "${W[1]}"`, 'nom', 'noms'));
ex('Quants aniversaris hi ha la setmana que ve?', [['total','integer']], [B], cnt(B, `.data >= "${NW[0]}" and .data <= "${NW[1]}"`));
ex('Quants anys fa la Neus i què li regalem?', [['edat','integer'],['regal','string']], [B], one(B, eq('nom','neus'), 'edat: .edat, regal: .idea_regal'));
ex('Quan fa anys el Jaume i quant podem gastar?', [['data','string',cd],['euros','number']], [B], one(B, eq('nom','jaume'), 'data: .data, euros: .preu_maxim'));
ex('Quants aniversaris tenim aquesta setmana i quants dies ha sortit a córrer en Roger?', [['aniversaris','integer'],['dies','integer']], [B,'habits_diaris'],
  `{aniversaris: ([.${B}[] | select(.data >= "${W[0]}" and .data <= "${W[1]}")] | length), dies: ([.habits_diaris[] | select(${eq('qui','roger')} and ${eq('habit','córrer')} and .fet)] | length)}`);
ex('Quin color li agrada a la Clara?', [['color','string']], [], null);

// ============ 6. Habits
const H = 'habits_diaris';
tool('Seguiment d\'hàbits', H, 'El registre d\'hàbits de dues persones, amb l\'hàbit, qui el fa, el dia, si l\'ha fet i quants minuts hi ha dedicat.', [
  { habit: 'Córrer', qui: 'Roger', data: '2026-12-15', fet: true, minuts: 35 },
  { habit: 'Llegir', qui: 'Roger', data: '2026-12-15', fet: true, minuts: 25 },
  { habit: 'Meditar', qui: 'Roger', data: '2026-12-14', fet: false, minuts: 0 },
  { habit: 'Córrer', qui: 'Roger', data: '2026-12-13', fet: true, minuts: 40 },
  { habit: 'Llegir', qui: 'Anna', data: '2026-12-14', fet: true, minuts: 30 },
  { habit: 'Meditar', qui: 'Anna', data: '2026-12-15', fet: true, minuts: 10 },
  { habit: 'Córrer', qui: 'Anna', data: '2026-12-12', fet: false, minuts: 0 },
  { habit: 'Llegir', qui: 'Anna', data: '2026-12-10', fet: true, minuts: 45 },
  { habit: 'Estirar', qui: 'Roger', data: '2026-12-11', fet: true, minuts: 15 },
  { habit: 'Estirar', qui: 'Anna', data: '2026-12-09', fet: true, minuts: 20 },
  { habit: 'Meditar', qui: 'Roger', data: '2026-12-08', fet: true, minuts: 10 },
  { habit: 'Córrer', qui: 'Anna', data: '2026-12-08', fet: true, minuts: 30 },
]);
const rq = (h, q, d) => `${eq('habit',h)} and ${eq('qui',q)} and .data == "${d}"`;
ex('Quants minuts va córrer en Roger el dia 13?', [['minuts','integer']], [H], one(H, rq('córrer','roger','2026-12-13'), 'minuts: .minuts'));
ex("L'Anna ha meditat avui?", [['ha_meditat','boolean']], [H], one(H, rq('meditar','anna',TODAY), 'ha_meditat: .fet'));
ex("Quant va llegir l'Anna el dia 10?", [['minuts','integer']], [H], one(H, rq('llegir','anna','2026-12-10'), 'minuts: .minuts'));
ex('Va fer estiraments en Roger el dia 11?', [['ha_fet','boolean']], [H], one(H, rq('estirar','roger','2026-12-11'), 'ha_fet: .fet'));
ex("Va sortir a córrer l'Anna el dia 12?", [['ha_corregut','boolean']], [H], one(H, rq('córrer','anna','2026-12-12'), 'ha_corregut: .fet'));
ex("Quin dia va estirar l'Anna?", [['data','string',cd]], [H], one(H, `${eq('habit','estirar')} and ${eq('qui','anna')}`, 'data: .data'));
ex('Quant va meditar en Roger el dia 8?', [['minuts','integer']], [H], one(H, rq('meditar','roger','2026-12-08'), 'minuts: .minuts'));
ex('Quantes anotacions hi ha al registre?', [['total','integer']], [H], cnt(H));
ex("Quantes vegades ha llegit l'Anna?", [['total','integer']], [H], cnt(H, `${eq('habit','llegir')} and ${eq('qui','anna')} and .fet`));
ex('Quantes vegades no s\'ha complert un hàbit?', [['total','integer']], [H], cnt(H, '.fet | not'));
ex('Quants dies ha corregut en Roger?', [['total','integer']], [H], cnt(H, `${eq('habit','córrer')} and ${eq('qui','roger')} and .fet`));
ex("Quants minuts ha dedicat l'Anna als hàbits?", [['minuts','integer']], [H], sum(H, eq('qui','anna'), 'minuts', 'minuts'));
ex('Quant dura de mitjana una sortida a córrer de Roger?', [['minuts','number']], [H], `{minuts: ([.${H}[] | select(${eq('habit','córrer')} and ${eq('qui','roger')}) | .minuts] | add / length)}`);
ex('Quants minuts de lectura hi ha en total?', [['minuts','integer']], [H], sum(H, eq('habit','llegir'), 'minuts', 'minuts'));
ex('Quants minuts porta en Roger?', [['minuts','integer']], [H], sum(H, eq('qui','roger'), 'minuts', 'minuts'));
ex("Quins hàbits ha fet avui l'Anna?", [['habits','list']], [H], lst(H, `${eq('qui','anna')} and .data == "${TODAY}" and .fet`, 'habit', 'habits'));
ex('Quins hàbits s\'han quedat sense fer?', [['habits','list']], [H], lst(H, '.fet | not', 'habit', 'habits'));
ex('Qui ha sortit a córrer?', [['persones','list']], [H], `{persones: ([.${H}[] | select(${eq('habit','córrer')} and .fet) | .qui] | unique)}`);
ex('Quins dies ha llegit en Roger?', [['dies','list']], [H], lst(H, `${eq('habit','llegir')} and ${eq('qui','roger')}`, 'data', 'dies'));
ex('Quin dia va córrer més en Roger?', [['data','string',cd],['minuts','integer']], [H], `[.${H}[] | select(${eq('habit','córrer')} and ${eq('qui','roger')})] | max_by(.minuts) | {data: .data, minuts: .minuts}`);
ex("Quin és l'últim hàbit que ha registrat l'Anna?", [['habit','string']], [H], `[.${H}[] | select(${eq('qui','anna')} and .data <= "${TODAY}")] | max_by(.data) | {habit: .habit}`);
ex('Quina ha estat la sessió més llarga de totes?', [['habit','string'],['qui','string'],['minuts','integer']], [H], `.${H} | max_by(.minuts) | {habit: .habit, qui: .qui, minuts: .minuts}`);
ex('Què ha fet en Roger avui?', [['habits','list']], [H], lst(H, `${eq('qui','roger')} and .data == "${TODAY}" and .fet`, 'habit', 'habits'));
ex("Quants minuts va dedicar l'Anna ahir?", [['minuts','integer']], [H], sum(H, `${eq('qui','anna')} and .data == "${YEST}"`, 'minuts', 'minuts'));
ex("Quantes anotacions hi ha aquesta setmana?", [['total','integer']], [H], cnt(H, `.data >= "${W[0]}" and .data <= "${W[1]}"`));
ex('Quantes vegades s\'ha fallat els últims 7 dies?', [['total','integer']], [H], cnt(H, `(.fet | not) and .data >= "2026-12-09" and .data <= "${TODAY}"`));
ex("Quantes vegades ha meditat l'Anna i quants minuts?", [['vegades','integer'],['minuts','integer']], [H],
  `{vegades: ([.${H}[] | select(${eq('habit','meditar')} and ${eq('qui','anna')} and .fet)] | length), minuts: (([.${H}[] | select(${eq('habit','meditar')} and ${eq('qui','anna')}) | .minuts] | add) // 0)}`);
ex('Quan va estirar en Roger i quants minuts?', [['data','string',cd],['minuts','integer']], [H], one(H, `${eq('habit','estirar')} and ${eq('qui','roger')}`, 'data: .data, minuts: .minuts'));
ex('Quants dies ha corregut en Roger i quants productes falten per comprar?', [['dies','integer'],['productes','integer']], [H,C],
  `{dies: ([.${H}[] | select(${eq('habit','córrer')} and ${eq('qui','roger')} and .fet)] | length), productes: ([.${C}[] | select(.comprat | not)] | length)}`);
ex('Quantes calories ha cremat en Roger?', [['calories','integer']], [], null);

// ============ verify
let kept = [], dropped = 0, report = [];
for (const e of examples) {
  if (e.filter === null) { kept.push(e); continue; }
  const input = {}; for (const q of e.queries) input[q] = data[q];
  const r = spawnSync('jq', ['-c', e.filter], { input: JSON.stringify(input), encoding: 'utf8' });
  let ok = r.status === 0;
  let out = r.stdout.trim();
  if (ok) {
    const lines = out.split('\n');
    if (lines.length !== 1) ok = false;
    else {
      const o = JSON.parse(lines[0]);
      const keys = Object.keys(o).sort().join(), want = Object.keys(e.schema.properties).sort().join();
      if (typeof o !== 'object' || o === null || keys !== want || Object.values(o).some(v => v === null)) ok = false;
    }
  }
  report.push(`${ok ? 'OK ' : 'BAD'} ${e.question}  =>  ${ok ? out : r.stderr.trim() + ' ' + out}`);
  if (ok) kept.push(e); else dropped++;
}
const dir = '/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/';
fs.writeFileSync(dir + 't15_report.txt', report.join('\n'));
fs.writeFileSync(dir + 't15.json', JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log('kept', kept.length, 'dropped', dropped, 'total', examples.length);
