const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2027-01-07';
const OUT = '/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t02.json';

const Q = {};
const mk = (name, rows, keys) => { Q[name] = rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]]))); };

mk('partits_jugats', [
  ['CF Sant Pere', '2026-11-29', 3, 1, true],
  ['UE Cardedeu', '2026-12-06', 0, 2, false],
  ['CE Manlleu', '2026-12-13', 2, 2, true],
  ['FC Vilassar', '2026-12-20', 1, 0, false],
  ['CF Sant Pere', '2026-12-27', 4, 1, false],
  ['UE Cardedeu', '2027-01-03', 2, 3, true],
  ['AE Prat', '2027-01-06', 1, 0, true],
], ['rival', 'data', 'gols_favor', 'gols_contra', 'local']);
mk('calendari_partits', [
  ['AE Prat', '2027-01-09', '16:00', 'Camp Municipal'],
  ['FC Vilassar', '2027-01-17', '11:00', 'Camp de la Rambla'],
  ['CE Manlleu', '2027-01-24', '12:00', 'Camp de Manlleu'],
  ['CF Sant Pere', '2027-01-31', '10:30', 'Camp de Sant Pere'],
  ['UE Cardedeu', '2027-02-07', '12:00', 'Camp Municipal'],
  ['FC Vilassar', '2027-02-14', '11:30', 'Camp de la Rambla'],
], ['rival', 'data', 'hora', 'camp']);

mk('sortides', [
  ["Turó de l'Home", '2026-11-29', 14, 780, 'Marta', ['Pau', 'Laia', 'Jordi', 'Marta']],
  ['Cingles de Bertí', '2026-12-06', 11.5, 420, 'Jordi', ['Jordi', 'Núria', 'Pau']],
  ['Sant Llorenç del Munt', '2026-12-13', 12, 600, 'Marta', ['Marta', 'Anna', 'Pau', 'Joan']],
  ['Castell de Montsoriu', '2026-12-20', 9, 350, 'Núria', ['Núria', 'Laia']],
  ['Montserrat: Sant Jeroni', '2026-12-27', 10, 560, 'Joan', ['Joan', 'Marta', 'Anna']],
  ['Puigsacalm', '2027-01-03', 13, 700, 'Jordi', ['Jordi', 'Pau', 'Laia', 'Anna', 'Núria']],
  ['Roques de Benet', '2027-01-10', 15, 650, 'Marta', ['Marta', 'Pau', 'Joan']],
  ['Serra de Collserola', '2027-01-17', 8, 300, 'Anna', ['Anna', 'Laia']],
  ['Pedraforca', '2027-01-31', 16, 1100, 'Jordi', ['Jordi', 'Marta']],
  ['Cap de Creus', '2027-02-07', 13, 400, 'Núria', ['Núria', 'Pau']],
], ['nom', 'data', 'km', 'desnivell', 'guia', 'apuntats']);

mk('sessions_fetes', [
  ['2026-12-02', 'Pau', 'Cames', 60, 100],
  ['2026-12-09', 'Laia', 'Esquena i bíceps', 55, 45],
  ['2026-12-14', 'Pau', 'Pit i tríceps', 50, 80],
  ['2026-12-18', 'Jordi', 'Cames', 70, 120],
  ['2026-12-21', 'Laia', 'Cames', 45, 70],
  ['2026-12-30', 'Pau', 'Esquena i bíceps', 65, 60],
  ['2027-01-02', 'Núria', 'Cos complet', 40, 35],
  ['2027-01-04', 'Jordi', 'Pit i tríceps', 55, 90],
  ['2027-01-05', 'Laia', 'Pit i tríceps', 50, 40],
  ['2027-01-06', 'Pau', 'Cames', 60, 105],
  ['2027-01-07', 'Núria', 'Esquena i bíceps', 45, 30],
], ['data', 'qui', 'rutina', 'minuts', 'pes_max']);
mk('classes_dirigides', [
  ['2027-01-08', '19:00', 'Spinning', 'Carla', 4],
  ['2027-01-09', '10:00', 'Ioga', 'Mireia', 0],
  ['2027-01-11', '18:30', 'Pilates', 'Mireia', 6],
  ['2027-01-13', '20:00', 'Spinning', 'Carla', 2],
  ['2027-01-15', '19:30', 'Zumba', 'Rosa', 9],
  ['2027-01-20', '10:00', 'Ioga', 'Mireia', 5],
  ['2027-01-27', '19:00', 'Spinning', 'Carla', 7],
  ['2027-02-03', '18:30', 'Pilates', 'Mireia', 3],
], ['data', 'hora', 'classe', 'monitor', 'places_lliures']);

mk('sortides_corrent', [
  ['2026-12-03', 'Anna', 8, 48, 'Parc Central'],
  ['2026-12-05', 'Marc', 10, 55, 'Riu Ter'],
  ['2026-12-10', 'Anna', 5, 31, 'Parc Central'],
  ['2026-12-12', 'Sílvia', 12, 76, 'Passeig Marítim'],
  ['2026-12-19', 'Marc', 15, 90, 'Riu Ter'],
  ['2026-12-26', 'Anna', 6, 38, 'Passeig Marítim'],
  ['2026-12-31', 'Sílvia', 10, 58, 'Riu Ter'],
  ['2027-01-02', 'Marc', 21, 125, 'Riu Ter'],
  ['2027-01-04', 'Anna', 7, 41, 'Parc Central'],
  ['2027-01-05', 'Sílvia', 8, 47, 'Passeig Marítim'],
  ['2027-01-07', 'Marc', 6, 35, 'Parc Central'],
], ['data', 'qui', 'km', 'minuts', 'lloc']);
mk('curses_properes', [
  ['Cursa de Reis', '2027-01-10', 10, 12, ['Anna', 'Marc']],
  ['Cursa de Sant Antoni', '2027-01-17', 7, 8, ['Anna']],
  ['Cross de Collserola', '2027-01-24', 12, 15, ['Sílvia', 'Marc']],
  ['Cursa solidària', '2027-01-31', 5, 5, ['Anna', 'Sílvia', 'Marc']],
  ['Mitja de Granollers', '2027-02-07', 21, 25, ['Marc', 'Sílvia', 'Anna']],
  ['10 km de Mataró', '2027-02-14', 10, 18, ['Sílvia']],
], ['nom', 'data', 'km', 'euros', 'apuntats']);

