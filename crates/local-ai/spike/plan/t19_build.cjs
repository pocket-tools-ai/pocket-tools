const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2026-11-05';

const T = { s: 'string', n: 'number', i: 'integer', b: 'boolean', a: 'array', d: 'date' };
function schema(spec) {
  const properties = {};
  for (const [k, t] of Object.entries(spec)) {
    if (t === 'a') properties[k] = { type: 'array', items: { type: 'string' } };
    else if (t === 'd') properties[k] = { type: 'string', description: 'AAAA-MM-DD' };
    else properties[k] = { type: T[t] };
  }
  return { type: 'object', properties, required: Object.keys(spec) };
}
const ex = (question, spec, queries, filter) => ({ question, schema: schema(spec), queries, filter });
const none = (question, spec) => ex(question, spec, [], null);

// ---------- data ----------
const piano = [
  { data: '2026-10-12', qui: 'Marta', peca: 'Minuet en sol', minuts: 20, amb_metronom: true },
  { data: '2026-10-19', qui: 'Pau', peca: 'Per a Elisa', minuts: 35, amb_metronom: false },
  { data: '2026-10-22', qui: 'Júlia', peca: 'Sonatina en do', minuts: 20, amb_metronom: true },
  { data: '2026-10-27', qui: 'Marta', peca: 'Clair de lune', minuts: 40, amb_metronom: true },
  { data: '2026-10-30', qui: 'Júlia', peca: 'Gymnopédie núm. 1', minuts: 25, amb_metronom: false },
  { data: '2026-11-01', qui: 'Marta', peca: 'Minuet en sol', minuts: 25, amb_metronom: true },
  { data: '2026-11-02', qui: 'Pau', peca: 'Per a Elisa', minuts: 30, amb_metronom: true },
  { data: '2026-11-03', qui: 'Marta', peca: 'Clair de lune', minuts: 45, amb_metronom: false },
  { data: '2026-11-04', qui: 'Júlia', peca: 'Gymnopédie núm. 1', minuts: 30, amb_metronom: true },
  { data: '2026-11-05', qui: 'Pau', peca: 'Sonatina en do', minuts: 15, amb_metronom: false },
];
const guitar = [
  { data: '2026-10-01', alumne: 'Júlia', professor: 'Jordi', tema: 'acords oberts', preu: 18, pagada: true },
  { data: '2026-10-08', alumne: 'Arnau', professor: 'Neus', tema: 'escales pentatòniques', preu: 20, pagada: true },
  { data: '2026-10-15', alumne: 'Júlia', professor: 'Jordi', tema: 'ritme i rasgueig', preu: 18, pagada: true },
  { data: '2026-10-22', alumne: 'Arnau', professor: 'Neus', tema: 'acords amb cella', preu: 20, pagada: false },
  { data: '2026-10-29', alumne: 'Laia', professor: 'Jordi', tema: 'acords oberts', preu: 18, pagada: true },
  { data: '2026-11-03', alumne: 'Júlia', professor: 'Jordi', tema: 'ritme i rasgueig', preu: 18, pagada: false },
  { data: '2026-11-05', alumne: 'Arnau', professor: 'Neus', tema: 'escales pentatòniques', preu: 20, pagada: false },
  { data: '2026-11-10', alumne: 'Laia', professor: 'Jordi', tema: 'fingerpicking', preu: 22, pagada: false },
  { data: '2026-11-12', alumne: 'Júlia', professor: 'Jordi', tema: 'fingerpicking', preu: 22, pagada: false },
  { data: '2026-11-19', alumne: 'Arnau', professor: 'Neus', tema: 'solo de blues', preu: 30, pagada: false },
  { data: '2026-11-26', alumne: 'Laia', professor: 'Neus', tema: 'solo de blues', preu: 25, pagada: false },
];
const dibuix = [
  { data: '2026-10-03', tema: 'paisatge de tardor', tecnica: 'aquarel·la', assistents: ['Anna', 'Roger', 'Montse'], sala: 'Sala Gran' },
  { data: '2026-10-10', tema: 'retrat', tecnica: 'carbó', assistents: ['Anna', 'Montse'], sala: 'Aula 2' },
  { data: '2026-10-17', tema: 'natura morta', tecnica: 'pastel', assistents: ['Roger', 'Clara', 'Montse', 'Biel'], sala: 'Sala Gran' },
  { data: '2026-10-24', tema: 'perspectiva', tecnica: 'llapis', assistents: ['Anna', 'Clara'], sala: 'Aula 2' },
  { data: '2026-10-31', tema: 'caricatures', tecnica: 'retolador', assistents: ['Biel', 'Roger', 'Anna'], sala: 'Sala Gran' },
  { data: '2026-11-07', tema: 'mans i peus', tecnica: 'carbó', assistents: ['Montse', 'Clara', 'Biel', 'Anna'], sala: 'Aula 2' },
  { data: '2026-11-10', tema: 'ombres', tecnica: 'llapis', assistents: ['Clara', 'Roger'], sala: 'Aula 2' },
  { data: '2026-11-14', tema: 'paisatge urbà', tecnica: 'aquarel·la', assistents: ['Anna', 'Biel', 'Roger', 'Montse'], sala: 'Sala Gran' },
  { data: '2026-11-21', tema: 'animals', tecnica: 'pastel', assistents: ['Clara', 'Montse'], sala: 'Sala Gran' },
];
const teixit = [
  { nom: 'Bufanda gris', qui: 'Montse', llana: 'merino', cabdells: 4, data_inici: '2026-09-28', acabat: true },
  { nom: 'Jersei per al Biel', qui: 'Montse', llana: 'cotó', cabdells: 12, data_inici: '2026-10-05', acabat: false },
  { nom: 'Mitjons de Nadal', qui: 'Pilar', llana: "llana d'ovella", cabdells: 2, data_inici: '2026-10-14', acabat: true },
  { nom: "Gorra d'orelles", qui: 'Pilar', llana: 'acrílic', cabdells: 2, data_inici: '2026-10-20', acabat: false },
  { nom: 'Manta de ganxet', qui: 'Núria', llana: 'cotó', cabdells: 15, data_inici: '2026-09-30', acabat: false },
  { nom: 'Guants verds', qui: 'Núria', llana: 'merino', cabdells: 3, data_inici: '2026-10-25', acabat: true },
  { nom: 'Xal de mohair', qui: 'Montse', llana: 'mohair', cabdells: 5, data_inici: '2026-11-01', acabat: false },
  { nom: 'Barret blau', qui: 'Pilar', llana: 'merino', cabdells: 2, data_inici: '2026-11-03', acabat: false },
  { nom: 'Coixí de ganxet', qui: 'Núria', llana: 'cotó', cabdells: 6, data_inici: '2026-11-04', acabat: false },
  { nom: "Jersei d'infant", qui: 'Montse', llana: "llana d'ovella", cabdells: 7, data_inici: '2026-10-10', acabat: true },
];
const podcasts = [
  { titol: "L'origen de la sardana", programa: 'Històries de casa', minuts: 42, recomanat_per: 'Núria', escoltat: true, data_afegit: '2026-09-30' },
  { titol: 'Les cases de colònies', programa: 'Històries de casa', minuts: 55, recomanat_per: 'Pau', escoltat: false, data_afegit: '2026-10-08' },
  { titol: 'Com funciona un volcà', programa: 'Ciència de butxaca', minuts: 25, recomanat_per: 'Laia', escoltat: true, data_afegit: '2026-10-15' },
  { titol: 'El cervell dorm', programa: 'Ciència de butxaca', minuts: 30, recomanat_per: 'Laia', escoltat: false, data_afegit: '2026-10-22' },
  { titol: 'Entrevista amb una lutier', programa: 'Converses de plaça', minuts: 70, recomanat_per: 'Núria', escoltat: false, data_afegit: '2026-10-28' },
  { titol: 'Les festes majors', programa: 'Converses de plaça', minuts: 65, recomanat_per: 'Marta', escoltat: true, data_afegit: '2026-11-01' },
  { titol: 'Receptes de la padrina', programa: 'Cuina i memòria', minuts: 38, recomanat_per: 'Marta', escoltat: false, data_afegit: '2026-11-02' },
  { titol: 'El mercat de Sants', programa: 'Cuina i memòria', minuts: 45, recomanat_per: 'Pau', escoltat: false, data_afegit: '2026-11-04' },
  { titol: 'La ràdio dels vuitanta', programa: 'Històries de casa', minuts: 50, recomanat_per: 'Núria', escoltat: true, data_afegit: '2026-10-18' },
  { titol: 'Per què plou', programa: 'Ciència de butxaca', minuts: 20, recomanat_per: 'Laia', escoltat: false, data_afegit: '2026-11-05' },
];
const museus = [
  { museu: 'Museu Picasso', ciutat: 'Barcelona', data: '2026-10-03', entrada_euros: 14, amb: ['Marta', 'Pau'] },
  { museu: "Museu d'Història de Barcelona", ciutat: 'Barcelona', data: '2026-10-11', entrada_euros: 6, amb: ['Laia'] },
  { museu: 'Museu de Girona', ciutat: 'Girona', data: '2026-10-17', entrada_euros: 6, amb: ['Marta', 'Laia', 'Arnau'] },
  { museu: 'Museu Dalí', ciutat: 'Figueres', data: '2026-10-25', entrada_euros: 15, amb: ['Pau', 'Arnau'] },
  { museu: 'Museu Cau Ferrat', ciutat: 'Sitges', data: '2026-10-29', entrada_euros: 7, amb: ['Marta', 'Pau', 'Arnau'] },
  { museu: 'Museu Marès', ciutat: 'Barcelona', data: '2026-11-01', entrada_euros: 5, amb: ['Marta'] },
  { museu: 'Museu del Joguet', ciutat: 'Figueres', data: '2026-11-08', entrada_euros: 8, amb: ['Laia', 'Arnau', 'Marta'] },
  { museu: 'CosmoCaixa', ciutat: 'Barcelona', data: '2026-11-14', entrada_euros: 7, amb: ['Pau', 'Laia'] },
  { museu: 'Museu Episcopal de Vic', ciutat: 'Vic', data: '2026-11-21', entrada_euros: 8, amb: ['Marta', 'Pau'] },
  { museu: "Museu Nacional d'Art de Catalunya", ciutat: 'Barcelona', data: '2026-12-05', entrada_euros: 12, amb: ['Arnau', 'Laia'] },
];

