const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2026-11-11';

// ---------- helpers ----------
const d = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const h = (f, w) => `(.${f} | ascii_downcase | contains("${w}"))`;
const ina = (f, v) => `any(.${f}[]; ascii_downcase == "${v}")`;
const rng = (f, a, b) => `(.${f} >= "${a}" and .${f} <= "${b}")`;
const eq = (f, v) => `(.${f} == "${v}")`;
const and = (...c) => c.map(x => `(${x})`).join(' and ');
const body = kw => Object.entries(kw).map(([k, v]) => `${k}: .${v}`).join(', ');
const one = (q, c, kw) => `first(.${q}[] | select(${c})) | {${body(kw)}}`;
const isv = (o, q, c, f, v) => `{${o}: (first(.${q}[] | select(${c})) | .${f} == "${v}")}`;
const yes = (o, q, c) => `{${o}: (([.${q}[] | select(${c})] | length) > 0)}`;
const cnt = (o, q, c) => c ? `{${o}: ([.${q}[] | select(${c})] | length)}` : `{${o}: (.${q} | length)}`;
const sm = (o, q, f, c) => c ? `{${o}: (([.${q}[] | select(${c}) | .${f}] | add) // 0)}` : `{${o}: (([.${q}[] | .${f}] | add) // 0)}`;
const av = (o, q, f, c) => c ? `{${o}: ([.${q}[] | select(${c}) | .${f}] | add / length)}` : `{${o}: ([.${q}[] | .${f}] | add / length)}`;
const lst = (o, q, f, c) => `{${o}: [.${q}[] | select(${c}) | .${f}]}`;
const ext = (q, fn, f, kw, c) => (c ? `[.${q}[] | select(${c})] | ` : `.${q} | `) + `${fn}(.${f}) | {${body(kw)}}`;

const TY = { s: { type: 'string' }, n: { type: 'number' }, i: { type: 'integer' }, b: { type: 'boolean' },
  a: { type: 'array', items: { type: 'string' } }, d: { type: 'string', description: 'AAAA-MM-DD' } };
const S = spec => {
  const properties = {};
  spec.split(',').forEach(it => { const [n, t] = it.split(':'); properties[n] = TY[t]; });
  return { type: 'object', properties, required: Object.keys(properties) };
};
const E = (question, spec, queries, filter) => ({ question, schema: S(spec), queries, filter });
const NOPE = (question, spec) => ({ question, schema: S(spec), queries: [], filter: null });

// ---------- data ----------
const PC = 'per_comprar', CM = 'comprat', FO = 'feines_obertes', FF = 'feines_fetes', PG = 'pagaments', SL = 'saldos',
  PP = 'plans_propers', PS = 'plans_passats', DX = 'deixats', TR = 'tornats', FP = 'factures_pendents', FG = 'factures_pagades';