mk('classes_natacio', [
  ['2026-12-01', '17:30', 'Júlia', 'Peix', 'Rafa'],
  ['2026-12-03', '18:00', 'Pol', 'Dofí', 'Berta'],
  ['2026-12-10', '18:00', 'Pol', 'Dofí', 'Berta'],
  ['2026-12-15', '17:30', 'Júlia', 'Peix', 'Rafa'],
  ['2026-12-17', '17:30', 'Aina', 'Granota', 'Rafa'],
  ['2026-12-22', '17:30', 'Júlia', 'Peix', 'Rafa'],
  ['2026-12-29', '17:30', 'Aina', 'Granota', 'Rafa'],
  ['2027-01-05', '17:30', 'Júlia', 'Peix', 'Rafa'],
  ['2027-01-07', '18:00', 'Pol', 'Dofí', 'Berta'],
  ['2027-01-12', '17:30', 'Júlia', 'Peix', 'Rafa'],
  ['2027-01-14', '17:30', 'Aina', 'Granota', 'Rafa'],
  ['2027-01-19', '17:30', 'Júlia', 'Peix', 'Rafa'],
], ['data', 'hora', 'alumne', 'nivell', 'monitor']);
mk('quotes_natacio', [
  ['Júlia', 'desembre', 38, true],
  ['Pol', 'desembre', 45, true],
  ['Aina', 'desembre', 40, true],
  ['Júlia', 'gener', 38, true],
  ['Pol', 'gener', 45, false],
  ['Aina', 'gener', 40, false],
], ['alumne', 'mes', 'euros', 'pagada']);

mk('partides_torneig', [
  [1, '2026-12-12', 'Enric', 'Rosa', '1-0'],
  [1, '2026-12-12', 'Carme', 'Oriol', '1/2-1/2'],
  [1, '2026-12-12', 'Ferran', 'Mercè', '1-0'],
  [2, '2026-12-19', 'Enric', 'Oriol', '1/2-1/2'],
  [2, '2026-12-19', 'Rosa', 'Mercè', '0-1'],
  [2, '2026-12-19', 'Carme', 'Ferran', '0-1'],
  [3, '2027-01-02', 'Enric', 'Mercè', '1-0'],
  [3, '2027-01-02', 'Oriol', 'Ferran', '0-1'],
  [3, '2027-01-02', 'Rosa', 'Carme', '1/2-1/2'],
  [4, '2027-01-09', 'Enric', 'Ferran', 'pendent'],
  [4, '2027-01-09', 'Mercè', 'Carme', 'pendent'],
  [4, '2027-01-09', 'Oriol', 'Rosa', 'pendent'],
], ['ronda', 'data', 'blanques', 'negres', 'resultat']);
mk('jugadors_torneig', [
  ['Enric', 1850, 2.5, 'CE Vic', true],
  ['Carme', 1720, 1, 'CE Manresa', true],
  ['Ferran', 1990, 3, 'CE Vic', true],
  ['Mercè', 1650, 1, 'CE Granollers', false],
  ['Oriol', 1800, 1, 'CE Manresa', true],
  ['Rosa', 1580, 0.5, 'CE Granollers', false],
], ['nom', 'elo', 'punts', 'club', 'pagada']);

const DESC = {
  partits_jugats: "Els partits que l'equip ja ha jugat: rival, data, gols a favor, gols en contra i si es va jugar a casa.",
  calendari_partits: "Els partits que queden per jugar: rival, data, hora d'inici i camp.",
  sortides: "Les sortides de muntanya, passades i properes: nom de la ruta, data, quilòmetres, desnivell, qui fa de guia i la llista de gent apuntada.",
  sessions_fetes: "Les sessions d'entrenament al gimnàs: data, qui les ha fetes, la rutina, els minuts i el pes màxim aixecat.",
  classes_dirigides: "Les classes dirigides que vénen: data, hora, nom de la classe, monitor i places lliures.",
  sortides_corrent: "Les sortides a córrer fetes pel club: data, qui ha corregut, quilòmetres, minuts i lloc.",
  curses_properes: "Les curses a què el club vol anar: nom, data, quilòmetres, preu d'inscripció en euros i qui s'hi ha apuntat.",
  classes_natacio: "Les classes de natació dels nens, passades i properes: data, hora, alumne, nivell i monitor.",
  quotes_natacio: "Les quotes mensuals de natació de cada alumne: alumne, mes, euros i si ja s'ha pagat.",
  partides_torneig: "Les partides del torneig: número de ronda, data, qui juga amb blanques, qui juga amb negres i el resultat (o pendent).",
  jugadors_torneig: "Els jugadors del torneig: nom, elo, punts aconseguits, club i si han pagat la inscripció.",
};
const TOOLS = [
  ['Equip de futbol', ['partits_jugats', 'calendari_partits']],
  ['Sortides de muntanya', ['sortides']],
  ['Rutines del gimnàs', ['sessions_fetes', 'classes_dirigides']],
  ['Club de córrer', ['sortides_corrent', 'curses_properes']],
  ['Classes de natació', ['classes_natacio', 'quotes_natacio']],
  ['Torneig d\'escacs', ['partides_torneig', 'jugadors_torneig']],
];

const ex = [];
const E = (question, props, queries, filter) => ex.push({ question, props, queries, filter });
const WK = 'select(.data >= "2027-01-04" and .data <= "2027-01-10")';
const NW = 'select(.data >= "2027-01-11" and .data <= "2027-01-17")';
const LW = 'select(.data >= "2026-12-28" and .data <= "2027-01-03")';
const MO = 'select(.data >= "2027-01-01" and .data <= "2027-01-31")';
const L7 = 'select(.data >= "2026-12-31" and .data <= "2027-01-07")';
const FUT = 'select(.data >= "2027-01-07")';
const PAST = 'select(.data <= "2027-01-07")';
const lc = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `.${f} | ascii_downcase | contains("${v}")`;
const inl = (v) => `any(.apuntats[]; ascii_downcase == "${v}")`;
const sum = (expr) => `((${expr} | add) // 0)`;