const D = {
  practica_piano: piano, classes_guitarra: guitar, classe_dibuix: dibuix,
  projectes_teixit: teixit, llista_podcasts: podcasts, visites_museus: museus,
};
const desc = {
  practica_piano: 'Torna les sessions de pràctica de piano: la data, qui toca, la peça, els minuts que dura i si s\'ha tocat amb metrònom.',
  classes_guitarra: 'Torna les classes de guitarra: la data, l\'alumne, el professor, el tema, el preu en euros i si ja s\'ha pagat.',
  classe_dibuix: 'Torna les classes de dibuix: la data, el tema, la tècnica, la llista de persones que hi assisteixen i la sala.',
  projectes_teixit: 'Torna els projectes de teixit: el nom, qui el fa, la llana, quants cabdells porta, quan es va començar i si ja està acabat.',
  llista_podcasts: 'Torna els podcasts de la llista: el títol, el programa, els minuts que dura, qui l\'ha recomanat, si ja s\'ha escoltat i quan es va afegir.',
  visites_museus: 'Torna les visites a museus: el museu, la ciutat, la data, el preu de l\'entrada en euros i la llista de persones que hi van.',
};
const tools = [
  ['Pràctica de piano', 'practica_piano'], ['Classes de guitarra', 'classes_guitarra'],
  ['Classe de dibuix', 'classe_dibuix'], ['Projectes de teixit', 'projectes_teixit'],
  ['Llista de podcasts', 'llista_podcasts'], ['Visites a museus', 'visites_museus'],
].map(([name, q]) => ({ name, queries: [{ name: q, description: desc[q], records: D[q] }] }));