const T = {};
T[PC] = [
  { producte: 'Llet', quantitat: 6, botiga: 'Mercadona', qui_ho_demana: 'Èlia' },
  { producte: 'Pa de pagès', quantitat: 2, botiga: 'Forn Canals', qui_ho_demana: 'Àngel' },
  { producte: 'Tomàquets', quantitat: 3, botiga: 'Mercat de Sants', qui_ho_demana: 'Núria' },
  { producte: 'Detergent', quantitat: 1, botiga: 'Bonpreu', qui_ho_demana: 'Òscar' },
  { producte: 'Ous', quantitat: 12, botiga: 'Mercat de Sants', qui_ho_demana: 'Èlia' },
  { producte: 'Formatge de cabra', quantitat: 1, botiga: 'Bonpreu', qui_ho_demana: 'Úrsula' },
  { producte: 'Aigua amb gas', quantitat: 8, botiga: 'Mercadona', qui_ho_demana: 'Àngel' },
  { producte: 'Paper de cuina', quantitat: 4, botiga: 'Bonpreu', qui_ho_demana: 'Núria' },
  { producte: 'Pastanagues', quantitat: 2, botiga: 'Mercat de Sants', qui_ho_demana: 'Íngrid' },
];
T[CM] = [
  { producte: 'Arròs', euros: 3.25, data: '2026-11-10', qui_ho_ha_comprat: 'Àngel', botiga: 'Mercadona' },
  { producte: 'Cafè', euros: 5.75, data: '2026-11-09', qui_ho_ha_comprat: 'Èlia', botiga: 'Bonpreu' },
  { producte: "Oli d'oliva", euros: 9.5, data: '2026-11-07', qui_ho_ha_comprat: 'Núria', botiga: 'Mercadona' },
  { producte: 'Pollastre', euros: 7.5, data: '2026-11-05', qui_ho_ha_comprat: 'Òscar', botiga: 'Mercat de Sants' },
  { producte: 'Iogurts', euros: 3, data: '2026-11-11', qui_ho_ha_comprat: 'Úrsula', botiga: 'Bonpreu' },
  { producte: 'Pasta', euros: 1.75, data: '2026-11-02', qui_ho_ha_comprat: 'Àngel', botiga: 'Mercadona' },
  { producte: 'Sabó', euros: 3.5, data: '2026-10-28', qui_ho_ha_comprat: 'Íngrid', botiga: 'Bonpreu' },
  { producte: 'Fruita', euros: 6.25, data: '2026-11-08', qui_ho_ha_comprat: 'Èlia', botiga: 'Mercat de Sants' },
  { producte: 'Cervesa', euros: 4.75, data: '2026-10-20', qui_ho_ha_comprat: 'Òscar', botiga: 'Mercadona' },
];
T[FO] = [
  { tasca: "Passar l'aspiradora", qui_ho_fa: 'Núria', data_limit: '2026-11-12', lloc: 'Menjador' },
  { tasca: 'Netejar el bany', qui_ho_fa: 'Òscar', data_limit: '2026-11-14', lloc: 'Bany' },
  { tasca: 'Treure la brossa', qui_ho_fa: 'Èlia', data_limit: '2026-11-11', lloc: 'Cuina' },
  { tasca: 'Rentar la roba blanca', qui_ho_fa: 'Àngel', data_limit: '2026-11-13', lloc: 'Safareig' },
  { tasca: 'Netejar la nevera', qui_ho_fa: 'Úrsula', data_limit: '2026-11-16', lloc: 'Cuina' },
  { tasca: 'Regar les plantes', qui_ho_fa: 'Íngrid', data_limit: '2026-11-15', lloc: 'Terrassa' },
  { tasca: 'Canviar els llençols', qui_ho_fa: 'Núria', data_limit: '2026-11-20', lloc: 'Habitació' },
  { tasca: 'Fregar el terra', qui_ho_fa: 'Òscar', data_limit: '2026-11-18', lloc: 'Cuina' },
  { tasca: 'Netejar els vidres', qui_ho_fa: 'Àngel', data_limit: '2026-11-28', lloc: 'Terrassa' },
  { tasca: 'Ordenar el rebost', qui_ho_fa: 'Èlia', data_limit: '2026-11-25', lloc: 'Cuina' },
];
T[FF] = [
  { tasca: 'Treure el pols', qui_ho_ha_fet: 'Àngel', data: '2026-11-10', minuts: 25 },
  { tasca: 'Fregar els plats', qui_ho_ha_fet: 'Èlia', data: '2026-11-11', minuts: 20 },
  { tasca: 'Netejar la cuina', qui_ho_ha_fet: 'Núria', data: '2026-11-08', minuts: 45 },
  { tasca: "Passar l'aspiradora", qui_ho_ha_fet: 'Òscar', data: '2026-11-07', minuts: 30 },
  { tasca: 'Fer la bugada', qui_ho_ha_fet: 'Úrsula', data: '2026-11-05', minuts: 60 },
  { tasca: 'Netejar el bany', qui_ho_ha_fet: 'Íngrid', data: '2026-11-02', minuts: 40 },
  { tasca: 'Treure la brossa', qui_ho_ha_fet: 'Àngel', data: '2026-11-09', minuts: 5 },
  { tasca: 'Plegar la roba', qui_ho_ha_fet: 'Núria', data: '2026-10-29', minuts: 35 },
  { tasca: 'Regar les plantes', qui_ho_ha_fet: 'Èlia', data: '2026-10-24', minuts: 10 },
];
T[PG] = [
  { concepte: 'Lloguer de novembre', euros: 900, data: '2026-11-01', qui_ha_pagat: 'Òscar', categoria: 'lloguer' },
  { concepte: 'Factura de la llum', euros: 62.5, data: '2026-11-05', qui_ha_pagat: 'Núria', categoria: 'subministraments' },
  { concepte: 'Internet', euros: 35, data: '2026-11-03', qui_ha_pagat: 'Àngel', categoria: 'subministraments' },
  { concepte: 'Compra setmanal', euros: 48.25, data: '2026-11-08', qui_ha_pagat: 'Èlia', categoria: 'menjar' },
  { concepte: 'Gas', euros: 41.75, data: '2026-10-29', qui_ha_pagat: 'Àngel', categoria: 'subministraments' },
  { concepte: 'Productes de neteja', euros: 17.5, data: '2026-11-10', qui_ha_pagat: 'Úrsula', categoria: 'neteja' },
  { concepte: "Sopar d'aniversari", euros: 72, data: '2026-10-24', qui_ha_pagat: 'Èlia', categoria: 'oci' },
  { concepte: 'Reparació de la rentadora', euros: 85, data: '2026-10-18', qui_ha_pagat: 'Òscar', categoria: 'reparacions' },
  { concepte: 'Aigua', euros: 29.25, data: '2026-11-09', qui_ha_pagat: 'Núria', categoria: 'subministraments' },
  { concepte: 'Pizzes', euros: 24, data: '2026-11-11', qui_ha_pagat: 'Íngrid', categoria: 'menjar' },
];
T[SL] = [
  { persona: 'Àngel', euros_que_deu: 0, estat: 'al dia', data_limit: '2026-11-15' },
  { persona: 'Èlia', euros_que_deu: 35.5, estat: 'deu', data_limit: '2026-11-15' },
  { persona: 'Núria', euros_que_deu: 0, estat: 'al dia', data_limit: '2026-11-15' },
  { persona: 'Òscar', euros_que_deu: 120, estat: 'deu', data_limit: '2026-11-20' },
  { persona: 'Úrsula', euros_que_deu: 12.25, estat: 'deu', data_limit: '2026-11-13' },
  { persona: 'Íngrid', euros_que_deu: 62, estat: 'deu', data_limit: '2026-11-30' },
  { persona: 'Marta', euros_que_deu: 18, estat: 'deu', data_limit: '2026-11-18' },
  { persona: 'Pau', euros_que_deu: 0, estat: 'al dia', data_limit: '2026-11-15' },
];
T[PP] = [
  { pla: 'Excursió a Montserrat', data: '2026-11-14', hora: '09:00', lloc: 'Montserrat', amb: ['Núria', 'Àngel'], preu: 12 },
  { pla: 'Sopar amb els avis', data: '2026-11-12', hora: '21:00', lloc: 'Sabadell', amb: ['Èlia', 'Òscar'], preu: 0 },
  { pla: 'Cinema', data: '2026-11-13', hora: '19:30', lloc: 'Cinemes Girona', amb: ['Íngrid'], preu: 9 },
  { pla: 'Partit de bàsquet', data: '2026-11-15', hora: '12:00', lloc: 'Pavelló de Gràcia', amb: ['Àngel', 'Úrsula', 'Òscar'], preu: 5 },
  { pla: 'Visita al metge', data: '2026-11-11', hora: '17:00', lloc: 'CAP Sants', amb: ['Núria'], preu: 0 },
  { pla: 'Dinar de família', data: '2026-11-22', hora: '14:00', lloc: 'Granollers', amb: ['Èlia', 'Àngel', 'Núria', 'Òscar'], preu: 15 },
  { pla: 'Concert', data: '2026-11-20', hora: '22:00', lloc: 'Sala Apolo', amb: ['Íngrid', 'Úrsula'], preu: 28 },
  { pla: 'Reunió de veïns', data: '2026-11-18', hora: '20:00', lloc: "Local de l'escala", amb: ['Òscar'], preu: 0 },
  { pla: 'Passeig per la Fira de Santa Llúcia', data: '2026-12-05', hora: '11:00', lloc: 'Barcelona', amb: ['Èlia', 'Núria'], preu: 0 },
];
T[PS] = [
  { pla: 'Castanyada a casa', data: '2026-10-31', hora: '20:00', lloc: 'Mataró', amb: ['Èlia', 'Àngel', 'Íngrid'], preu: 3 },
  { pla: 'Sortida en bici', data: '2026-11-07', hora: '10:00', lloc: 'Delta del Llobregat', amb: ['Òscar', 'Núria'], preu: 0 },
  { pla: 'Dinar amb els cosins', data: '2026-11-08', hora: '14:00', lloc: 'Terrassa', amb: ['Àngel', 'Èlia'], preu: 18 },
  { pla: 'Teatre', data: '2026-11-05', hora: '20:30', lloc: 'Teatre Lliure', amb: ['Úrsula'], preu: 22 },
  { pla: 'Sopar de pizzes', data: '2026-11-10', hora: '21:00', lloc: "Casa de l'Íngrid", amb: ['Íngrid', 'Núria', 'Òscar'], preu: 8 },
  { pla: 'Caminada', data: '2026-10-25', hora: '09:30', lloc: 'Collserola', amb: ['Àngel'], preu: 0 },
  { pla: 'Cinema', data: '2026-11-02', hora: '18:00', lloc: 'Cinemes Verdi', amb: ['Èlia', 'Úrsula'], preu: 8.5 },
  { pla: 'Cafè amb la Mireia', data: '2026-11-09', hora: '10:30', lloc: 'Plaça del Sol', amb: ['Núria'], preu: 2.5 },
];
T[DX] = [
  { objecte: 'Taladre', a_qui: 'Òscar', des_de: '2026-10-30', tornar_abans: '2026-11-13', valor_euros: 80 },
  { objecte: 'Llibre de cuina', a_qui: 'Núria', des_de: '2026-11-02', tornar_abans: '2026-11-20', valor_euros: 20 },
  { objecte: 'Bicicleta', a_qui: 'Àngel', des_de: '2026-11-09', tornar_abans: '2026-11-12', valor_euros: 250 },
  { objecte: 'Escala', a_qui: 'Úrsula', des_de: '2026-10-15', tornar_abans: '2026-11-05', valor_euros: 45 },
  { objecte: 'Paraigua', a_qui: 'Èlia', des_de: '2026-11-10', tornar_abans: '2026-11-17', valor_euros: 15 },
  { objecte: 'Càmera de fotos', a_qui: 'Íngrid', des_de: '2026-11-06', tornar_abans: '2026-11-25', valor_euros: 400 },
  { objecte: 'Tenda de campanya', a_qui: 'Àngel', des_de: '2026-10-20', tornar_abans: '2026-11-08', valor_euros: 120 },
  { objecte: 'Cadires plegables', a_qui: 'Mireia', des_de: '2026-11-01', tornar_abans: '2026-11-15', valor_euros: 60 },
  { objecte: 'Maleta', a_qui: 'Marc', des_de: '2026-11-11', tornar_abans: '2026-12-01', valor_euros: 90 },
];
T[TR] = [
  { objecte: 'Tallagespa', qui_ho_ha_tornat: 'Òscar', data_retorn: '2026-11-10', estat: 'bo', dies_fora: 14 },
  { objecte: 'Novel·la', qui_ho_ha_tornat: 'Núria', data_retorn: '2026-11-04', estat: 'bo', dies_fora: 9 },
  { objecte: 'Altaveu', qui_ho_ha_tornat: 'Àngel', data_retorn: '2026-11-08', estat: 'ratllat', dies_fora: 21 },
  { objecte: 'Ordinador portàtil', qui_ho_ha_tornat: 'Èlia', data_retorn: '2026-11-11', estat: 'bo', dies_fora: 3 },
  { objecte: 'Cassola', qui_ho_ha_tornat: 'Úrsula', data_retorn: '2026-10-27', estat: 'malmès', dies_fora: 30 },
  { objecte: 'Projector', qui_ho_ha_tornat: 'Íngrid', data_retorn: '2026-11-02', estat: 'bo', dies_fora: 12 },
  { objecte: 'Sac de dormir', qui_ho_ha_tornat: 'Marc', data_retorn: '2026-11-07', estat: 'brut', dies_fora: 5 },
  { objecte: 'Termo', qui_ho_ha_tornat: 'Mireia', data_retorn: '2026-10-22', estat: 'bo', dies_fora: 16 },
];
T[FP] = [
  { concepte: 'Llum', euros: 62.5, data_limit: '2026-11-14', empresa: 'Endesa' },
  { concepte: 'Aigua', euros: 29.25, data_limit: '2026-11-20', empresa: 'Aigües de Barcelona' },
  { concepte: 'Internet', euros: 35, data_limit: '2026-11-12', empresa: 'Digi' },
  { concepte: 'Gas', euros: 41.75, data_limit: '2026-11-25', empresa: 'Naturgy' },
  { concepte: 'Assegurança de la llar', euros: 210, data_limit: '2026-12-01', empresa: 'Mapfre' },
  { concepte: 'Assegurança del cotxe', euros: 340, data_limit: '2026-11-30', empresa: 'Mapfre' },
  { concepte: 'Impost de circulació', euros: 96.5, data_limit: '2026-11-18', empresa: 'Ajuntament de Mataró' },
  { concepte: 'Quota del gimnàs', euros: 40, data_limit: '2026-11-15', empresa: 'Gimnàs Sant Andreu' },
  { concepte: 'Telèfon mòbil', euros: 15.5, data_limit: '2026-11-16', empresa: 'Digi' },
];
T[FG] = [
  { concepte: 'Llum octubre', euros: 58.25, data_pagament: '2026-10-14', empresa: 'Endesa', forma_pagament: 'domiciliat' },
  { concepte: 'Aigua del trimestre', euros: 27.5, data_pagament: '2026-10-20', empresa: 'Aigües de Barcelona', forma_pagament: 'domiciliat' },
  { concepte: 'Internet octubre', euros: 35, data_pagament: '2026-11-10', empresa: 'Digi', forma_pagament: 'targeta' },
  { concepte: 'Gas octubre', euros: 38, data_pagament: '2026-10-26', empresa: 'Naturgy', forma_pagament: 'domiciliat' },
  { concepte: 'Quota del gimnàs octubre', euros: 40, data_pagament: '2026-11-02', empresa: 'Gimnàs Sant Andreu', forma_pagament: 'targeta' },
  { concepte: 'Telèfon mòbil octubre', euros: 15.5, data_pagament: '2026-11-06', empresa: 'Digi', forma_pagament: 'targeta' },
  { concepte: 'Taxa de residus', euros: 45, data_pagament: '2026-10-30', empresa: 'Ajuntament de Mataró', forma_pagament: 'efectiu' },
  { concepte: 'Comunitat', euros: 75, data_pagament: '2026-11-11', empresa: 'Administració Vallès', forma_pagament: 'efectiu' },
];