// ---------- Equip de futbol ----------
{
  const J = '.partits_jugats', C = '.calendari_partits', j = ['partits_jugats'], c = ['calendari_partits'];
  E('Quants gols vam marcar contra el Manlleu?', { gols: 'integer' }, j, `first(${J}[] | select(${has('rival', 'manlleu')})) | {gols: .gols_favor}`);
  E('Com va acabar el partit contra el Vilassar?', { gols_nostres: 'integer', gols_rival: 'integer' }, j, `first(${J}[] | select(${has('rival', 'vilassar')})) | {gols_nostres: .gols_favor, gols_rival: .gols_contra}`);
  E("Quin dia vam jugar amb l'AE Prat?", { dia: 'date' }, j, `first(${J}[] | select(${has('rival', 'prat')})) | {dia: .data}`);
  E('A quina hora juguem amb el Manlleu?', { hora: 'string' }, c, `first(${C}[] | select(${has('rival', 'manlleu')})) | {hora: .hora}`);
  E('On ens toca anar a jugar contra el Sant Pere?', { camp: 'string' }, c, `first(${C}[] | select(${has('rival', 'sant pere')})) | {camp: .camp}`);
  E('Quan ens enfrontem al Cardedeu?', { dia: 'date' }, c, `first(${C}[] | select(${has('rival', 'cardedeu')})) | {dia: .data}`);
  E('Vam jugar a casa contra el Manlleu?', { a_casa: 'boolean' }, j, `first(${J}[] | select(${has('rival', 'manlleu')})) | {a_casa: .local}`);
  E('Contra qui vam jugar el 20 de desembre?', { rival: 'string' }, j, `first(${J}[] | select(.data == "2026-12-20")) | {rival: .rival}`);
  E('Quants partits portem jugats?', { total: 'integer' }, j, `{total: (${J} | length)}`);
  E('Quants partits hem guanyat?', { total: 'integer' }, j, `{total: ([${J}[] | select(.gols_favor > .gols_contra)] | length)}`);
  E('Quants partits ens falten per acabar la lliga?', { total: 'integer' }, c, `{total: (${C} | length)}`);
  E('Quantes vegades hem jugat fora de casa?', { total: 'integer' }, j, `{total: ([${J}[] | select(.local | not)] | length)}`);
  E('Quants gols hem marcat en total?', { gols: 'integer' }, j, `{gols: ${sum(`[${J}[] | .gols_favor]`)}}`);
  E('Quants gols ens han fet en tota la temporada?', { gols: 'integer' }, j, `{gols: ${sum(`[${J}[] | .gols_contra]`)}}`);
  E('Quants gols marquem de mitjana per partit?', { gols: 'number' }, j, `{gols: ([${J}[] | .gols_favor] | add / length)}`);
  E('Quants gols hem fet jugant a casa?', { gols: 'integer' }, j, `{gols: ${sum(`[${J}[] | select(.local) | .gols_favor]`)}}`);
  E('Contra quins equips hem perdut?', { rivals: 'list' }, j, `{rivals: ([${J}[] | select(.gols_favor < .gols_contra) | .rival] | unique)}`);
  E('Quins rivals tenim al febrer?', { rivals: 'list' }, c, `{rivals: [${C}[] | select(.data >= "2027-02-01" and .data <= "2027-02-28") | .rival]}`);
  E('Quins partits comencen a les 12?', { rivals: 'list' }, c, `{rivals: [${C}[] | select(.hora == "12:00") | .rival]}`);
  E('Quin va ser el partit en què més gols vam marcar?', { rival: 'string', gols: 'integer' }, j, `${J} | max_by(.gols_favor) | {rival: .rival, gols: .gols_favor}`);
  E('Quin és el proper partit?', { rival: 'string', dia: 'date' }, c, `[${C}[] | ${FUT}] | min_by(.data) | {rival: .rival, dia: .data}`);
  E('Contra qui vam jugar el darrer cop?', { rival: 'string' }, j, `[${J}[] | ${PAST}] | max_by(.data) | {rival: .rival}`);
  E('Contra qui juguem aquesta setmana?', { rivals: 'list' }, c, `{rivals: [${C}[] | ${WK} | .rival]}`);
  E('Quants partits vam jugar la setmana passada?', { total: 'integer' }, j, `{total: ([${J}[] | ${LW}] | length)}`);
  E('Amb qui vam jugar ahir?', { rival: 'string' }, j, `first(${J}[] | select(.data == "2027-01-06")) | {rival: .rival}`);
  E('Quants gols hem marcat aquests últims 7 dies?', { gols: 'integer' }, j, `{gols: ${sum(`[${J}[] | ${L7} | .gols_favor]`)}}`);
  E('Quants gols hem marcat i quants n\'hem rebut?', { marcats: 'integer', rebuts: 'integer' }, j, `{marcats: ${sum(`[${J}[] | .gols_favor]`)}, rebuts: ${sum(`[${J}[] | .gols_contra]`)}}`);
  E('Qui és el proper rival i on es juga?', { rival: 'string', camp: 'string' }, c, `[${C}[] | ${FUT}] | min_by(.data) | {rival: .rival, camp: .camp}`);
  E('Quin dia és el proper partit i la propera excursió?', { partit: 'date', sortida: 'date' }, ['calendari_partits', 'sortides'],
    `{partit: ([.calendari_partits[] | ${FUT}] | min_by(.data) | .data), sortida: ([.sortides[] | ${FUT}] | min_by(.data) | .data)}`);
  E("Qui ha marcat més gols de l'equip?", { golejador: 'string' }, [], null);
}