// ---------- examples ----------
const E = [];
const P = '.practica_piano', G = '.classes_guitarra', R = '.classe_dibuix', K = '.projectes_teixit', C = '.llista_podcasts', M = '.visites_museus';
const lc = (f, v) => `(${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `(${f} | ascii_downcase | contains("${v}"))`;
const anyIn = (f, v) => `any(${f}[]; ascii_downcase == "${v}")`;

// ===== piano =====
const pq = ['practica_piano'];
E.push(
  ex('Què va tocar la Júlia el 4 de novembre?', { peca: 's' }, pq, `first(${P}[] | select(${lc('.qui','júlia')} and .data == "2026-11-04")) | {peca: .peca}`),
  ex('Minuts de pràctica del Pau el 2 de novembre', { minuts: 'i' }, pq, `first(${P}[] | select(${lc('.qui','pau')} and .data == "2026-11-02")) | {minuts: .minuts}`),
  ex('La Marta va tocar amb metrònom el dia 3?', { amb_metronom: 'b' }, pq, `first(${P}[] | select(${lc('.qui','marta')} and .data == "2026-11-03")) | {amb_metronom: .amb_metronom}`),
  ex('Quin dia va tocar la Júlia la sonatina?', { dia: 'd' }, pq, `first(${P}[] | select(${lc('.qui','júlia')} and ${has('.peca','sonatina')})) | {dia: .data}`),
  ex("Qui va tocar el Per a Elisa el 19 d'octubre?", { qui: 's' }, pq, `first(${P}[] | select(${has('.peca','per a elisa')} and .data == "2026-10-19")) | {qui: .qui}`),
  ex("Durada de la sessió de la Marta del 27 d'octubre", { minuts: 'i' }, pq, `first(${P}[] | select(${lc('.qui','marta')} and .data == "2026-10-27")) | {minuts: .minuts}`),
  ex('I el Pau, què ha tocat avui?', { peca: 's' }, pq, `first(${P}[] | select(${lc('.qui','pau')} and .data == "${DATE}")) | {peca: .peca}`),
  ex('Quantes vegades ha tocat la Marta?', { sessions: 'i' }, pq, `{sessions: ([${P}[] | select(${lc('.qui','marta')})] | length)}`),
  ex('Quantes sessions hi ha apuntades en total?', { total: 'i' }, pq, `{total: (${P} | length)}`),
  ex('Nombre de sessions amb metrònom', { sessions: 'i' }, pq, `{sessions: ([${P}[] | select(.amb_metronom)] | length)}`),
  ex('Quantes sessions hi ha hagut de Per a Elisa?', { sessions: 'i' }, pq, `{sessions: ([${P}[] | select(${has('.peca','per a elisa')})] | length)}`),
  ex('Total de minuts de piano del Pau', { minuts: 'n' }, pq, `{minuts: (([${P}[] | select(${lc('.qui','pau')}) | .minuts] | add) // 0)}`),
  ex('Quants minuts ha tocat la Júlia en total?', { minuts: 'n' }, pq, `{minuts: (([${P}[] | select(${lc('.qui','júlia')}) | .minuts] | add) // 0)}`),
  ex('Mitjana de minuts per sessió de la Marta', { mitjana: 'n' }, pq, `{mitjana: ([${P}[] | select(${lc('.qui','marta')}) | .minuts] | add / length)}`),
  ex('Quant dura de mitjana una sessió?', { mitjana: 'n' }, pq, `{mitjana: ([${P}[] | .minuts] | add / length)}`),
  ex('Quines peces ha tocat la Marta?', { peces: 'a' }, pq, `{peces: ([${P}[] | select(${lc('.qui','marta')}) | .peca] | unique)}`),
  ex('Qui ha tocat més de 30 minuts seguits?', { noms: 'a' }, pq, `{noms: ([${P}[] | select(.minuts > 30) | .qui] | unique)}`),
  ex('Dies de pràctica sense metrònom', { dies: 'a' }, pq, `{dies: [${P}[] | select(.amb_metronom | not) | .data]}`),
  ex('Què ha tocat el Pau?', { peces: 'a' }, pq, `{peces: ([${P}[] | select(${lc('.qui','pau')}) | .peca] | unique)}`),
  ex('Quina ha estat la sessió més llarga?', { qui: 's', minuts: 'i' }, pq, `${P} | max_by(.minuts) | {qui: .qui, minuts: .minuts}`),
  ex('Quan va ser la darrera vegada que va tocar la Júlia i què?', { dia: 'd', peca: 's' }, pq, `[${P}[] | select(${lc('.qui','júlia')} and .data <= "${DATE}")] | max_by(.data) | {dia: .data, peca: .peca}`),
  ex('Sessió més curta registrada', { qui: 's', minuts: 'i' }, pq, `${P} | min_by(.minuts) | {qui: .qui, minuts: .minuts}`),
  ex('Quants minuts hem tocat aquesta setmana?', { minuts: 'n' }, pq, `{minuts: (([${P}[] | select(.data >= "2026-11-02" and .data <= "2026-11-08") | .minuts] | add) // 0)}`),
  ex('Qui va tocar ahir?', { qui: 's' }, pq, `first(${P}[] | select(.data == "2026-11-04")) | {qui: .qui}`),
  ex('Quantes sessions vam fer la setmana passada?', { sessions: 'i' }, pq, `{sessions: ([${P}[] | select(.data >= "2026-10-26" and .data <= "2026-11-01")] | length)}`),
  ex('Peces tocades els últims 7 dies', { peces: 'a' }, pq, `{peces: ([${P}[] | select(.data >= "2026-10-30" and .data <= "${DATE}") | .peca] | unique)}`),
  ex('Aquest mes, quants minuts i quantes sessions ha fet la Marta?', { minuts: 'n', sessions: 'i' }, pq, `{minuts: (([${P}[] | select(${lc('.qui','marta')} and .data >= "2026-11-01" and .data <= "2026-11-30") | .minuts] | add) // 0), sessions: ([${P}[] | select(${lc('.qui','marta')} and .data >= "2026-11-01" and .data <= "2026-11-30")] | length)}`),
  ex('Quin dia i quants minuts va durar la sessió més llarga?', { dia: 'd', minuts: 'i' }, pq, `${P} | max_by(.minuts) | {dia: .data, minuts: .minuts}`),
  ex('Quants minuts de piano ha fet la Júlia i quantes classes de guitarra té?', { minuts: 'n', classes: 'i' }, ['practica_piano', 'classes_guitarra'], `{minuts: (([${P}[] | select(${lc('.qui','júlia')}) | .minuts] | add) // 0), classes: ([${G}[] | select(${lc('.alumne','júlia')})] | length)}`),
  none('Quina nota li ha posat la professora al Pau?', { nota: 'n' }),
);

// ===== guitar =====
const gq = ['classes_guitarra'];
E.push(
  ex("Què fem a la classe d'avui de l'Arnau?", { tema: 's' }, gq, `first(${G}[] | select(${lc('.alumne','arnau')} and .data == "${DATE}")) | {tema: .tema}`),
  ex('Quant costa la classe de la Laia del 10 de novembre?', { euros: 'n' }, gq, `first(${G}[] | select(${lc('.alumne','laia')} and .data == "2026-11-10")) | {euros: .preu}`),
  ex('Qui és el professor de la Júlia?', { professor: 's' }, gq, `first(${G}[] | select(${lc('.alumne','júlia')})) | {professor: .professor}`),
  ex("L'Arnau ja ha pagat la classe del 22 d'octubre?", { pagada: 'b' }, gq, `first(${G}[] | select(${lc('.alumne','arnau')} and .data == "2026-10-22")) | {pagada: .pagada}`),
  ex('Quin dia és la classe de fingerpicking de la Júlia?', { dia: 'd' }, gq, `first(${G}[] | select(${lc('.alumne','júlia')} and ${has('.tema','fingerpicking')})) | {dia: .data}`),
  ex('Qui té classe el 19 de novembre?', { alumne: 's' }, gq, `first(${G}[] | select(.data == "2026-11-19")) | {alumne: .alumne}`),
  ex("Tema de la classe de la Laia del 29 d'octubre", { tema: 's' }, gq, `first(${G}[] | select(${lc('.alumne','laia')} and .data == "2026-10-29")) | {tema: .tema}`),
  ex("Quantes classes té l'Arnau?", { classes: 'i' }, gq, `{classes: ([${G}[] | select(${lc('.alumne','arnau')})] | length)}`),
  ex('Quantes classes hi ha programades en total?', { total: 'i' }, gq, `{total: (${G} | length)}`),
  ex('Nombre de classes sense pagar', { classes: 'i' }, gq, `{classes: ([${G}[] | select(.pagada | not)] | length)}`),
  ex("Quantes classes dóna en Jordi?", { classes: 'i' }, gq, `{classes: ([${G}[] | select(${lc('.professor','jordi')})] | length)}`),
  ex('Quants euros deu la Júlia de classes pendents?', { euros: 'n' }, gq, `{euros: (([${G}[] | select(${lc('.alumne','júlia')} and (.pagada | not)) | .preu] | add) // 0)}`),
  ex("Total d'euros pagats per l'Arnau", { euros: 'n' }, gq, `{euros: (([${G}[] | select(${lc('.alumne','arnau')} and .pagada) | .preu] | add) // 0)}`),
  ex('Quant val de mitjana una classe amb la Neus?', { mitjana: 'n' }, gq, `{mitjana: ([${G}[] | select(${lc('.professor','neus')}) | .preu] | add / length)}`),
  ex('Quant queda per pagar en total?', { euros: 'n' }, gq, `{euros: (([${G}[] | select(.pagada | not) | .preu] | add) // 0)}`),
  ex('Qui té alguna classe pendent de pagar?', { alumnes: 'a' }, gq, `{alumnes: ([${G}[] | select(.pagada | not) | .alumne] | unique)}`),
  ex("Quins temes treballa amb en Jordi?", { temes: 'a' }, gq, `{temes: ([${G}[] | select(${lc('.professor','jordi')}) | .tema] | unique)}`),
  ex('Dates de les classes de la Laia', { dies: 'a' }, gq, `{dies: [${G}[] | select(${lc('.alumne','laia')}) | .data]}`),
  ex('Temes de les classes que costen més de 20 euros', { temes: 'a' }, gq, `{temes: ([${G}[] | select(.preu > 20) | .tema] | unique)}`),
  ex('Quina és la classe més cara?', { dia: 'd', euros: 'n' }, gq, `${G} | max_by(.preu) | {dia: .data, euros: .preu}`),
  ex('Quan és la següent classe de la Laia?', { dia: 'd' }, gq, `[${G}[] | select(${lc('.alumne','laia')} and .data >= "${DATE}")] | min_by(.data) | {dia: .data}`),
  ex("Quina va ser l'última classe de la Júlia i de què va?", { dia: 'd', tema: 's' }, gq, `[${G}[] | select(${lc('.alumne','júlia')} and .data <= "${DATE}")] | max_by(.data) | {dia: .data, tema: .tema}`),
  ex('Quantes classes tenim aquesta setmana?', { classes: 'i' }, gq, `{classes: ([${G}[] | select(.data >= "2026-11-02" and .data <= "2026-11-08")] | length)}`),
  ex('Qui té classe la setmana que ve?', { alumnes: 'a' }, gq, `{alumnes: [${G}[] | select(.data >= "2026-11-09" and .data <= "2026-11-15") | .alumne]}`),
  ex("Quant s'ha de pagar de classes aquest mes?", { euros: 'n' }, gq, `{euros: (([${G}[] | select(.data >= "2026-11-01" and .data <= "2026-11-30") | .preu] | add) // 0)}`),
  ex('Quantes classes va haver-hi la setmana passada?', { classes: 'i' }, gq, `{classes: ([${G}[] | select(.data >= "2026-10-26" and .data <= "2026-11-01")] | length)}`),
  ex('Quantes classes té la Júlia i quant paga en total?', { classes: 'i', euros: 'n' }, gq, `{classes: ([${G}[] | select(${lc('.alumne','júlia')})] | length), euros: (([${G}[] | select(${lc('.alumne','júlia')}) | .preu] | add) // 0)}`),
  ex('Quan és la darrera classe i amb quin professor?', { dia: 'd', professor: 's' }, gq, `${G} | max_by(.data) | {dia: .data, professor: .professor}`),
  ex('Quin tema de dibuix toca el 10 de novembre i quant val la guitarra de la Laia aquell dia?', { tema: 's', euros: 'n' }, ['classe_dibuix', 'classes_guitarra'], `{tema: (first(${R}[] | select(.data == "2026-11-10")) | .tema), euros: (first(${G}[] | select(${lc('.alumne','laia')} and .data == "2026-11-10")) | .preu)}`),
  none("Quantes cordes té la guitarra de l'Arnau?", { cordes: 'i' }),
);

// ===== drawing =====
const rq = ['classe_dibuix'];
const nA = '(.assistents | length)';
E.push(
  ex('Quina tècnica fem el 14 de novembre?', { tecnica: 's' }, rq, `first(${R}[] | select(.data == "2026-11-14")) | {tecnica: .tecnica}`),
  ex('On és la classe de dibuix del 7 de novembre?', { sala: 's' }, rq, `first(${R}[] | select(.data == "2026-11-07")) | {sala: .sala}`),
  ex('Qui ve a dibuixar el 21 de novembre?', { assistents: 'a' }, rq, `first(${R}[] | select(.data == "2026-11-21")) | {assistents: .assistents}`),
  ex('Quin dia vam fer caricatures?', { dia: 'd' }, rq, `first(${R}[] | select(${has('.tema','caricatures')})) | {dia: .data}`),
  ex("Tema de la classe del 24 d'octubre", { tema: 's' }, rq, `first(${R}[] | select(.data == "2026-10-24")) | {tema: .tema}`),
  ex('A quina sala fem el retrat?', { sala: 's' }, rq, `first(${R}[] | select(${has('.tema','retrat')})) | {sala: .sala}`),
  ex('Amb què vam pintar la natura morta?', { tecnica: 's' }, rq, `first(${R}[] | select(${has('.tema','natura morta')})) | {tecnica: .tecnica}`),
  ex('A quantes classes ha anat la Montse?', { classes: 'i' }, rq, `{classes: ([${R}[] | select(${anyIn('.assistents','montse')})] | length)}`),
  ex('Quantes classes de dibuix hi ha en total?', { total: 'i' }, rq, `{total: (${R} | length)}`),
  ex("Nombre de classes a l'Aula 2", { classes: 'i' }, rq, `{classes: ([${R}[] | select(${lc('.sala','aula 2')})] | length)}`),
  ex('Quantes classes hi ha hagut de carbó?', { classes: 'i' }, rq, `{classes: ([${R}[] | select(${lc('.tecnica','carbó')})] | length)}`),
  ex("Quanta gent ha vingut en total a les classes d'aquarel·la?", { persones: 'i' }, rq, `{persones: (([${R}[] | select(${lc('.tecnica','aquarel·la')}) | ${nA}] | add) // 0)}`),
  ex('Quanta gent ve de mitjana a les classes que ja hem fet?', { mitjana: 'n' }, rq, `{mitjana: ([${R}[] | select(.data <= "${DATE}") | ${nA}] | add / length)}`),
  ex('Total de persones que han vingut a la Sala Gran', { persones: 'i' }, rq, `{persones: (([${R}[] | select(${lc('.sala','sala gran')}) | ${nA}] | add) // 0)}`),
  ex('Quanta gent ha vingut a les classes de carbó?', { persones: 'i' }, rq, `{persones: (([${R}[] | select(${lc('.tecnica','carbó')}) | ${nA}] | add) // 0)}`),
  ex("Quins dies fem aquarel·la?", { dies: 'a' }, rq, `{dies: [${R}[] | select(${lc('.tecnica','aquarel·la')}) | .data]}`),
  ex("Temes de les classes de l'Aula 2", { temes: 'a' }, rq, `{temes: [${R}[] | select(${lc('.sala','aula 2')}) | .tema]}`),
  ex('De què van les classes on ve la Clara?', { temes: 'a' }, rq, `{temes: [${R}[] | select(${anyIn('.assistents','clara')}) | .tema]}`),
  ex('Quines classes han tingut més de tres persones? Només els temes', { temes: 'a' }, rq, `{temes: [${R}[] | select(${nA} > 3) | .tema]}`),
  ex('Quina és la propera classe?', { dia: 'd', tema: 's' }, rq, `[${R}[] | select(.data >= "${DATE}")] | min_by(.data) | {dia: .data, tema: .tema}`),
  ex("Quina va ser l'última classe que vam fer?", { dia: 'd', tema: 's' }, rq, `[${R}[] | select(.data <= "${DATE}")] | max_by(.data) | {dia: .data, tema: .tema}`),
  ex('Quina va ser la primera classe del curs?', { dia: 'd', tema: 's' }, rq, `${R} | min_by(.data) | {dia: .data, tema: .tema}`),
  ex('Quantes classes hi ha aquesta setmana?', { classes: 'i' }, rq, `{classes: ([${R}[] | select(.data >= "2026-11-02" and .data <= "2026-11-08")] | length)}`),
  ex('Què dibuixarem la setmana que ve?', { temes: 'a' }, rq, `{temes: [${R}[] | select(.data >= "2026-11-09" and .data <= "2026-11-15") | .tema]}`),
  ex('Qui va venir la setmana passada?', { assistents: 'a' }, rq, `first(${R}[] | select(.data >= "2026-10-26" and .data <= "2026-11-01")) | {assistents: .assistents}`),
  ex('Quantes classes de dibuix hi ha aquest mes?', { classes: 'i' }, rq, `{classes: ([${R}[] | select(.data >= "2026-11-01" and .data <= "2026-11-30")] | length)}`),
  ex('Quantes classes de pastel hi ha i de què van?', { classes: 'i', temes: 'a' }, rq, `{classes: ([${R}[] | select(${lc('.tecnica','pastel')})] | length), temes: [${R}[] | select(${lc('.tecnica','pastel')}) | .tema]}`),
  ex('Amb quina tècnica i a quina sala fem les ombres?', { tecnica: 's', sala: 's' }, rq, `first(${R}[] | select(${has('.tema','ombres')})) | {tecnica: .tecnica, sala: .sala}`),
  ex("Quanta gent ve a dibuix el 10 de novembre i quants projectes de punt porta la Montse?", { persones: 'i', projectes: 'i' }, ['classe_dibuix', 'projectes_teixit'], `{persones: (first(${R}[] | select(.data == "2026-11-10")) | ${nA}), projectes: ([${K}[] | select(${lc('.qui','montse')})] | length)}`),
  none('Quin preu té la classe de dibuix?', { euros: 'n' }),
);

// ===== knitting =====
const kq = ['projectes_teixit'];
E.push(
  ex('Amb quina llana es fa la manta?', { llana: 's' }, kq, `first(${K}[] | select(${has('.nom','manta')})) | {llana: .llana}`),
  ex('Qui fa el xal de mohair?', { qui: 's' }, kq, `first(${K}[] | select(${has('.nom','xal')})) | {qui: .qui}`),
  ex('Quan va començar la Pilar la gorra?', { dia: 'd' }, kq, `first(${K}[] | select(${lc('.qui','pilar')} and ${has('.nom','gorra')})) | {dia: .data_inici}`),
  ex('Quina llana fa servir la Núria per als guants?', { llana: 's' }, kq, `first(${K}[] | select(${lc('.qui','núria')} and ${has('.nom','guants')})) | {llana: .llana}`),
  ex('El jersei del Biel ja està acabat?', { acabat: 'b' }, kq, `first(${K}[] | select(${has('.nom','biel')})) | {acabat: .acabat}`),
  ex('Quin dia es va començar el coixí de ganxet?', { dia: 'd' }, kq, `first(${K}[] | select(${has('.nom','coixí')})) | {dia: .data_inici}`),
  ex("Quants cabdells porta el jersei d'infant?", { cabdells: 'i' }, kq, `first(${K}[] | select(${has('.nom',"jersei d'infant")})) | {cabdells: .cabdells}`),
  ex('Quants projectes té la Montse?', { projectes: 'i' }, kq, `{projectes: ([${K}[] | select(${lc('.qui','montse')})] | length)}`),
  ex('Quants projectes hi ha en total?', { total: 'i' }, kq, `{total: (${K} | length)}`),
  ex("Quantes coses ja s'han acabat?", { acabats: 'i' }, kq, `{acabats: ([${K}[] | select(.acabat)] | length)}`),
  ex('Nombre de projectes de cotó', { projectes: 'i' }, kq, `{projectes: ([${K}[] | select(${lc('.llana','cotó')})] | length)}`),
  ex('Total de cabdells de la Pilar', { cabdells: 'n' }, kq, `{cabdells: (([${K}[] | select(${lc('.qui','pilar')}) | .cabdells] | add) // 0)}`),
  ex('Quants cabdells gasta la Montse en total?', { cabdells: 'n' }, kq, `{cabdells: (([${K}[] | select(${lc('.qui','montse')}) | .cabdells] | add) // 0)}`),
  ex('Mitjana de cabdells per projecte', { mitjana: 'n' }, kq, `{mitjana: ([${K}[] | .cabdells] | add / length)}`),
  ex('Quants cabdells necessiten els projectes sense acabar?', { cabdells: 'n' }, kq, `{cabdells: (([${K}[] | select(.acabat | not) | .cabdells] | add) // 0)}`),
  ex('Què està fent la Núria?', { projectes: 'a' }, kq, `{projectes: [${K}[] | select(${lc('.qui','núria')}) | .nom]}`),
  ex('Qui ha acabat algun projecte?', { noms: 'a' }, kq, `{noms: ([${K}[] | select(.acabat) | .qui] | unique)}`),
  ex('Quines llanes fa servir la Montse?', { llanes: 'a' }, kq, `{llanes: ([${K}[] | select(${lc('.qui','montse')}) | .llana] | unique)}`),
  ex('Projectes que necessiten més de 5 cabdells', { projectes: 'a' }, kq, `{projectes: [${K}[] | select(.cabdells > 5) | .nom]}`),
  ex('Quin és el projecte més gran?', { nom: 's', cabdells: 'i' }, kq, `${K} | max_by(.cabdells) | {nom: .nom, cabdells: .cabdells}`),
  ex('Quin projecte es va començar primer?', { nom: 's', dia: 'd' }, kq, `${K} | min_by(.data_inici) | {nom: .nom, dia: .data_inici}`),
  ex("Quin és l'últim que s'ha començat i de qui és?", { nom: 's', qui: 's' }, kq, `[${K}[] | select(.data_inici <= "${DATE}")] | max_by(.data_inici) | {nom: .nom, qui: .qui}`),
  ex("Quants projectes s'han començat aquesta setmana?", { projectes: 'i' }, kq, `{projectes: ([${K}[] | select(.data_inici >= "2026-11-02" and .data_inici <= "2026-11-08")] | length)}`),
  ex("Què s'ha començat ahir?", { nom: 's' }, kq, `first(${K}[] | select(.data_inici == "2026-11-04")) | {nom: .nom}`),
  ex('Quins projectes han començat aquest mes?', { projectes: 'a' }, kq, `{projectes: [${K}[] | select(.data_inici >= "2026-11-01" and .data_inici <= "2026-11-30") | .nom]}`),
  ex('Quants cabdells hem començat a gastar els últims 7 dies?', { cabdells: 'n' }, kq, `{cabdells: (([${K}[] | select(.data_inici >= "2026-10-30" and .data_inici <= "${DATE}") | .cabdells] | add) // 0)}`),
  ex("Quants projectes té la Núria i quants n'ha acabat?", { projectes: 'i', acabats: 'i' }, kq, `{projectes: ([${K}[] | select(${lc('.qui','núria')})] | length), acabats: ([${K}[] | select(${lc('.qui','núria')} and .acabat)] | length)}`),
  ex('Quants projectes porta la Pilar i quants cabdells gasta?', { projectes: 'i', cabdells: 'n' }, kq, `{projectes: ([${K}[] | select(${lc('.qui','pilar')})] | length), cabdells: (([${K}[] | select(${lc('.qui','pilar')}) | .cabdells] | add) // 0)}`),
  ex("Quants projectes ha acabat la Núria i quants podcasts li queden per escoltar?", { acabats: 'i', pendents: 'i' }, ['projectes_teixit', 'llista_podcasts'], `{acabats: ([${K}[] | select(${lc('.qui','núria')} and .acabat)] | length), pendents: ([${C}[] | select(${lc('.recomanat_per','núria')} and (.escoltat | not))] | length)}`),
  none('Quin patró segueix el xal de mohair?', { patro: 's' }),
);

// ===== podcasts =====
const cq = ['llista_podcasts'];
E.push(
  ex('Quant dura el del cervell?', { minuts: 'i' }, cq, `first(${C}[] | select(${has('.titol','cervell')})) | {minuts: .minuts}`),
  ex('Qui va recomanar el de les festes majors?', { qui: 's' }, cq, `first(${C}[] | select(${has('.titol','festes majors')})) | {qui: .recomanat_per}`),
  ex('De quin programa és Per què plou?', { programa: 's' }, cq, `first(${C}[] | select(${has('.titol','per què plou')})) | {programa: .programa}`),
  ex('Ja he escoltat el de la lutier?', { escoltat: 'b' }, cq, `first(${C}[] | select(${has('.titol','lutier')})) | {escoltat: .escoltat}`),
  ex('Quin dia vaig afegir el del mercat de Sants?', { dia: 'd' }, cq, `first(${C}[] | select(${has('.titol','mercat de sants')})) | {dia: .data_afegit}`),
  ex("Programa de l'entrevista amb la lutier", { programa: 's' }, cq, `first(${C}[] | select(${has('.titol','lutier')})) | {programa: .programa}`),
  ex("Durada de l'episodi del volcà", { minuts: 'i' }, cq, `first(${C}[] | select(${has('.titol','volcà')})) | {minuts: .minuts}`),
  ex("Quants podcasts m'ha recomanat la Laia?", { podcasts: 'i' }, cq, `{podcasts: ([${C}[] | select(${lc('.recomanat_per','laia')})] | length)}`),
  ex('Quants podcasts hi ha a la llista?', { total: 'i' }, cq, `{total: (${C} | length)}`),
  ex('Quants me\'n queden per escoltar?', { podcasts: 'i' }, cq, `{podcasts: ([${C}[] | select(.escoltat | not)] | length)}`),
  ex("Nombre d'episodis de Històries de casa", { episodis: 'i' }, cq, `{episodis: ([${C}[] | select(${lc('.programa','històries de casa')})] | length)}`),
  ex("Total de minuts d'escolta pendents", { minuts: 'n' }, cq, `{minuts: (([${C}[] | select(.escoltat | not) | .minuts] | add) // 0)}`),
  ex('Quants minuts sumen els que ha recomanat la Núria?', { minuts: 'n' }, cq, `{minuts: (([${C}[] | select(${lc('.recomanat_per','núria')}) | .minuts] | add) // 0)}`),
  ex('Quant dura de mitjana un episodi de Ciència de butxaca?', { mitjana: 'n' }, cq, `{mitjana: ([${C}[] | select(${lc('.programa','ciència de butxaca')}) | .minuts] | add / length)}`),
  ex('Durada mitjana de tots els podcasts', { mitjana: 'n' }, cq, `{mitjana: ([${C}[] | .minuts] | add / length)}`),
  ex('Quins de la Laia em queden per escoltar?', { podcasts: 'a' }, cq, `{podcasts: [${C}[] | select(${lc('.recomanat_per','laia')} and (.escoltat | not)) | .titol]}`),
  ex('Qui m\'ha recomanat podcasts de més de 50 minuts?', { noms: 'a' }, cq, `{noms: ([${C}[] | select(.minuts > 50) | .recomanat_per] | unique)}`),
  ex('Programes amb episodis encara per escoltar', { programes: 'a' }, cq, `{programes: ([${C}[] | select(.escoltat | not) | .programa] | unique)}`),
  ex('Títols dels podcasts de menys de 30 minuts', { titols: 'a' }, cq, `{titols: [${C}[] | select(.minuts < 30) | .titol]}`),
  ex('Quin és el podcast més llarg?', { titol: 's', minuts: 'i' }, cq, `${C} | max_by(.minuts) | {titol: .titol, minuts: .minuts}`),
  ex('I el més curt?', { titol: 's', minuts: 'i' }, cq, `${C} | min_by(.minuts) | {titol: .titol, minuts: .minuts}`),
  ex("Quin és l'últim que he afegit?", { titol: 's', programa: 's' }, cq, `[${C}[] | select(.data_afegit <= "${DATE}")] | max_by(.data_afegit) | {titol: .titol, programa: .programa}`),
  ex('Quants podcasts he afegit aquesta setmana?', { podcasts: 'i' }, cq, `{podcasts: ([${C}[] | select(.data_afegit >= "2026-11-02" and .data_afegit <= "2026-11-08")] | length)}`),
  ex('Què vaig afegir ahir?', { titol: 's' }, cq, `first(${C}[] | select(.data_afegit == "2026-11-04")) | {titol: .titol}`),
  ex('Quins podcasts vaig afegir la setmana passada?', { podcasts: 'a' }, cq, `{podcasts: [${C}[] | select(.data_afegit >= "2026-10-26" and .data_afegit <= "2026-11-01") | .titol]}`),
  ex("Minuts de podcasts afegits aquest mes", { minuts: 'n' }, cq, `{minuts: (([${C}[] | select(.data_afegit >= "2026-11-01" and .data_afegit <= "2026-11-30") | .minuts] | add) // 0)}`),
  ex("Quants podcasts m'ha recomanat la Marta i quants minuts sumen?", { podcasts: 'i', minuts: 'n' }, cq, `{podcasts: ([${C}[] | select(${lc('.recomanat_per','marta')})] | length), minuts: (([${C}[] | select(${lc('.recomanat_per','marta')}) | .minuts] | add) // 0)}`),
  ex('Quin és el més llarg que em queda per escoltar i quant dura?', { titol: 's', minuts: 'i' }, cq, `[${C}[] | select(.escoltat | not)] | max_by(.minuts) | {titol: .titol, minuts: .minuts}`),
  ex('Quants podcasts em queden per escoltar i quantes visites a museus tenim aquest mes?', { podcasts: 'i', visites: 'i' }, ['llista_podcasts', 'visites_museus'], `{podcasts: ([${C}[] | select(.escoltat | not)] | length), visites: ([${M}[] | select(.data >= "2026-11-01" and .data <= "2026-11-30")] | length)}`),
  none('Quants oients té el programa Cuina i memòria?', { oients: 'i' }),
);

// ===== museums =====
const mq = ['visites_museus'];
E.push(
  ex("Quant val l'entrada del Museu Dalí?", { euros: 'n' }, mq, `first(${M}[] | select(${has('.museu','dalí')})) | {euros: .entrada_euros}`),
  ex('A quina ciutat és el Cau Ferrat?', { ciutat: 's' }, mq, `first(${M}[] | select(${has('.museu','cau ferrat')})) | {ciutat: .ciutat}`),
  ex('Amb qui vam anar al museu de Girona?', { persones: 'a' }, mq, `first(${M}[] | select(${has('.museu','girona')})) | {persones: .amb}`),
  ex('Quin dia anem al CosmoCaixa?', { dia: 'd' }, mq, `first(${M}[] | select(${has('.museu','cosmocaixa')})) | {dia: .data}`),
  ex('Quin dia va ser la visita al Picasso?', { dia: 'd' }, mq, `first(${M}[] | select(${has('.museu','picasso')})) | {dia: .data}`),
  ex('On anem el 21 de novembre?', { museu: 's' }, mq, `first(${M}[] | select(.data == "2026-11-21")) | {museu: .museu}`),
  ex('Quant costa entrar al Marès?', { euros: 'n' }, mq, `first(${M}[] | select(${has('.museu','marès')})) | {euros: .entrada_euros}`),
  ex('Quantes visites té apuntades la Laia?', { visites: 'i' }, mq, `{visites: ([${M}[] | select(${anyIn('.amb','laia')})] | length)}`),
  ex('Quantes visites hi ha en total?', { total: 'i' }, mq, `{total: (${M} | length)}`),
  ex('Quants museus són a Barcelona?', { museus: 'i' }, mq, `{museus: ([${M}[] | select(${lc('.ciutat','barcelona')})] | length)}`),
  ex('Nombre de visites a Figueres', { visites: 'i' }, mq, `{visites: ([${M}[] | select(${lc('.ciutat','figueres')})] | length)}`),
  ex("Total d'euros d'entrades dels museus de Barcelona", { euros: 'n' }, mq, `{euros: (([${M}[] | select(${lc('.ciutat','barcelona')}) | .entrada_euros] | add) // 0)}`),
  ex('Quant sumen les entrades de les visites de la Marta?', { euros: 'n' }, mq, `{euros: (([${M}[] | select(${anyIn('.amb','marta')}) | .entrada_euros] | add) // 0)}`),
  ex('Entrada mitjana dels museus de Figueres', { mitjana: 'n' }, mq, `{mitjana: ([${M}[] | select(${lc('.ciutat','figueres')}) | .entrada_euros] | add / length)}`),
  ex('Preu mitjà de totes les entrades', { mitjana: 'n' }, mq, `{mitjana: ([${M}[] | .entrada_euros] | add / length)}`),
  ex('A quins museus ha anat el Pau?', { museus: 'a' }, mq, `{museus: [${M}[] | select(${anyIn('.amb','pau')}) | .museu]}`),
  ex('Museus que costen menys de 7 euros', { museus: 'a' }, mq, `{museus: [${M}[] | select(.entrada_euros < 7) | .museu]}`),
  ex('Qui ha vingut a les visites de Figueres?', { persones: 'a' }, mq, `{persones: ([${M}[] | select(${lc('.ciutat','figueres')}) | .amb[]] | unique)}`),
  ex('Ciutats on ha anat la Marta', { ciutats: 'a' }, mq, `{ciutats: ([${M}[] | select(${anyIn('.amb','marta')}) | .ciutat] | unique)}`),
  ex('Quin és el museu més car?', { museu: 's', euros: 'n' }, mq, `${M} | max_by(.entrada_euros) | {museu: .museu, euros: .entrada_euros}`),
  ex('Quina va ser la darrera visita que vam fer?', { museu: 's', dia: 'd' }, mq, `[${M}[] | select(.data <= "${DATE}")] | max_by(.data) | {museu: .museu, dia: .data}`),
  ex('Quina és la propera visita?', { museu: 's', dia: 'd' }, mq, `[${M}[] | select(.data >= "${DATE}")] | min_by(.data) | {museu: .museu, dia: .data}`),
  ex('Quins museus visitem aquesta setmana?', { museus: 'a' }, mq, `{museus: [${M}[] | select(.data >= "2026-11-02" and .data <= "2026-11-08") | .museu]}`),
  ex('Quant van costar les entrades de la setmana passada?', { euros: 'n' }, mq, `{euros: (([${M}[] | select(.data >= "2026-10-26" and .data <= "2026-11-01") | .entrada_euros] | add) // 0)}`),
  ex('Quantes visites tenim aquest mes?', { visites: 'i' }, mq, `{visites: ([${M}[] | select(.data >= "2026-11-01" and .data <= "2026-11-30")] | length)}`),
  ex('On vam anar els últims 7 dies?', { museu: 's' }, mq, `first(${M}[] | select(.data >= "2026-10-30" and .data <= "${DATE}")) | {museu: .museu}`),
  ex('Quantes visites té el Pau i quant paga en total?', { visites: 'i', euros: 'n' }, mq, `{visites: ([${M}[] | select(${anyIn('.amb','pau')})] | length), euros: (([${M}[] | select(${anyIn('.amb','pau')}) | .entrada_euros] | add) // 0)}`),
  ex('Quin és el museu més barat i quant costa?', { museu: 's', euros: 'n' }, mq, `${M} | min_by(.entrada_euros) | {museu: .museu, euros: .entrada_euros}`),
  ex('Quantes visites té la Marta a museus i quants minuts ha tocat de piano?', { visites: 'i', minuts: 'n' }, ['visites_museus', 'practica_piano'], `{visites: ([${M}[] | select(${anyIn('.amb','marta')})] | length), minuts: (([${P}[] | select(${lc('.qui','marta')}) | .minuts] | add) // 0)}`),
  none('Quin museu té la cua més llarga?', { museu: 's' }),
);

// ---------- verify ----------
const kept = [], dropped = [];
for (const e of E) {
  if (e.filter === null) { kept.push(e); continue; }
  const input = {};
  for (const q of e.queries) input[q] = D[q];
  const r = spawnSync('jq', ['-c', e.filter], { input: JSON.stringify(input), encoding: 'utf8' });
  const props = Object.keys(e.schema.properties).sort().join(',');
  let ok = r.status === 0;
  let out = r.stdout.trim();
  if (ok) {
    try {
      const o = JSON.parse(out);
      if (typeof o !== 'object' || o === null || Array.isArray(o)) ok = false;
      else if (Object.keys(o).sort().join(',') !== props) ok = false;
      else if (Object.values(o).some(v => v === null)) ok = false;
    } catch { ok = false; }
  }
  console.log((ok ? 'OK  ' : 'BAD ') + e.question + '  =>  ' + (out || r.stderr.trim()));
  (ok ? kept : dropped).push(e);
}
fs.writeFileSync(__dirname + '/t19.json', JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log(`done ${kept.length} dropped ${dropped.length}`);