const DESC = {
  [PC]: 'Torna les coses que encara cal comprar, amb el producte, la quantitat, la botiga on comprar-ho i qui ho ha demanat.',
  [CM]: 'Torna les coses ja comprades, amb el producte, els euros que ha costat, la data, qui ho ha comprat i la botiga.',
  [FO]: 'Torna les feines de casa que encara estan per fer, amb la tasca, qui les ha de fer, la data límit i el lloc de la casa.',
  [FF]: 'Torna les feines de casa ja fetes, amb la tasca, qui les ha fetes, la data i els minuts que han durat.',
  [PG]: 'Torna els pagaments del pis ja fets, amb el concepte, els euros, la data, qui ha pagat i la categoria.',
  [SL]: 'Torna el saldo de cada persona del pis, amb els euros que deu, si està al dia o deu diners i la data límit per pagar.',
  [PP]: 'Torna els plans que encara han de passar, amb el pla, la data, l\'hora, el lloc, la gent que hi va i el preu per persona en euros.',
  [PS]: 'Torna els plans que ja han passat, amb el pla, la data, l\'hora, el lloc, la gent que hi va anar i el preu per persona en euros.',
  [DX]: 'Torna les coses que hem deixat a algú i encara no han tornat, amb l\'objecte, a qui, des de quan, abans de quina data s\'ha de tornar i el valor en euros.',
  [TR]: 'Torna les coses deixades que ja han tornat, amb l\'objecte, qui l\'ha tornat, la data, en quin estat i els dies que ha estat fora.',
  [FP]: 'Torna les factures que encara s\'han de pagar, amb el concepte, els euros, la data límit i l\'empresa.',
  [FG]: 'Torna les factures ja pagades, amb el concepte, els euros, la data de pagament, l\'empresa i com s\'ha pagat.',
};
const TOOLS = [
  ['Llista de la compra', [PC, CM]], ['Feines de casa', [FO, FF]], ['Despeses del pis', [PG, SL]],
  ['Plans de la setmana', [PP, PS]], ['Coses deixades', [DX, TR]], ['Factures', [FP, FG]],
];