// ---------- Sortides de muntanya ----------
{
  const S = '.sortides', s = ['sortides'];
  E('Quants quilòmetres té la ruta de Sant Llorenç?', { km: 'number' }, s, `first(${S}[] | select(${has('nom', 'sant llorenç')})) | {km: .km}`);
  E('Qui guia la sortida de Puigsacalm?', { guia: 'string' }, s, `first(${S}[] | select(${has('nom', 'puigsacalm')})) | {guia: .guia}`);
  E('Quin desnivell té la de Montserrat?', { desnivell: 'integer' }, s, `first(${S}[] | select(${has('nom', 'montserrat')})) | {desnivell: .desnivell}`);
  E('Quan anem al Pedraforca?', { dia: 'date' }, s, `first(${S}[] | select(${has('nom', 'pedraforca')})) | {dia: .data}`);
  E('Qui s\'ha apuntat a la sortida de Collserola?', { apuntats: 'list' }, s, `first(${S}[] | select(${has('nom', 'collserola')})) | {apuntats: .apuntats}`);
  E('Quanta gent va a Roques de Benet?', { persones: 'integer' }, s, `first(${S}[] | select(${has('nom', 'roques de benet')})) | {persones: (.apuntats | length)}`);
  E('Va el Pau a Cap de Creus?', { hi_va: 'boolean' }, s, `first(${S}[] | select(${has('nom', 'cap de creus')})) | {hi_va: ${inl('pau')}}`);
  E('On vam anar el 13 de desembre?', { ruta: 'string' }, s, `first(${S}[] | select(.data == "2026-12-13")) | {ruta: .nom}`);
  E('Quantes sortides tenim en total?', { total: 'integer' }, s, `{total: (${S} | length)}`);
  E('Quantes sortides guia la Marta?', { total: 'integer' }, s, `{total: ([${S}[] | select(${lc('guia', 'marta')})] | length)}`);
  E('A quantes sortides va el Pau?', { total: 'integer' }, s, `{total: ([${S}[] | select(${inl('pau')})] | length)}`);
  E('Quantes sortides passen de 12 quilòmetres?', { total: 'integer' }, s, `{total: ([${S}[] | select(.km > 12)] | length)}`);
  E('Quants quilòmetres hem caminat fins ara?', { km: 'number' }, s, `{km: ${sum(`[${S}[] | ${PAST} | .km]`)}}`);
  E('Quin és el desnivell mitjà de les sortides?', { desnivell: 'number' }, s, `{desnivell: ([${S}[] | .desnivell] | add / length)}`);
  E('Quants metres de pujada ens queden per fer?', { desnivell: 'integer' }, s, `{desnivell: ${sum(`[${S}[] | ${FUT} | .desnivell]`)}}`);
  E('Quants km ha guiat la Marta?', { km: 'number' }, s, `{km: ${sum(`[${S}[] | select(${lc('guia', 'marta')}) | .km]`)}}`);
  E('Quines sortides guia la Núria?', { sortides: 'list' }, s, `{sortides: [${S}[] | select(${lc('guia', 'núria')}) | .nom]}`);
  E('Quines sortides tenen més de 700 metres de pujada?', { sortides: 'list' }, s, `{sortides: [${S}[] | select(.desnivell > 700) | .nom]}`);
  E('Quines rutes són de menys de 10 quilòmetres?', { sortides: 'list' }, s, `{sortides: [${S}[] | select(.km < 10) | .nom]}`);
  E('Quina és la ruta més llarga?', { ruta: 'string', km: 'number' }, s, `${S} | max_by(.km) | {ruta: .nom, km: .km}`);
  E('Quina és la propera sortida?', { ruta: 'string', dia: 'date' }, s, `[${S}[] | ${FUT}] | min_by(.data) | {ruta: .nom, dia: .data}`);
  E('Quina sortida és la més suau de desnivell?', { ruta: 'string', desnivell: 'integer' }, s, `${S} | min_by(.desnivell) | {ruta: .nom, desnivell: .desnivell}`);
  E('Quines sortides hi ha aquesta setmana?', { sortides: 'list' }, s, `{sortides: [${S}[] | ${WK} | .nom]}`);
  E('Quantes sortides vam fer la setmana passada?', { total: 'integer' }, s, `{total: ([${S}[] | ${LW}] | length)}`);
  E('Quants quilòmetres caminarem la setmana que ve?', { km: 'number' }, s, `{km: ${sum(`[${S}[] | ${NW} | .km]`)}}`);
  E('On anirem aquest mes?', { sortides: 'list' }, s, `{sortides: [${S}[] | ${MO} | .nom]}`);
  E('Quants km i quant desnivell té la de Puigsacalm?', { km: 'number', desnivell: 'integer' }, s, `first(${S}[] | select(${has('nom', 'puigsacalm')})) | {km: .km, desnivell: .desnivell}`);
  E('Quantes sortides ens queden i quants km sumen?', { total: 'integer', km: 'number' }, s, `{total: ([${S}[] | ${FUT}] | length), km: ${sum(`[${S}[] | ${FUT} | .km]`)}}`);
  E('Quan és la propera sortida i la propera classe de gimnàs?', { sortida: 'date', classe: 'date' }, ['sortides', 'classes_dirigides'],
    `{sortida: ([.sortides[] | ${FUT}] | min_by(.data) | .data), classe: ([.classes_dirigides[] | ${FUT}] | min_by(.data) | .data)}`);
  E('Quant costa apuntar-se a la sortida del Pedraforca?', { euros: 'number' }, [], null);
}

// ---------- Rutines del gimnàs ----------
{
  const F = '.sessions_fetes', D = '.classes_dirigides', f = ['sessions_fetes'], d = ['classes_dirigides'];
  E('Quin pes màxim va aixecar el Jordi el 18 de desembre?', { pes: 'number' }, f, `first(${F}[] | select(${lc('qui', 'jordi')} and .data == "2026-12-18")) | {pes: .pes_max}`);
  E('Qui va fer la rutina de cos complet?', { qui: 'string' }, f, `first(${F}[] | select(${has('rutina', 'cos complet')})) | {qui: .qui}`);
  E('Què va treballar la Laia el 9 de desembre?', { rutina: 'string' }, f, `first(${F}[] | select(${lc('qui', 'laia')} and .data == "2026-12-09")) | {rutina: .rutina}`);
  E('Quin dia fan zumba?', { dia: 'date' }, d, `first(${D}[] | select(${has('classe', 'zumba')})) | {dia: .data}`);
  E('Qui fa les classes de pilates?', { monitor: 'string' }, d, `first(${D}[] | select(${has('classe', 'pilates')})) | {monitor: .monitor}`);
  E('Queden places al spinning del 13?', { places: 'integer' }, d, `first(${D}[] | select((${has('classe', 'spinning')}) and .data == "2027-01-13")) | {places: .places_lliures}`);
  E('Quant va durar l\'entrenament de la Núria el 2 de gener?', { minuts: 'integer' }, f, `first(${F}[] | select(${lc('qui', 'núria')} and .data == "2027-01-02")) | {minuts: .minuts}`);
  E('Va entrenar el Jordi el 4 de gener?', { ha_entrenat: 'boolean' }, f, `{ha_entrenat: any(${F}[]; ${lc('qui', 'jordi')} and .data == "2027-01-04")}`);
  E('Quantes sessions hem anotat?', { total: 'integer' }, f, `{total: (${F} | length)}`);
  E('Quantes vegades ha anat la Laia al gimnàs?', { total: 'integer' }, f, `{total: ([${F}[] | select(${lc('qui', 'laia')})] | length)}`);
  E('Quantes classes hi ha programades?', { total: 'integer' }, d, `{total: (${D} | length)}`);
  E('Quants dies hem fet cames?', { total: 'integer' }, f, `{total: ([${F}[] | select(${has('rutina', 'cames')})] | length)}`);
  E('Quants minuts ha entrenat el Pau entre totes les sessions?', { minuts: 'integer' }, f, `{minuts: ${sum(`[${F}[] | select(${lc('qui', 'pau')}) | .minuts]`)}}`);
  E('Quant dura de mitjana un entrenament?', { minuts: 'number' }, f, `{minuts: ([${F}[] | .minuts] | add / length)}`);
  E('Quantes places queden en total als spinnings?', { places: 'integer' }, d, `{places: ${sum(`[${D}[] | select(${has('classe', 'spinning')}) | .places_lliures]`)}}`);
  E('Quin pes màxim aixeca el Jordi de mitjana?', { pes: 'number' }, f, `{pes: ([${F}[] | select(${lc('qui', 'jordi')}) | .pes_max] | add / length)}`);
  E('Quines classes porta la Mireia?', { classes: 'list' }, d, `{classes: ([${D}[] | select(${lc('monitor', 'mireia')}) | .classe] | unique)}`);
  E('Qui ha entrenat més d\'una hora?', { qui: 'list' }, f, `{qui: ([${F}[] | select(.minuts > 60) | .qui] | unique)}`);
  E('Quines classes tenen menys de 3 places lliures?', { classes: 'list' }, d, `{classes: [${D}[] | select(.places_lliures < 3) | .classe]}`);
  E('Quin ha estat l\'entrenament més llarg?', { qui: 'string', minuts: 'integer' }, f, `${F} | max_by(.minuts) | {qui: .qui, minuts: .minuts}`);
  E('Quina és la propera classe?', { classe: 'string', dia: 'date' }, d, `[${D}[] | ${FUT}] | min_by(.data) | {classe: .classe, dia: .data}`);
  E('Qui va entrenar el darrer cop?', { qui: 'string' }, f, `[${F}[] | ${PAST}] | max_by(.data) | {qui: .qui}`);
  E('Qui ha anat al gimnàs avui?', { qui: 'list' }, f, `{qui: [${F}[] | select(.data == "2027-01-07") | .qui]}`);
  E('Quantes sessions s\'han fet aquesta setmana?', { total: 'integer' }, f, `{total: ([${F}[] | ${WK}] | length)}`);
  E('Quina classe hi ha demà?', { classe: 'string' }, d, `first(${D}[] | select(.data == "2027-01-08")) | {classe: .classe}`);
  E('Quantes classes tenim la setmana que ve?', { total: 'integer' }, d, `{total: ([${D}[] | ${NW}] | length)}`);
  E('Quants minuts i quantes sessions ha fet la Laia?', { minuts: 'integer', sessions: 'integer' }, f, `{minuts: ${sum(`[${F}[] | select(${lc('qui', 'laia')}) | .minuts]`)}, sessions: ([${F}[] | select(${lc('qui', 'laia')})] | length)}`);
  E('Quantes classes hi ha i quantes places lliures sumen?', { classes: 'integer', places: 'integer' }, d, `{classes: (${D} | length), places: ${sum(`[${D}[] | .places_lliures]`)}}`);
  E('Aquesta setmana, quantes vegades hem anat al gimnàs i quants km hem corregut?', { sessions: 'integer', km: 'number' }, ['sessions_fetes', 'sortides_corrent'],
    `{sessions: ([.sessions_fetes[] | ${WK}] | length), km: ${sum(`[.sortides_corrent[] | ${WK} | .km]`)}}`);
  E('Quant val la quota mensual del gimnàs?', { euros: 'number' }, [], null);
}