// ---------- examples ----------
const X = [];
const A = (...e) => X.push(...e);

// Tool 1: compra
A(
  E('On he de comprar els ous?', 'botiga:s', [PC], one(PC, d('producte', 'ous'), { botiga: 'botiga' })),
  E('Quant va costar el cafè?', 'euros:n', [CM], one(CM, h('producte', 'cafè'), { euros: 'euros' })),
  E('Qui ha demanat el formatge de cabra?', 'qui:s', [PC], one(PC, h('producte', 'formatge'), { qui: 'qui_ho_demana' })),
  E('Quantes aigües amb gas he de portar?', 'unitats:i', [PC], one(PC, h('producte', 'aigua'), { unitats: 'quantitat' })),
  E('Quin dia es van comprar els iogurts?', 'dia:d', [CM], one(CM, h('producte', 'iogurt'), { dia: 'data' })),
  E('A quina botiga han anat a buscar la cervesa?', 'botiga:s', [CM], one(CM, h('producte', 'cervesa'), { botiga: 'botiga' })),
  E("Ja s'ha comprat l'oli?", 'comprat:b', [CM], yes('comprat', CM, h('producte', 'oli'))),
  E('Falta el paper de cuina?', 'falta:b', [PC], yes('falta', PC, h('producte', 'paper'))),
  E("Què ha pagat l'Íngrid?", 'producte:s', [CM], one(CM, d('qui_ho_ha_comprat', 'íngrid'), { producte: 'producte' })),
  E('Quantes coses queden?', 'total:i', [PC], cnt('total', PC)),
  E('Quantes coses hem comprat fins ara?', 'total:i', [CM], cnt('total', CM)),
  E('Quantes compres hi ha hagut aquesta setmana?', 'total:i', [CM], cnt('total', CM, rng('data', '2026-11-09', '2026-11-15'))),
  E("Quantes coses ha demanat l'Èlia?", 'total:i', [PC], cnt('total', PC, d('qui_ho_demana', 'èlia'))),
  E('Quant portem gastat?', 'euros:n', [CM], sm('euros', CM, 'euros')),
  E("Quant ha gastat l'Àngel?", 'euros:n', [CM], sm('euros', CM, 'euros', d('qui_ho_ha_comprat', 'àngel'))),
  E("Quant s'ha gastat al Mercadona aquest mes?", 'euros:n', [CM], sm('euros', CM, 'euros', and(d('botiga', 'mercadona'), rng('data', '2026-11-01', '2026-11-30')))),
  E('Quant val de mitjana cada compra?', 'euros:n', [CM], av('euros', CM, 'euros')),
  E('Què falta del Bonpreu?', 'productes:a', [PC], lst('productes', PC, 'producte', d('botiga', 'bonpreu'))),
  E('Què hem comprat els últims 7 dies?', 'productes:a', [CM], lst('productes', CM, 'producte', rng('data', '2026-11-05', '2026-11-11'))),
  E('Què han comprat dissabte passat?', 'productes:a', [CM], lst('productes', CM, 'producte', eq('data', '2026-11-07'))),
  E('Quina ha estat la compra més cara?', 'producte:s,euros:n', [CM], ext(CM, 'max_by', 'euros', { producte: 'producte', euros: 'euros' })),
  E("Què s'ha comprat per últim?", 'producte:s', [CM], ext(CM, 'max_by', 'data', { producte: 'producte' }, `.data <= "${DATE}"`)),
  E('Què demanem en més unitats?', 'producte:s,unitats:i', [PC], ext(PC, 'max_by', 'quantitat', { producte: 'producte', unitats: 'quantitat' })),
  E("Què es va comprar abans-d'ahir?", 'producte:s', [CM], one(CM, eq('data', '2026-11-09'), { producte: 'producte' })),
  E("Quant vam gastar a l'octubre?", 'euros:n', [CM], sm('euros', CM, 'euros', rng('data', '2026-10-01', '2026-10-31'))),
  E("Què es va comprar el 28 d'octubre?", 'producte:s', [CM], one(CM, eq('data', '2026-10-28'), { producte: 'producte' })),
  E('Quina ha estat la compra més barata i quant va costar?', 'producte:s,euros:n', [CM], ext(CM, 'min_by', 'euros', { producte: 'producte', euros: 'euros' })),
  E('Quantes coses falten i quantes unitats són en total?', 'total:i,unitats:i', [PC], `{total: (.${PC} | length), unitats: ([.${PC}[] | .quantitat] | add)}`),
  E('Quant hem gastat entre la compra i els pagaments del pis?', 'euros:n', [CM, PG], `{euros: ((([.${CM}[] | .euros] | add) // 0) + (([.${PG}[] | .euros] | add) // 0))}`),
  NOPE('Quin és el telèfon del Bonpreu?', 'telefon:s'),
);
// Tool 2: feines
A(
  E("Qui ha de passar l'aspiradora?", 'qui:s', [FO], one(FO, h('tasca', 'aspiradora'), { qui: 'qui_ho_fa' })),
  E("Per quan s'ha de netejar el bany?", 'data:d', [FO], one(FO, h('tasca', 'bany'), { data: 'data_limit' })),
  E('Qui va netejar el bany?', 'qui:s', [FF], one(FF, h('tasca', 'bany'), { qui: 'qui_ho_ha_fet' })),
  E('Quant va durar la bugada?', 'minuts:i', [FF], one(FF, h('tasca', 'bugada'), { minuts: 'minuts' })),
  E('On cal regar les plantes?', 'lloc:s', [FO], one(FO, h('tasca', 'plantes'), { lloc: 'lloc' })),
  E('Ja està feta la nevera?', 'feta:b', [FF], yes('feta', FF, h('tasca', 'nevera'))),
  E('Encara falta treure la brossa?', 'falta:b', [FO], yes('falta', FO, h('tasca', 'brossa'))),
  E('A qui li toca el safareig?', 'qui:s', [FO], one(FO, d('lloc', 'safareig'), { qui: 'qui_ho_fa' })),
  E('Quan es va netejar la cuina?', 'dia:d', [FF], one(FF, h('tasca', 'cuina'), { dia: 'data' })),
  E('Quantes feines queden?', 'total:i', [FO], cnt('total', FO)),
  E("Quantes coses ha fet l'Àngel?", 'total:i', [FF], cnt('total', FF, d('qui_ho_ha_fet', 'àngel'))),
  E("Quantes feines s'han de fer aquesta setmana?", 'total:i', [FO], cnt('total', FO, rng('data_limit', '2026-11-09', '2026-11-15'))),
  E('Quants minuts hem dedicat a netejar en total?', 'minuts:i', [FF], sm('minuts', FF, 'minuts')),
  E('Quants minuts ha treballat la Núria?', 'minuts:i', [FF], sm('minuts', FF, 'minuts', d('qui_ho_ha_fet', 'núria'))),
  E('Quants minuts es van dedicar la setmana passada?', 'minuts:i', [FF], sm('minuts', FF, 'minuts', rng('data', '2026-11-02', '2026-11-08'))),
  E("Què ha de fer l'Òscar?", 'tasques:a', [FO], lst('tasques', FO, 'tasca', d('qui_ho_fa', 'òscar'))),
  E('Què hi ha per fer a la cuina?', 'tasques:a', [FO], lst('tasques', FO, 'tasca', d('lloc', 'cuina'))),
  E("Què s'ha fet els últims 7 dies?", 'tasques:a', [FF], lst('tasques', FF, 'tasca', rng('data', '2026-11-05', '2026-11-11'))),
  E("Què s'ha de fer a finals de mes?", 'tasques:a', [FO], lst('tasques', FO, 'tasca', rng('data_limit', '2026-11-24', '2026-11-30'))),
  E('Quina feina va portar més estona?', 'tasca:s,minuts:i', [FF], ext(FF, 'max_by', 'minuts', { tasca: 'tasca', minuts: 'minuts' })),
  E('Quina és la feina que caduca primer?', 'tasca:s,data:d', [FO], ext(FO, 'min_by', 'data_limit', { tasca: 'tasca', data: 'data_limit' }, `.data_limit >= "${DATE}"`)),
  E("Qui ha fet l'última feina?", 'qui:s', [FF], ext(FF, 'max_by', 'data', { qui: 'qui_ho_ha_fet' }, `.data <= "${DATE}"`)),
  E('Què s\'ha de fer dilluns?', 'tasca:s', [FO], one(FO, eq('data_limit', '2026-11-16'), { tasca: 'tasca' })),
  E('Qui va fer feina dissabte passat?', 'qui:s', [FF], one(FF, eq('data', '2026-11-07'), { qui: 'qui_ho_ha_fet' })),
  E("Què toca fer d'aquí a tres dies?", 'tasca:s', [FO], one(FO, eq('data_limit', '2026-11-14'), { tasca: 'tasca' })),
  E("Quantes feines es van fer abans-d'ahir?", 'total:i', [FF], cnt('total', FF, eq('data', '2026-11-09'))),
  E('Què caduca la setmana que ve?', 'tasques:a', [FO], lst('tasques', FO, 'tasca', rng('data_limit', '2026-11-16', '2026-11-22'))),
  E("Quantes feines queden i quantes n'hem fetes?", 'pendents:i,fetes:i', [FO, FF], `{pendents: (.${FO} | length), fetes: (.${FF} | length)}`),
  E("Quan és l'excursió i qui ha de netejar el bany?", 'data:d,qui:s', [PP, FO], `{data: (first(.${PP}[] | select(${h('pla', 'excursió')})) | .data), qui: (first(.${FO}[] | select(${h('tasca', 'bany')})) | .qui_ho_fa)}`),
  NOPE('Quant costa contractar una persona de neteja?', 'euros:n'),
);
// Tool 3: despeses
A(
  E('Quant va costar la llum?', 'euros:n', [PG], one(PG, h('concepte', 'llum'), { euros: 'euros' })),
  E('Qui va pagar el lloguer?', 'qui:s', [PG], one(PG, h('concepte', 'lloguer'), { qui: 'qui_ha_pagat' })),
  E("Quant deu l'Òscar?", 'euros:n', [SL], one(SL, d('persona', 'òscar'), { euros: 'euros_que_deu' })),
  E('Fins quan té la Úrsula per pagar?', 'data:d', [SL], one(SL, d('persona', 'úrsula'), { data: 'data_limit' })),
  E('Ja està al dia la Marta?', 'al_dia:b', [SL], isv('al_dia', SL, d('persona', 'marta'), 'estat', 'al dia')),
  E("Qui va pagar l'aigua?", 'qui:s', [PG], one(PG, h('concepte', 'aigua'), { qui: 'qui_ha_pagat' })),
  E('En quina categoria van les pizzes?', 'categoria:s', [PG], one(PG, h('concepte', 'pizzes'), { categoria: 'categoria' })),
  E("Quant ens deu l'Èlia?", 'euros:n', [SL], one(SL, d('persona', 'èlia'), { euros: 'euros_que_deu' })),
  E('Encara deu alguna cosa la Núria?', 'deu:b', [SL], isv('deu', SL, d('persona', 'núria'), 'estat', 'deu')),
  E('Quants pagaments hi ha apuntats?', 'total:i', [PG], cnt('total', PG)),
  E('Quanta gent deu diners?', 'total:i', [SL], cnt('total', SL, d('estat', 'deu'))),
  E("Quants pagaments ha fet l'Àngel?", 'total:i', [PG], cnt('total', PG, d('qui_ha_pagat', 'àngel'))),
  E("Quants pagaments s'han fet aquest mes?", 'total:i', [PG], cnt('total', PG, rng('data', '2026-11-01', '2026-11-30'))),
  E("Quant s'ha gastat en total?", 'euros:n', [PG], sm('euros', PG, 'euros')),
  E('Quant ens deuen entre tots?', 'euros:n', [SL], sm('euros', SL, 'euros_que_deu')),
  E('Quant hem pagat en subministraments?', 'euros:n', [PG], sm('euros', PG, 'euros', d('categoria', 'subministraments'))),
  E('Quin és el pagament mitjà?', 'euros:n', [PG], av('euros', PG, 'euros')),
  E('Quant ha posat la Núria?', 'euros:n', [PG], sm('euros', PG, 'euros', d('qui_ha_pagat', 'núria'))),
  E('Qui deu diners?', 'persones:a', [SL], lst('persones', SL, 'persona', d('estat', 'deu'))),
  E("Què s'ha pagat els últims 7 dies?", 'conceptes:a', [PG], lst('conceptes', PG, 'concepte', rng('data', '2026-11-05', '2026-11-11'))),
  E('Quins pagaments són de menjar?', 'conceptes:a', [PG], lst('conceptes', PG, 'concepte', d('categoria', 'menjar'))),
  E('Qui deu més?', 'qui:s', [SL], ext(SL, 'max_by', 'euros_que_deu', { qui: 'persona' })),
  E('Quin és l\'últim pagament?', 'concepte:s', [PG], ext(PG, 'max_by', 'data', { concepte: 'concepte' }, `.data <= "${DATE}"`)),
  E("Què s'ha pagat ahir?", 'concepte:s', [PG], one(PG, eq('data', '2026-11-10'), { concepte: 'concepte' })),
  E("Quant es va pagar a l'octubre?", 'euros:n', [PG], sm('euros', PG, 'euros', rng('data', '2026-10-01', '2026-10-31'))),
  E('Qui ha de pagar aquesta setmana?', 'persones:a', [SL], lst('persones', SL, 'persona', and(d('estat', 'deu'), rng('data_limit', '2026-11-09', '2026-11-15')))),
  E('Què es va pagar dilluns passat?', 'concepte:s', [PG], one(PG, eq('data', '2026-11-09'), { concepte: 'concepte' })),
  E('Quin pagament ha estat el més alt i qui el va fer?', 'concepte:s,qui:s', [PG], ext(PG, 'max_by', 'euros', { concepte: 'concepte', qui: 'qui_ha_pagat' })),
  E("Quant deu l'Òscar i què li hem deixat?", 'euros:n,objecte:s', [SL, DX], `{euros: (first(.${SL}[] | select(${d('persona', 'òscar')})) | .euros_que_deu), objecte: (first(.${DX}[] | select(${d('a_qui', 'òscar')})) | .objecte)}`),
  NOPE('Quin banc té el compte del pis?', 'banc:s'),
);
// Tool 4: plans
A(
  E("A quina hora és el cinema?", 'hora:s', [PP], one(PP, h('pla', 'cinema'), { hora: 'hora' })),
  E('On va ser la sortida en bici?', 'lloc:s', [PS], one(PS, h('pla', 'bici'), { lloc: 'lloc' })),
  E('Amb qui anem a Montserrat?', 'persones:a', [PP], one(PP, h('lloc', 'montserrat'), { persones: 'amb' })),
  E('Quan és el concert?', 'dia:d', [PP], one(PP, h('pla', 'concert'), { dia: 'data' })),
  E('Qui juga el partit de bàsquet?', 'persones:a', [PP], one(PP, h('pla', 'bàsquet'), { persones: 'amb' })),
  E('Ja ha passat el teatre?', 'passat:b', [PS], yes('passat', PS, h('pla', 'teatre'))),
  E("Encara hem d'anar al metge?", 'pendent:b', [PP], yes('pendent', PP, h('pla', 'metge'))),
  E('On va ser el sopar de pizzes?', 'lloc:s', [PS], one(PS, h('pla', 'pizzes'), { lloc: 'lloc' })),
  E('Qui hi havia a la castanyada?', 'persones:a', [PS], one(PS, h('pla', 'castanyada'), { persones: 'amb' })),
  E('Quants plans tenim?', 'total:i', [PP], cnt('total', PP)),
  E("Quants plans té l'Íngrid?", 'total:i', [PP], cnt('total', PP, ina('amb', 'íngrid'))),
  E('Quants plans hi ha la setmana que ve?', 'total:i', [PP], cnt('total', PP, rng('data', '2026-11-16', '2026-11-22'))),
  E("Quant costen per persona els plans d'aquesta setmana?", 'euros:n', [PP], sm('euros', PP, 'preu', rng('data', '2026-11-09', '2026-11-15'))),
  E('Quin és el preu mitjà de les sortides que ja hem fet?', 'euros:n', [PS], av('euros', PS, 'preu')),
  E('Quants euros per cap sumen tots els plans que vénen?', 'euros:n', [PP], sm('euros', PP, 'preu')),
  E('Què farem el cap de setmana?', 'plans:a', [PP], lst('plans', PP, 'pla', rng('data', '2026-11-14', '2026-11-15'))),
  E('Quins plans té la Núria?', 'plans:a', [PP], lst('plans', PP, 'pla', ina('amb', 'núria'))),
  E('Què vam fer els últims 7 dies?', 'plans:a', [PS], lst('plans', PS, 'pla', rng('data', '2026-11-05', '2026-11-11'))),
  E('Què farem al desembre?', 'plans:a', [PP], lst('plans', PP, 'pla', `.data >= "2026-12-01"`)),
  E('Quin és el proper pla?', 'pla:s,data:d', [PP], ext(PP, 'min_by', 'data', { pla: 'pla', data: 'data' }, `.data >= "${DATE}"`)),
  E("Quin va ser l'últim pla que vam fer?", 'pla:s', [PS], ext(PS, 'max_by', 'data', { pla: 'pla' }, `.data <= "${DATE}"`)),
  E('Quin és el pla més car?', 'pla:s,euros:n', [PP], ext(PP, 'max_by', 'preu', { pla: 'pla', euros: 'preu' })),
  E('Què fem demà?', 'pla:s', [PP], one(PP, eq('data', '2026-11-12'), { pla: 'pla' })),
  E('Què vam fer dissabte passat?', 'pla:s', [PS], one(PS, eq('data', '2026-11-07'), { pla: 'pla' })),
  E('Què tenim divendres que ve?', 'pla:s', [PP], one(PP, eq('data', '2026-11-13'), { pla: 'pla' })),
  E("Què vam fer abans-d'ahir?", 'pla:s', [PS], one(PS, eq('data', '2026-11-09'), { pla: 'pla' })),
  E("Què hi ha d'aquí a tres dies?", 'pla:s', [PP], one(PP, eq('data', '2026-11-14'), { pla: 'pla' })),
  E("On és el concert i amb qui?", 'lloc:s,persones:a', [PP], one(PP, h('pla', 'concert'), { lloc: 'lloc', persones: 'amb' })),
  E('Quin dia és el concert i quan venç la llum?', 'dia_concert:d,dia_llum:d', [PP, FP], `{dia_concert: (first(.${PP}[] | select(${h('pla', 'concert')})) | .data), dia_llum: (first(.${FP}[] | select(${h('concepte', 'llum')})) | .data_limit)}`),
  NOPE('Quin temps farà dissabte?', 'temps:s'),
);
// Tool 5: deixats
A(
  E('Qui té el taladre?', 'qui:s', [DX], one(DX, h('objecte', 'taladre'), { qui: 'a_qui' })),
  E('Quan s\'ha de tornar la bicicleta?', 'data:d', [DX], one(DX, h('objecte', 'bicicleta'), { data: 'tornar_abans' })),
  E("Qui va tornar l'altaveu?", 'qui:s', [TR], one(TR, h('objecte', 'altaveu'), { qui: 'qui_ho_ha_tornat' })),
  E('En quin estat va tornar el sac de dormir?', 'estat:s', [TR], one(TR, h('objecte', 'sac'), { estat: 'estat' })),
  E('Ja ha tornat el projector?', 'tornat:b', [TR], yes('tornat', TR, h('objecte', 'projector'))),
  E('Encara falta la tenda?', 'falta:b', [DX], yes('falta', DX, h('objecte', 'tenda'))),
  E("Qui s'ha quedat l'escala?", 'qui:s', [DX], one(DX, h('objecte', 'escala'), { qui: 'a_qui' })),
  E('Quan va tornar la Núria la novel·la?', 'dia:d', [TR], one(TR, h('objecte', 'novel'), { dia: 'data_retorn' })),
  E("Què se n'ha endut la Íngrid?", 'objecte:s', [DX], one(DX, d('a_qui', 'íngrid'), { objecte: 'objecte' })),
  E('Quina cosa ens han tornat feta malbé?', 'objecte:s', [TR], one(TR, d('estat', 'malmès'), { objecte: 'objecte' })),
  E('Quantes coses tenim fora?', 'total:i', [DX], cnt('total', DX)),
  E("Quantes coses té l'Àngel?", 'total:i', [DX], cnt('total', DX, d('a_qui', 'àngel'))),
  E("Quantes coses ja haurien d'haver tornat?", 'total:i', [DX], cnt('total', DX, `.tornar_abans < "${DATE}"`)),
  E('Quantes coses ens tornen aquesta setmana?', 'total:i', [DX], cnt('total', DX, rng('tornar_abans', '2026-11-09', '2026-11-15'))),
  E('Quant val tot el que tenim deixat?', 'euros:n', [DX], sm('euros', DX, 'valor_euros')),
  E('Quants dies de mitjana tarden a tornar les coses?', 'dies:n', [TR], av('dies', TR, 'dies_fora')),
  E("Quant val el que té l'Àngel?", 'euros:n', [DX], sm('euros', DX, 'valor_euros', d('a_qui', 'àngel'))),
  E("Què hem deixat a l'Àngel?", 'objectes:a', [DX], lst('objectes', DX, 'objecte', d('a_qui', 'àngel'))),
  E('Què s\'ha de tornar la setmana que ve?', 'objectes:a', [DX], lst('objectes', DX, 'objecte', rng('tornar_abans', '2026-11-16', '2026-11-22'))),
  E('Què ha tornat els últims 7 dies?', 'objectes:a', [TR], lst('objectes', TR, 'objecte', rng('data_retorn', '2026-11-05', '2026-11-11'))),
  E("Què s'ha de tornar a finals de mes?", 'objectes:a', [DX], lst('objectes', DX, 'objecte', rng('tornar_abans', '2026-11-24', '2026-11-30'))),
  E('Què és el més valuós que hem deixat?', 'objecte:s,euros:n', [DX], ext(DX, 'max_by', 'valor_euros', { objecte: 'objecte', euros: 'valor_euros' })),
  E('Qui va trigar més a tornar?', 'qui:s,dies:i', [TR], ext(TR, 'max_by', 'dies_fora', { qui: 'qui_ho_ha_tornat', dies: 'dies_fora' })),
  E('Quina és la propera cosa que ens han de tornar?', 'objecte:s,data:d', [DX], ext(DX, 'min_by', 'tornar_abans', { objecte: 'objecte', data: 'tornar_abans' }, `.tornar_abans >= "${DATE}"`)),
  E('Què es va tornar dissabte passat?', 'objecte:s', [TR], one(TR, eq('data_retorn', '2026-11-07'), { objecte: 'objecte' })),
  E('Què toca tornar divendres que ve?', 'objecte:s', [DX], one(DX, eq('tornar_abans', '2026-11-13'), { objecte: 'objecte' })),
  E("Què es va tornar el 22 d'octubre?", 'objecte:s', [TR], one(TR, eq('data_retorn', '2026-10-22'), { objecte: 'objecte' })),
  E('Qui té la càmera i fins quan?', 'qui:s,data:d', [DX], one(DX, h('objecte', 'càmera'), { qui: 'a_qui', data: 'tornar_abans' })),
  E("Què té la Úrsula nostre i què ha demanat que comprem?", 'objecte:s,producte:s', [DX, PC], `{objecte: (first(.${DX}[] | select(${d('a_qui', 'úrsula')})) | .objecte), producte: (first(.${PC}[] | select(${d('qui_ho_demana', 'úrsula')})) | .producte)}`),
  NOPE('De quin color és la bicicleta?', 'color:s'),
);
// Tool 6: factures
A(
  E('Quan caduca la factura de la llum?', 'data:d', [FP], one(FP, h('concepte', 'llum'), { data: 'data_limit' })),
  E("Quant és l'assegurança del cotxe?", 'euros:n', [FP], one(FP, h('concepte', 'cotxe'), { euros: 'euros' })),
  E('A qui pagarem el gas?', 'empresa:s', [FP], one(FP, h('concepte', 'gas'), { empresa: 'empresa' })),
  E('Com es va pagar la comunitat?', 'forma:s', [FG], one(FG, h('concepte', 'comunitat'), { forma: 'forma_pagament' })),
  E("Ja s'ha pagat la comunitat?", 'pagada:b', [FG], yes('pagada', FG, h('concepte', 'comunitat'))),
  E('Falta pagar la taxa de residus?', 'falta:b', [FP], yes('falta', FP, h('concepte', 'residus'))),
  E("Encara ens falta l'impost de circulació?", 'falta:b', [FP], yes('falta', FP, h('concepte', 'impost'))),
  E('Quan vam pagar la taxa de residus?', 'dia:d', [FG], one(FG, h('concepte', 'residus'), { dia: 'data_pagament' })),
  E("Quant ens va costar el mòbil de l'octubre?", 'euros:n', [FG], one(FG, h('concepte', 'mòbil'), { euros: 'euros' })),
  E('Quantes factures queden?', 'total:i', [FP], cnt('total', FP)),
  E('Quantes factures venen aquesta setmana?', 'total:i', [FP], cnt('total', FP, rng('data_limit', '2026-11-09', '2026-11-15'))),
  E('Quantes factures són de Mapfre?', 'total:i', [FP], cnt('total', FP, d('empresa', 'mapfre'))),
  E('Quant ens falta per pagar?', 'euros:n', [FP], sm('euros', FP, 'euros')),
  E('Quant hem pagat en total?', 'euros:n', [FG], sm('euros', FG, 'euros')),
  E("Quant s'ha de pagar a Mapfre en total?", 'euros:n', [FP], sm('euros', FP, 'euros', d('empresa', 'mapfre'))),
  E('Quant vam pagar el mes passat?', 'euros:n', [FG], sm('euros', FG, 'euros', rng('data_pagament', '2026-10-01', '2026-10-31'))),
  E('Què s\'ha de pagar la setmana que ve?', 'conceptes:a', [FP], lst('conceptes', FP, 'concepte', rng('data_limit', '2026-11-16', '2026-11-22'))),
  E('Quines factures van domiciliades?', 'conceptes:a', [FG], lst('conceptes', FG, 'concepte', d('forma_pagament', 'domiciliat'))),
  E('Què hem de pagar al desembre?', 'conceptes:a', [FP], lst('conceptes', FP, 'concepte', `.data_limit >= "2026-12-01"`)),
  E('Què cal pagar a finals de mes?', 'conceptes:a', [FP], lst('conceptes', FP, 'concepte', rng('data_limit', '2026-11-24', '2026-11-30'))),
  E('Quina és la factura més grossa que falta?', 'concepte:s,euros:n', [FP], ext(FP, 'max_by', 'euros', { concepte: 'concepte', euros: 'euros' })),
  E('Quina és la propera a vèncer?', 'concepte:s,data:d', [FP], ext(FP, 'min_by', 'data_limit', { concepte: 'concepte', data: 'data_limit' }, `.data_limit >= "${DATE}"`)),
  E("Què es va pagar ahir?", 'concepte:s', [FG], one(FG, eq('data_pagament', '2026-11-10'), { concepte: 'concepte' })),
  E('Què venç demà?', 'concepte:s', [FP], one(FP, eq('data_limit', '2026-11-12'), { concepte: 'concepte' })),
  E('Què cal pagar dilluns?', 'concepte:s', [FP], one(FP, eq('data_limit', '2026-11-16'), { concepte: 'concepte' })),
  E("Què vam pagar el 14 d'octubre?", 'concepte:s', [FG], one(FG, eq('data_pagament', '2026-10-14'), { concepte: 'concepte' })),
  E('Quantes en falten i quant sumen?', 'total:i,euros:n', [FP], `{total: (.${FP} | length), euros: (([.${FP}[] | .euros] | add) // 0)}`),
  E('Quant falta per pagar de factures i quant ens deuen entre tots?', 'factures:n,deutes:n', [FP, SL], `{factures: (([.${FP}[] | .euros] | add) // 0), deutes: (([.${SL}[] | .euros_que_deu] | add) // 0)}`),
  NOPE("Quin és l'IBAN de la comunitat?", 'iban:s'),
);