// ---------- Club de córrer ----------
{
  const R = '.sortides_corrent', C = '.curses_properes', r = ['sortides_corrent'], c = ['curses_properes'];
  E('Quants km va fer la Sílvia el 31 de desembre?', { km: 'number' }, r, `first(${R}[] | select(${lc('qui', 'sílvia')} and .data == "2026-12-31")) | {km: .km}`);
  E('On va córrer el Marc el 5 de desembre?', { lloc: 'string' }, r, `first(${R}[] | select(${lc('qui', 'marc')} and .data == "2026-12-05")) | {lloc: .lloc}`);
  E('Quant va tardar el Marc el 2 de gener?', { minuts: 'integer' }, r, `first(${R}[] | select(${lc('qui', 'marc')} and .data == "2027-01-02")) | {minuts: .minuts}`);
  E('Quant val inscriure\'s a la Cursa de Reis?', { euros: 'number' }, c, `first(${C}[] | select(${has('nom', 'reis')})) | {euros: .euros}`);
  E('Quants km té la mitja de Granollers?', { km: 'number' }, c, `first(${C}[] | select(${has('nom', 'granollers')})) | {km: .km}`);
  E('Quan és el cross de Collserola?', { dia: 'date' }, c, `first(${C}[] | select(${has('nom', 'collserola')})) | {dia: .data}`);
  E('Qui s\'ha apuntat a la cursa solidària?', { apuntats: 'list' }, c, `first(${C}[] | select(${has('nom', 'solidària')})) | {apuntats: .apuntats}`);
  E('L\'Anna va al cross de Collserola?', { hi_va: 'boolean' }, c, `first(${C}[] | select(${has('nom', 'collserola')})) | {hi_va: ${inl('anna')}}`);
  E('Quantes sortides ha fet l\'Anna?', { total: 'integer' }, r, `{total: ([${R}[] | select(${lc('qui', 'anna')})] | length)}`);
  E('Quantes curses tenim al calendari?', { total: 'integer' }, c, `{total: (${C} | length)}`);
  E('Quantes vegades hem corregut pel Riu Ter?', { total: 'integer' }, r, `{total: ([${R}[] | select(${has('lloc', 'riu ter')})] | length)}`);
  E('A quantes curses s\'ha apuntat el Marc?', { total: 'integer' }, c, `{total: ([${C}[] | select(${inl('marc')})] | length)}`);
  E('Quants quilòmetres ha corregut la Sílvia en total?', { km: 'number' }, r, `{km: ${sum(`[${R}[] | select(${lc('qui', 'sílvia')}) | .km]`)}}`);
  E('Quants km fem de mitjana a cada sortida?', { km: 'number' }, r, `{km: ([${R}[] | .km] | add / length)}`);
  E('Quant costaria apuntar-se a totes les curses?', { euros: 'number' }, c, `{euros: ${sum(`[${C}[] | .euros]`)}}`);
  E('Quants minuts ha corregut el Marc?', { minuts: 'integer' }, r, `{minuts: ${sum(`[${R}[] | select(${lc('qui', 'marc')}) | .minuts]`)}}`);
  E('Quines curses són de més de 10 quilòmetres?', { curses: 'list' }, c, `{curses: [${C}[] | select(.km > 10) | .nom]}`);
  E('Quines curses costen menys de 10 euros?', { curses: 'list' }, c, `{curses: [${C}[] | select(.euros < 10) | .nom]}`);
  E('A quines curses va la Sílvia?', { curses: 'list' }, c, `{curses: [${C}[] | select(${inl('sílvia')}) | .nom]}`);
  E('Qui ha corregut més lluny en una sortida?', { qui: 'string', km: 'number' }, r, `${R} | max_by(.km) | {qui: .qui, km: .km}`);
  E('Quina és la propera cursa?', { cursa: 'string', dia: 'date' }, c, `[${C}[] | ${FUT}] | min_by(.data) | {cursa: .nom, dia: .data}`);
  E('Quina ha estat la sortida més curta?', { qui: 'string', km: 'number' }, r, `${R} | min_by(.km) | {qui: .qui, km: .km}`);
  E('Quants km hem corregut aquesta setmana?', { km: 'number' }, r, `{km: ${sum(`[${R}[] | ${WK} | .km]`)}}`);
  E('Quina cursa hi ha la setmana que ve?', { curses: 'list' }, c, `{curses: [${C}[] | ${NW} | .nom]}`);
  E('Quines curses hi ha aquest mes?', { curses: 'list' }, c, `{curses: [${C}[] | ${MO} | .nom]}`);
  E('Quants km hem fet els últims 7 dies?', { km: 'number' }, r, `{km: ${sum(`[${R}[] | ${L7} | .km]`)}}`);
  E('Quantes sortides ha fet el Marc i quants km en total?', { sortides: 'integer', km: 'number' }, r, `{sortides: ([${R}[] | select(${lc('qui', 'marc')})] | length), km: ${sum(`[${R}[] | select(${lc('qui', 'marc')}) | .km]`)}}`);
  E('Quina és la cursa més cara i quant costa?', { cursa: 'string', euros: 'number' }, c, `${C} | max_by(.euros) | {cursa: .nom, euros: .euros}`);
  E('Quan és la propera cursa i la propera classe de natació?', { cursa: 'date', natacio: 'date' }, ['curses_properes', 'classes_natacio'],
    `{cursa: ([.curses_properes[] | ${FUT}] | min_by(.data) | .data), natacio: ([.classes_natacio[] | ${FUT}] | min_by(.data) | .data)}`);
  E('A quina hora comença la Cursa de Reis?', { hora: 'string' }, [], null);
}

// ---------- Classes de natació ----------
{
  const N = '.classes_natacio', P = '.quotes_natacio', n = ['classes_natacio'], p = ['quotes_natacio'];
  E('A quina hora té natació la Júlia?', { hora: 'string' }, n, `first(${N}[] | select(${lc('alumne', 'júlia')})) | {hora: .hora}`);
  E('Qui és el monitor del Pol?', { monitor: 'string' }, n, `first(${N}[] | select(${lc('alumne', 'pol')})) | {monitor: .monitor}`);
  E('En quin nivell està l\'Aina?', { nivell: 'string' }, n, `first(${N}[] | select(${lc('alumne', 'aina')})) | {nivell: .nivell}`);
  E('Quant s\'ha de pagar pel Pol al gener?', { euros: 'number' }, p, `first(${P}[] | select(${lc('alumne', 'pol')} and .mes == "gener")) | {euros: .euros}`);
  E('Ha pagat ja l\'Aina el gener?', { pagada: 'boolean' }, p, `first(${P}[] | select(${lc('alumne', 'aina')} and .mes == "gener")) | {pagada: .pagada}`);
  E('Quant va pagar l\'Aina al desembre?', { euros: 'number' }, p, `first(${P}[] | select(${lc('alumne', 'aina')} and .mes == "desembre")) | {euros: .euros}`);
  E('Qui va a natació el 29 de desembre?', { alumne: 'string' }, n, `first(${N}[] | select(.data == "2026-12-29")) | {alumne: .alumne}`);
  E('Qui dona les classes de la Júlia?', { monitor: 'string' }, n, `first(${N}[] | select(${lc('alumne', 'júlia')})) | {monitor: .monitor}`);
  E('Quantes classes té la Júlia?', { total: 'integer' }, n, `{total: ([${N}[] | select(${lc('alumne', 'júlia')})] | length)}`);
  E('Quantes classes hi ha en total?', { total: 'integer' }, n, `{total: (${N} | length)}`);
  E('Quants alumnes han pagat el gener?', { total: 'integer' }, p, `{total: ([${P}[] | select(.mes == "gener" and .pagada)] | length)}`);
  E('Quantes classes fa el Rafa?', { total: 'integer' }, n, `{total: ([${N}[] | select(${lc('monitor', 'rafa')})] | length)}`);
  E('Quant hem pagat al desembre entre tots?', { euros: 'number' }, p, `{euros: ${sum(`[${P}[] | select(.mes == "desembre") | .euros]`)}}`);
  E('Quant queda per pagar?', { euros: 'number' }, p, `{euros: ${sum(`[${P}[] | select(.pagada | not) | .euros]`)}}`);
  E('Quina és la quota mitjana?', { euros: 'number' }, p, `{euros: ([${P}[] | .euros] | add / length)}`);
  E('Quant ha pagat la Júlia fins ara?', { euros: 'number' }, p, `{euros: ${sum(`[${P}[] | select(${lc('alumne', 'júlia')} and .pagada) | .euros]`)}}`);
  E('Quins nens no han pagat encara?', { alumnes: 'list' }, p, `{alumnes: ([${P}[] | select(.pagada | not) | .alumne] | unique)}`);
  E('Quins dies té classe l\'Aina?', { dies: 'list' }, n, `{dies: [${N}[] | select(${lc('alumne', 'aina')}) | .data]}`);
  E('Quins mesos ha pagat el Pol?', { mesos: 'list' }, p, `{mesos: [${P}[] | select(${lc('alumne', 'pol')} and .pagada) | .mes]}`);
  E('Qui paga més?', { alumne: 'string', euros: 'number' }, p, `${P} | max_by(.euros) | {alumne: .alumne, euros: .euros}`);
  E('Quina és la propera classe?', { alumne: 'string', hora: 'string' }, n, `[${N}[] | ${FUT}] | min_by(.data) | {alumne: .alumne, hora: .hora}`);
  E('Quan va ser la darrera classe de la Júlia?', { dia: 'date' }, n, `[${N}[] | select(${lc('alumne', 'júlia')} and .data <= "2027-01-07")] | max_by(.data) | {dia: .data}`);
  E('Quantes classes hi ha aquesta setmana?', { total: 'integer' }, n, `{total: ([${N}[] | ${WK}] | length)}`);
  E('Qui té natació la setmana que ve?', { alumnes: 'list' }, n, `{alumnes: [${N}[] | ${NW} | .alumne]}`);
  E('Qui té natació avui?', { alumne: 'string' }, n, `first(${N}[] | select(.data == "2027-01-07")) | {alumne: .alumne}`);
  E('Quant paguem aquest mes entre tots?', { euros: 'number' }, p, `{euros: ${sum(`[${P}[] | select(.mes == "gener") | .euros]`)}}`);
  E('Quant ha pagat l\'Aina i quant li falta?', { pagat: 'number', pendent: 'number' }, p, `{pagat: ${sum(`[${P}[] | select(${lc('alumne', 'aina')} and .pagada) | .euros]`)}, pendent: ${sum(`[${P}[] | select(${lc('alumne', 'aina')} and (.pagada | not)) | .euros]`)}}`);
  E('Quants nens hi ha apuntats i quantes classes en total?', { nens: 'integer', classes: 'integer' }, n, `{nens: ([${N}[] | .alumne] | unique | length), classes: (${N} | length)}`);
  E('Quan és la propera classe de natació i la propera ronda d\'escacs?', { natacio: 'date', escacs: 'date' }, ['classes_natacio', 'partides_torneig'],
    `{natacio: ([.classes_natacio[] | ${FUT}] | min_by(.data) | .data), escacs: ([.partides_torneig[] | ${FUT}] | min_by(.data) | .data)}`);
  E('Quants metres ha nedat la Júlia?', { metres: 'integer' }, [], null);
}