// ---------- verification ----------
const lower = v => typeof v === 'string' ? v.replace(/[ÀÈÉÍÒÓÚÇ]/g, c => c.toLowerCase())
  : Array.isArray(v) ? v.map(lower) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).map(([k, x]) => [k, lower(x)])) : v;

const keep = []; let dropped = 0; const lines = [];
X.forEach((ex, i) => {
  if (ex.filter === null) { keep.push(ex); lines.push(`${i}\t${ex.question}\t(sense resposta)`); return; }
  const input = {}; ex.queries.forEach(q => input[q] = T[q]);
  const r = spawnSync('jq', ['-c', ex.filter], { input: JSON.stringify(lower(input)), encoding: 'utf8' });
  let ok = r.status === 0 && r.stdout.trim().split('\n').length === 1 && r.stdout.trim() !== '';
  let out = null;
  if (ok) {
    out = JSON.parse(r.stdout);
    const want = Object.keys(ex.schema.properties).sort().join(',');
    ok = out && typeof out === 'object' && !Array.isArray(out) && Object.keys(out).sort().join(',') === want && Object.values(out).every(v => v !== null && v !== undefined);
  }
  lines.push(`${i}\t${ok ? 'OK ' : 'BAD'}\t${ex.question}\t${ok ? JSON.stringify(out) : r.stderr + r.stdout}`);
  if (ok) keep.push(ex); else dropped++;
});
fs.writeFileSync(__dirname + '/t33_check.txt', lines.join('\n') + '\n');
const tools = TOOLS.map(([name, qs]) => ({ name, queries: qs.map(q => ({ name: q, description: DESC[q], records: T[q] })) }));
fs.writeFileSync(__dirname + '/t33.json', JSON.stringify({ date: DATE, tools, examples: keep }, null, 1));
console.log('kept', keep.length, 'dropped', dropped, 'total', X.length);