// ---------- Torneig d'escacs ----------
{
  const P = '.partides_torneig', J = '.jugadors_torneig', p = ['partides_torneig'], j = ['jugadors_torneig'];
  E('Quants punts porta el Ferran?', { punts: 'number' }, j, `first(${J}[] | select(${lc('nom', 'ferran')})) | {punts: .punts}`);
  E('De quin club és l\'Oriol?', { club: 'string' }, j, `first(${J}[] | select(${lc('nom', 'oriol')})) | {club: .club}`);
  E('Quin elo té l\'Enric?', { elo: 'integer' }, j, `first(${J}[] | select(${lc('nom', 'enric')})) | {elo: .elo}`);
  E('Ha pagat la Rosa la inscripció?', { pagada: 'boolean' }, j, `first(${J}[] | select(${lc('nom', 'rosa')})) | {pagada: .pagada}`);
  E('Com va acabar la partida de l\'Enric contra la Rosa?', { resultat: 'string' }, p, `first(${P}[] | select(${lc('blanques', 'enric')} and ${lc('negres', 'rosa')})) | {resultat: .resultat}`);
  E('Qui té blanques contra la Carme a la tercera ronda?', { qui: 'string' }, p, `first(${P}[] | select(.ronda == 3 and ${lc('negres', 'carme')})) | {qui: .blanques}`);
  E('Quin dia es juga la ronda 4?', { dia: 'date' }, p, `first(${P}[] | select(.ronda == 4)) | {dia: .data}`);
  E('Quin resultat va tenir l\'Oriol contra el Ferran?', { resultat: 'string' }, p, `first(${P}[] | select(${lc('blanques', 'oriol')} and ${lc('negres', 'ferran')})) | {resultat: .resultat}`);
  E('Quanta gent juga el torneig?', { total: 'integer' }, j, `{total: (${J} | length)}`);
  E('Quantes partides han acabat en taules?', { total: 'integer' }, p, `{total: ([${P}[] | select(.resultat == "1/2-1/2")] | length)}`);
  E('Quantes partides falten per jugar?', { total: 'integer' }, p, `{total: ([${P}[] | select(.resultat == "pendent")] | length)}`);
  E('Quants jugadors són del CE Granollers?', { total: 'integer' }, j, `{total: ([${J}[] | select(${has('club', 'granollers')})] | length)}`);
  E('Quants punts sumen els del CE Vic?', { punts: 'number' }, j, `{punts: ${sum(`[${J}[] | select(${has('club', 'vic')}) | .punts]`)}}`);
  E('Quin és l\'elo mitjà dels jugadors?', { elo: 'number' }, j, `{elo: ([${J}[] | .elo] | add / length)}`);
  E('Quants punts s\'han repartit fins ara?', { punts: 'number' }, j, `{punts: ${sum(`[${J}[] | .punts]`)}}`);
  E('Quants punts sumen els que no han pagat?', { punts: 'number' }, j, `{punts: ${sum(`[${J}[] | select(.pagada | not) | .punts]`)}}`);
  E('Qui no ha pagat?', { jugadors: 'list' }, j, `{jugadors: [${J}[] | select(.pagada | not) | .nom]}`);
  E('Quins jugadors passen dels 1700 d\'elo?', { jugadors: 'list' }, j, `{jugadors: [${J}[] | select(.elo > 1700) | .nom]}`);
  E('Qui porta blanques a la ronda 4?', { jugadors: 'list' }, p, `{jugadors: [${P}[] | select(.ronda == 4) | .blanques]}`);
  E('Qui va al davant del torneig?', { nom: 'string', punts: 'number' }, j, `${J} | max_by(.punts) | {nom: .nom, punts: .punts}`);
  E('Qui és el jugador més fluix segons l\'elo?', { nom: 'string', elo: 'integer' }, j, `${J} | min_by(.elo) | {nom: .nom, elo: .elo}`);
  E('Quina és la propera ronda?', { ronda: 'integer', dia: 'date' }, p, `[${P}[] | ${FUT}] | min_by(.data) | {ronda: .ronda, dia: .data}`);
  E('Quantes partides es juguen aquesta setmana?', { total: 'integer' }, p, `{total: ([${P}[] | ${WK}] | length)}`);
  E('Quantes partides es van jugar la setmana passada?', { total: 'integer' }, p, `{total: ([${P}[] | ${LW}] | length)}`);
  E('Quantes partides hi ha aquest mes?', { total: 'integer' }, p, `{total: ([${P}[] | ${MO}] | length)}`);
  E('Qui ha portat blanques aquests últims 7 dies?', { jugadors: 'list' }, p, `{jugadors: [${P}[] | ${L7} | .blanques]}`);
  E('Quants jugadors hi ha i quin és l\'elo mitjà?', { jugadors: 'integer', elo: 'number' }, j, `{jugadors: (${J} | length), elo: ([${J}[] | .elo] | add / length)}`);
  E('Quantes partides s\'han jugat i quantes han acabat en taules?', { jugades: 'integer', taules: 'integer' }, p, `{jugades: ([${P}[] | select(.resultat != "pendent")] | length), taules: ([${P}[] | select(.resultat == "1/2-1/2")] | length)}`);
  E('Quan és la propera ronda i quants partits de futbol queden?', { ronda: 'date', partits: 'integer' }, ['partides_torneig', 'calendari_partits'],
    `{ronda: ([.partides_torneig[] | ${FUT}] | min_by(.data) | .data), partits: (.calendari_partits | length)}`);
  E('Quin premi té el torneig?', { premi: 'string' }, [], null);
}

// ---------- build + verify ----------
const typeSchema = (t) => t === 'date' ? { type: 'string', description: 'AAAA-MM-DD' } : t === 'list' ? { type: 'array', items: { type: 'string' } } : { type: t };
const checkType = (t, v) => t === 'date' ? (typeof v === 'string' && /^\d{4}-\d\d-\d\d$/.test(v)) : t === 'list' ? (Array.isArray(v) && v.every(x => typeof x === 'string')) : t === 'integer' ? Number.isInteger(v) : t === 'number' ? typeof v === 'number' : typeof v === t;
let kept = [], dropped = 0, log = [];
for (const e of ex) {
  const schema = { type: 'object', properties: Object.fromEntries(Object.entries(e.props).map(([k, t]) => [k, typeSchema(t)])), required: Object.keys(e.props) };
  const out = { question: e.question, schema, queries: e.queries, filter: e.filter };
  if (e.filter === null) { kept.push(out); log.push(`NULL  ${e.question}`); continue; }
  const input = Object.fromEntries(e.queries.map(q => [q, Q[q]]));
  const r = spawnSync('jq', ['-c', e.filter], { input: JSON.stringify(input), encoding: 'utf8' });
  let why = null, res = null;
  if (r.status !== 0) why = 'jq error ' + r.stderr.trim();
  else {
    try { res = JSON.parse(r.stdout); } catch (x) { why = 'bad output ' + r.stdout; }
    if (!why) {
      const ks = Object.keys(res || {});
      if (res === null || typeof res !== 'object' || Array.isArray(res)) why = 'not object';
      else if (ks.sort().join() !== Object.keys(e.props).sort().join()) why = 'keys ' + ks;
      else for (const [k, t] of Object.entries(e.props)) { if (res[k] === null || !checkType(t, res[k])) why = `type ${k}=${JSON.stringify(res[k])} want ${t}`; }
    }
  }
  if (why) { dropped++; log.push(`DROP  ${e.question} :: ${why}`); } else { kept.push(out); log.push(`OK    ${e.question} => ${JSON.stringify(res)}`); }
}
// data checks
const lo = new Date('2026-11-28'), hi = new Date('2027-02-16');
for (const [n, rows] of Object.entries(Q)) for (const r of rows) for (const [k, v] of Object.entries(r)) if (k === 'data' && (new Date(v) < lo || new Date(v) > hi)) log.push(`DATE OUT OF RANGE ${n} ${v}`);
const doc = {
  date: DATE,
  tools: TOOLS.map(([name, qs]) => ({ name, queries: qs.map(q => ({ name: q, description: DESC[q], records: Q[q] })) })),
  examples: kept,
};
fs.writeFileSync(OUT, JSON.stringify(doc, null, 1));
fs.writeFileSync(OUT.replace('.json', '_verify.log'), log.join('\n'));
console.log(`kept ${kept.length} dropped ${dropped}`);
