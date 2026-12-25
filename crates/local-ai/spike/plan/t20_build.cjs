const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2027-04-06';
const lc = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const eq = (f, v) => `(.${f} | ascii_downcase) == "${lc(v)}"`;
const has = (f, v) => `(.${f} | ascii_downcase | contains("${lc(v)}"))`;
const inl = (f, v) => `any(.${f}[]; ascii_downcase == "${lc(v)}")`;
const R = (a, b, f = 'data') => `.${f} >= "${a}" and .${f} <= "${b}"`;
const WK = R('2027-04-05', '2027-04-11'), PW = R('2027-03-29', '2027-04-04'),
  NW = R('2027-04-12', '2027-04-18'), MO = R('2027-04-01', '2027-04-30'), L7 = R('2027-03-31', '2027-04-06');
const D = d => `.data == "${d}"`;
const Q = { T: 'trajectes_tren', F: 'repostatges', M: 'manteniment_cotxe', S: 'carregues_patinet', V: 'vols_reservats', L: 'llista_maleta' };
// helpers
const one = (T, c, m) => `first(${T}[] | select(${c})) | {${m}}`;
const cnt = (T, c, k = 'total') => `{${k}: ([${T}[] | select(${c})] | length)}`;
const sm = (T, f, c, k) => `{${k}: (([${T}[] | select(${c}) | .${f}] | add) // 0)}`;
const av = (T, f, c, k) => `{${k}: ([${T}[] | select(${c}) | .${f}] | add / length)}`;
const lst = (T, f, c, k, u = false) => `{${k}: ([${T}[] | select(${c}) | .${f}]${u ? ' | unique' : ''})}`;
const mx = (T, c, by, m, fn = 'max_by') => `[${T}[] | select(${c})] | ${fn}(.${by}) | {${m}}`;

const tools = [], ex = [];
const types = { s: { type: 'string' }, n: { type: 'number' }, i: { type: 'integer' }, b: { type: 'boolean' }, as: { type: 'array', items: { type: 'string' } }, d: { type: 'string', description: 'AAAA-MM-DD' } };
function E(q, props, filter) {
  const properties = {};
  for (const [k, t] of Object.entries(props)) properties[k] = types[t];
  const schema = { type: 'object', properties, required: Object.keys(props) };
  let f = filter, queries = [];
  if (f !== null) {
    for (const [tok, name] of Object.entries(Q)) {
      const re = new RegExp('@' + tok + '(?![A-Za-z])', 'g');
      if (re.test(f)) { queries.push(name); f = f.replace(re, '.' + name); }
    }
  }
  ex.push({ question: q, schema, queries, filter: f });
}
const rec = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

// ---------- TREN
const trenK = ['data', 'qui', 'origen', 'desti', 'hora_sortida', 'retard_minuts', 'preu'];
const tren = rec(trenK, [
  ['2027-03-10', 'Jordi', 'Terrassa', 'Barcelona Sants', '07:15', 5, 3.5],
  ['2027-03-18', 'Marta', 'Sabadell', 'Barcelona Sants', '07:42', 0, 3.5],
  ['2027-03-22', 'Pau', 'Cerdanyola', 'Plaça Catalunya', '08:30', 9, 2.5],
  ['2027-03-25', 'Jordi', 'Terrassa', 'Barcelona Sants', '07:15', 12, 3.5],
  ['2027-03-31', 'Marta', 'Sabadell', 'Barcelona Sants', '07:42', 3, 3.5],
  ['2027-04-01', 'Jordi', 'Terrassa', 'Barcelona Sants', '07:15', 0, 3.5],
  ['2027-04-02', 'Marta', 'Sabadell', 'Plaça Catalunya', '08:05', 20, 4.5],
  ['2027-04-05', 'Marta', 'Sabadell', 'Barcelona Sants', '07:42', 7, 3.5],
  ['2027-04-05', 'Jordi', 'Terrassa', 'Barcelona Sants', '07:15', 0, 3.5],
  ['2027-04-06', 'Marta', 'Sabadell', 'Barcelona Sants', '07:42', 0, 3.5]]);
tools.push({ name: 'Trajectes en tren', queries: [{ name: Q.T, description: "Torna els trajectes de tren fets cada dia: data, qui el fa, estació d'origen i de destinació, hora de sortida, minuts de retard i preu del bitllet en euros.", records: tren }] });
const T = '@T';
E("A quina hora va sortir la Marta ahir?", { hora: 's' }, one(T, `${eq('qui', 'marta')} and ${D('2027-04-05')}`, 'hora: .hora_sortida'));
E("Quants minuts de retard portava el tren del 2 d'abril?", { minuts: 'n' }, one(T, D('2027-04-02'), 'minuts: .retard_minuts'));
E("Destinació del trajecte del Pau", { desti: 's' }, one(T, eq('qui', 'pau'), 'desti: .desti'));
E("Quant va costar el bitllet de la Marta del 2 d'abril?", { euros: 'n' }, one(T, `${eq('qui', 'marta')} and ${D('2027-04-02')}`, 'euros: .preu'));
E("Des de quina estació agafa el tren el Pau?", { estacio: 's' }, one(T, eq('qui', 'pau'), 'estacio: .origen'));
E("Quin dia va tenir 12 minuts de retard el Jordi?", { dia: 'd' }, one(T, `${eq('qui', 'jordi')} and .retard_minuts == 12`, 'dia: .data'));
E("Data del trajecte amb sortida a les 08:05", { dia: 'd' }, one(T, '.hora_sortida == "08:05"', 'dia: .data'));
E("Quantes vegades ha anat en tren el Jordi?", { total: 'i' }, cnt(T, eq('qui', 'jordi')));
E("Quants trajectes tenim apuntats?", { total: 'i' }, `{total: (${T} | length)}`);
E("Quantes vegades ha arribat tard el tren de la Marta?", { total: 'i' }, cnt(T, `${eq('qui', 'marta')} and .retard_minuts > 0`));
E("Nombre de trajectes amb destinació Plaça Catalunya", { total: 'i' }, cnt(T, has('desti', 'plaça catalunya')));
E("Total d'euros pagats en bitllets per la Marta", { euros: 'n' }, sm(T, 'preu', eq('qui', 'marta'), 'euros'));
E("Quants minuts de retard ha acumulat el Jordi?", { minuts: 'n' }, sm(T, 'retard_minuts', eq('qui', 'jordi'), 'minuts'));
E("Quin retard mitjà tenen els trens de la Marta?", { minuts: 'n' }, av(T, 'retard_minuts', eq('qui', 'marta'), 'minuts'));
E("Mitjana de minuts de retard de tots els trajectes", { minuts: 'n' }, `{minuts: ([${T}[] | .retard_minuts] | add / length)}`);
E("Quins dies ha anat a Plaça Catalunya la Marta?", { dies: 'as' }, lst(T, 'data', `${eq('qui', 'marta')} and ${has('desti', 'plaça catalunya')}`, 'dies'));
E("Llista de dies amb un retard superior a 10 minuts", { dies: 'as' }, lst(T, 'data', '.retard_minuts > 10', 'dies'));
E("Qui ha arribat a Plaça Catalunya algun dia?", { persones: 'as' }, lst(T, 'qui', has('desti', 'plaça catalunya'), 'persones', true));
E("A quines hores surt el tren de la Marta?", { hores: 'as' }, lst(T, 'hora_sortida', eq('qui', 'marta'), 'hores', true));
E("Quin va ser el trajecte amb més retard?", { dia: 'd', minuts: 'n' }, `${T} | max_by(.retard_minuts) | {dia: .data, minuts: .retard_minuts}`);
E("Preu del bitllet més barat", { euros: 'n' }, `${T} | min_by(.preu) | {euros: .preu}`);
E("Quan va viatjar el Jordi per última vegada?", { dia: 'd' }, mx(T, `${eq('qui', 'jordi')} and .data <= "${DATE}"`, 'data', 'dia: .data'));
E("Quants trajectes s'han fet aquesta setmana?", { total: 'i' }, cnt(T, WK));
E("Total de minuts de retard de la setmana passada", { minuts: 'n' }, sm(T, 'retard_minuts', PW, 'minuts'));
E("Qui ha agafat el tren avui?", { persones: 'as' }, lst(T, 'qui', D(DATE), 'persones'));
E("Quants diners hem gastat en tren aquest mes?", { euros: 'n' }, sm(T, 'preu', MO, 'euros'));
E("Quants trajectes ha fet la Marta i quant ha gastat en bitllets?", { total: 'i', euros: 'n' },
  `{total: ([${T}[] | select(${eq('qui', 'marta')})] | length), euros: (([${T}[] | select(${eq('qui', 'marta')}) | .preu] | add) // 0)}`);
E("Hora i destinació del darrer trajecte del Pau", { hora: 's', desti: 's' }, mx(T, `${eq('qui', 'pau')} and .data <= "${DATE}"`, 'data', 'hora: .hora_sortida, desti: .desti'));
E("Quants euros hem gastat aquest mes entre tren i gasolina?", { tren: 'n', gasolina: 'n' },
  `{tren: (([@T[] | select(${MO}) | .preu] | add) // 0), gasolina: (([@F[] | select(${MO}) | .euros] | add) // 0)}`);
E("Quin temps farà demà a Sabadell?", { previsio: 's' }, null);

// ---------- COMBUSTIBLE
const fuelK = ['data', 'vehicle', 'qui', 'estacio', 'litres', 'euros'];
const fuel = rec(fuelK, [
  ['2027-02-28', 'Ibiza', 'Anna', 'Bonpreu Mataró', 41, 65],
  ['2027-03-04', 'Ibiza', 'Anna', 'Repsol Mataró', 38.5, 62.5],
  ['2027-03-12', 'Kangoo', 'Ramon', 'Cepsa Granollers', 52, 84],
  ['2027-03-16', 'Ibiza', 'Anna', 'Bonpreu Mataró', 35, 54.5],
  ['2027-03-23', 'Kangoo', 'Ramon', 'Repsol Mataró', 48.5, 80.5],
  ['2027-03-27', 'Ibiza', 'Anna', 'Cepsa Granollers', 40, 66],
  ['2027-04-01', 'Ibiza', 'Anna', 'Repsol Mataró', 36.5, 60.5],
  ['2027-04-03', 'Kangoo', 'Ramon', 'Bonpreu Mataró', 50, 78.5],
  ['2027-04-05', 'Ibiza', 'Laia', 'Cepsa Granollers', 30, 49],
  ['2027-04-06', 'Kangoo', 'Ramon', 'Repsol Mataró', 45.5, 75.5]]);
tools.push({ name: 'Gasolina del cotxe', queries: [{ name: Q.F, description: "Torna els repostatges de combustible: data, cotxe (vehicle), qui ha omplert el dipòsit, estació de servei, litres posats i euros pagats.", records: fuel }] });
const F = '@F';
E("Quants litres vam posar ahir?", { litres: 'n' }, one(F, D('2027-04-05'), 'litres: .litres'));
E("Quant va costar el ple del 12 de març?", { euros: 'n' }, one(F, D('2027-03-12'), 'euros: .euros'));
E("Estació on va repostar la Laia", { estacio: 's' }, one(F, eq('qui', 'laia'), 'estacio: .estacio'));
E("Qui va omplir el dipòsit el 3 d'abril?", { qui: 's' }, one(F, D('2027-04-03'), 'qui: .qui'));
E("Quin cotxe va repostar a Cepsa el 27 de març?", { cotxe: 's' }, one(F, `${D('2027-03-27')} and ${has('estacio', 'cepsa')}`, 'cotxe: .vehicle'));
E("Quin dia va pagar l'Anna 66 euros?", { dia: 'd' }, one(F, `${eq('qui', 'anna')} and .euros == 66`, 'dia: .data'));
E("Import del repostatge d'avui", { euros: 'n' }, one(F, D(DATE), 'euros: .euros'));
E("Quantes vegades ha omplert el dipòsit el Ramon?", { total: 'i' }, cnt(F, eq('qui', 'ramon')));
E("Quants cops hem anat a Bonpreu?", { total: 'i' }, cnt(F, has('estacio', 'bonpreu')));
E("Nombre total de repostatges registrats", { total: 'i' }, `{total: (${F} | length)}`);
E("Quants repostatges té l'Ibiza?", { total: 'i' }, cnt(F, eq('vehicle', 'ibiza')));
E("Total de litres posats al Kangoo", { litres: 'n' }, sm(F, 'litres', eq('vehicle', 'kangoo'), 'litres'));
E("Quant ha gastat l'Anna en gasolina en total?", { euros: 'n' }, sm(F, 'euros', eq('qui', 'anna'), 'euros'));
E("Quant paga de mitjana el Ramon cada cop que omple?", { euros: 'n' }, av(F, 'euros', eq('qui', 'ramon'), 'euros'));
E("Quants litres entren de mitjana a l'Ibiza?", { litres: 'n' }, av(F, 'litres', eq('vehicle', 'ibiza'), 'litres'));
E("Llista d'estacions de servei utilitzades", { estacions: 'as' }, `{estacions: ([${F}[] | .estacio] | unique)}`);
E("Quins dies ha omplert el Kangoo?", { dies: 'as' }, lst(F, 'data', eq('vehicle', 'kangoo'), 'dies'));
E("Dies amb un import superior a 75 euros", { dies: 'as' }, lst(F, 'data', '.euros > 75', 'dies'));
E("Qui ha repostat a Granollers?", { persones: 'as' }, lst(F, 'qui', has('estacio', 'granollers'), 'persones', true));
E("Quin ha estat el ple més car?", { dia: 'd', euros: 'n' }, `${F} | max_by(.euros) | {dia: .data, euros: .euros}`);
E("Qui ha posat menys litres d'un sol cop i quants?", { qui: 's', litres: 'n' }, `${F} | min_by(.litres) | {qui: .qui, litres: .litres}`);
E("Quan va omplir per última vegada l'Anna?", { dia: 'd' }, mx(F, `${eq('qui', 'anna')} and .data <= "${DATE}"`, 'data', 'dia: .data'));
E("Quants diners hem gastat en gasolina aquesta setmana?", { euros: 'n' }, sm(F, 'euros', WK, 'euros'));
E("Total de litres de la setmana passada", { litres: 'n' }, sm(F, 'litres', PW, 'litres'));
E("Qui va repostar ahir?", { qui: 's' }, one(F, D('2027-04-05'), 'qui: .qui'));
E("Quantes vegades hem repostat aquest mes?", { total: 'i' }, cnt(F, MO));
E("Quants litres i quants euros ha posat la Laia?", { litres: 'n', euros: 'n' },
  `{litres: (([${F}[] | select(${eq('qui', 'laia')}) | .litres] | add) // 0), euros: (([${F}[] | select(${eq('qui', 'laia')}) | .euros] | add) // 0)}`);
E("Quin és el ple més barat i quin dia va ser?", { dia: 'd', euros: 'n' }, `${F} | min_by(.euros) | {dia: .data, euros: .euros}`);
E("Quant hem gastat aquest mes en gasolina i en feines del cotxe?", { gasolina: 'n', manteniment: 'n' },
  `{gasolina: (([@F[] | select(${MO}) | .euros] | add) // 0), manteniment: (([@M[] | select(${MO} and .fet) | .euros] | add) // 0)}`);
E("Quin preu tindrà la gasolina la setmana que ve?", { preu: 'n' }, null);

// ---------- MANTENIMENT
const mK = ['data', 'vehicle', 'tipus', 'taller', 'euros', 'fet'];
const man = rec(mK, [
  ['2027-02-27', 'Ibiza', "canvi d'oli", 'Taller Casals', 85, true],
  ['2027-03-09', 'Kangoo', 'pastilles de fre', 'Taller Casals', 140, true],
  ['2027-03-20', 'Ibiza', 'pneumàtics', 'Pneus Vallès', 320, true],
  ['2027-03-30', 'Kangoo', 'ITV', 'ITV Granollers', 40.5, true],
  ['2027-04-02', 'Ibiza', 'bateria', 'Taller Casals', 110, true],
  ['2027-04-08', 'Kangoo', "canvi d'oli", 'Taller Casals', 95, false],
  ['2027-04-14', 'Ibiza', 'ITV', 'ITV Granollers', 40.5, false],
  ['2027-04-22', 'Ibiza', 'frens', 'Taller Casals', 180, false],
  ['2027-05-05', 'Kangoo', 'pneumàtics', 'Pneus Vallès', 360, false]]);
tools.push({ name: 'Manteniment del cotxe', queries: [{ name: Q.M, description: "Torna les feines de manteniment dels cotxes, fetes i pendents: data, cotxe (vehicle), tipus de feina, taller, euros (cost o pressupost) i si ja està feta (fet, sí o no).", records: man }] });
const M = '@M';
E("On van canviar l'oli de l'Ibiza?", { taller: 's' }, one(M, `${eq('vehicle', 'ibiza')} and ${has('tipus', 'oli')}`, 'taller: .taller'));
E("Quant van costar els pneumàtics de l'Ibiza?", { euros: 'n' }, one(M, `${eq('vehicle', 'ibiza')} and ${has('tipus', 'pneum')}`, 'euros: .euros'));
E("Data de la ITV de l'Ibiza", { dia: 'd' }, one(M, `${eq('vehicle', 'ibiza')} and ${has('tipus', 'itv')}`, 'dia: .data'));
E("Quant ens costarà el canvi de frens?", { euros: 'n' }, one(M, has('tipus', 'frens'), 'euros: .euros'));
E("Ja han canviat la bateria?", { fet: 'b' }, one(M, has('tipus', 'bateria'), 'fet: .fet'));
E("Taller on es passa la ITV", { taller: 's' }, one(M, has('tipus', 'itv'), 'taller: .taller'));
E("Quin dia van canviar les pastilles de fre?", { dia: 'd' }, one(M, has('tipus', 'pastilles'), 'dia: .data'));
E("Quantes revisions ja estan fetes?", { total: 'i' }, cnt(M, '.fet'));
E("Nombre de feines pendents", { total: 'i' }, cnt(M, '.fet | not'));
E("Quantes feines té apuntades el Kangoo?", { total: 'i' }, cnt(M, eq('vehicle', 'kangoo')));
E("Quantes entrades hi ha a la llista de manteniment?", { total: 'i' }, `{total: (${M} | length)}`);
E("Total d'euros gastats en feines ja fetes", { euros: 'n' }, sm(M, 'euros', '.fet', 'euros'));
E("Quant ens gastarem encara en el que queda pendent?", { euros: 'n' }, sm(M, 'euros', '.fet | not', 'euros'));
E("Quant costa de mitjana cada feina feta?", { euros: 'n' }, av(M, 'euros', '.fet', 'euros'));
E("Quant hem pagat en total al Taller Casals?", { euros: 'n' }, sm(M, 'euros', `.fet and ${has('taller', 'casals')}`, 'euros'));
E("Què s'ha fet a l'Ibiza?", { feines: 'as' }, lst(M, 'tipus', `${eq('vehicle', 'ibiza')} and .fet`, 'feines'));
E("Llista de feines pendents", { feines: 'as' }, lst(M, 'tipus', '.fet | not', 'feines'));
E("Quins dies tenim feines pendents al Kangoo?", { dies: 'as' }, lst(M, 'data', `${eq('vehicle', 'kangoo')} and (.fet | not)`, 'dies'));
E("Quins tallers fem servir?", { tallers: 'as' }, `{tallers: ([${M}[] | .taller] | unique)}`);
E("Quina ha estat la feina més cara de les que ja estan fetes?", { feina: 's', euros: 'n' }, mx(M, '.fet', 'euros', 'feina: .tipus, euros: .euros'));
E("Propera feina programada: tipus, cotxe i data", { feina: 's', cotxe: 's', dia: 'd' }, mx(M, `.data >= "${DATE}"`, 'data', 'feina: .tipus, cotxe: .vehicle, dia: .data', 'min_by'));
E("Què van fer l'última vegada al taller?", { feina: 's' }, mx(M, `.data <= "${DATE}"`, 'data', 'feina: .tipus'));
E("Què toca fer aquesta setmana?", { feines: 'as' }, lst(M, 'tipus', WK, 'feines'));
E("Feines de la setmana passada", { feines: 'as' }, lst(M, 'tipus', PW, 'feines'));
E("Quant hem gastat aquest mes en el cotxe?", { euros: 'n' }, sm(M, 'euros', `${MO} and .fet`, 'euros'));
E("Quantes feines hi ha la setmana que ve?", { total: 'i' }, cnt(M, NW));
E("Quantes feines queden i quant costaran en total?", { total: 'i', euros: 'n' },
  `{total: ([${M}[] | select(.fet | not)] | length), euros: (([${M}[] | select(.fet | not) | .euros] | add) // 0)}`);
E("Feina feta més barata: tipus i import", { feina: 's', euros: 'n' }, mx(M, '.fet', 'euros', 'feina: .tipus, euros: .euros', 'min_by'));
E("Quantes feines pendents hi ha al cotxe i quantes càrregues del patinet hi ha hagut aquest mes?", { pendents: 'i', carregues: 'i' },
  `{pendents: ([@M[] | select(.fet | not)] | length), carregues: ([@S[] | select(${MO})] | length)}`);
E("Quants quilòmetres té el Kangoo?", { quilometres: 'n' }, null);

// ---------- PATINET
const sK = ['data', 'qui', 'lloc', 'minuts', 'bateria_inici', 'bateria_final'];
const pat = rec(sK, [
  ['2027-03-02', 'Nil', 'Rebost', 240, 15, 100],
  ['2027-03-09', 'Aina', 'Garatge', 150, 30, 95],
  ['2027-03-15', 'Nil', 'Rebost', 200, 10, 100],
  ['2027-03-21', 'Aina', 'Escola', 90, 40, 80],
  ['2027-03-28', 'Nil', 'Garatge', 180, 25, 100],
  ['2027-03-30', 'Aina', 'Rebost', 100, 45, 85],
  ['2027-04-01', 'Aina', 'Garatge', 120, 35, 90],
  ['2027-04-03', 'Nil', 'Rebost', 210, 5, 100],
  ['2027-04-05', 'Aina', 'Escola', 60, 50, 75],
  ['2027-04-06', 'Nil', 'Garatge', 150, 30, 95]]);
tools.push({ name: 'Patinet elèctric', queries: [{ name: Q.S, description: "Torna les càrregues del patinet elèctric: data, qui el carrega, lloc, minuts de càrrega i percentatge de bateria a l'inici i al final.", records: pat }] });
const S = '@S';
E("Fins a quin percentatge va carregar-se ahir el patinet?", { percentatge: 'i' }, one(S, D('2027-04-05'), 'percentatge: .bateria_final'));
E("On va carregar l'Aina el 21 de març?", { lloc: 's' }, one(S, `${eq('qui', 'aina')} and ${D('2027-03-21')}`, 'lloc: .lloc'));
E("Durada de la càrrega d'avui en minuts", { minuts: 'n' }, one(S, D(DATE), 'minuts: .minuts'));
E("Qui va carregar el patinet el 3 d'abril?", { qui: 's' }, one(S, D('2027-04-03'), 'qui: .qui'));
E("Amb quanta bateria va començar el Nil el 15 de març?", { percentatge: 'i' }, one(S, `${eq('qui', 'nil')} and ${D('2027-03-15')}`, 'percentatge: .bateria_inici'));
E("Quin dia es va carregar una hora a l'escola?", { dia: 'd' }, one(S, `${has('lloc', 'escola')} and .minuts == 60`, 'dia: .data'));
E("Minuts de càrrega de l'Aina el 30 de març", { minuts: 'n' }, one(S, `${eq('qui', 'aina')} and ${D('2027-03-30')}`, 'minuts: .minuts'));
E("Quantes vegades ha carregat el patinet l'Aina?", { total: 'i' }, cnt(S, eq('qui', 'aina')));
E("Nombre de càrregues al garatge", { total: 'i' }, cnt(S, has('lloc', 'garatge')));
E("Quantes càrregues hi ha apuntades?", { total: 'i' }, `{total: (${S} | length)}`);
E("Quantes vegades ha arribat al cent per cent?", { total: 'i' }, cnt(S, '.bateria_final == 100'));
E("Total de minuts de càrrega del Nil", { minuts: 'n' }, sm(S, 'minuts', eq('qui', 'nil'), 'minuts'));
E("Quant carrega de mitjana l'Aina cada cop?", { minuts: 'n' }, av(S, 'minuts', eq('qui', 'aina'), 'minuts'));
E("Quants minuts ha carregat el patinet en total?", { minuts: 'n' }, `{minuts: ([${S}[] | .minuts] | add)}`);
E("Bateria inicial mitjana de les càrregues del Nil", { percentatge: 'n' }, av(S, 'bateria_inici', eq('qui', 'nil'), 'percentatge'));
E("Quins dies ha carregat el Nil?", { dies: 'as' }, lst(S, 'data', eq('qui', 'nil'), 'dies'));
E("Dies en què la càrrega va començar per sota del 15%", { dies: 'as' }, lst(S, 'data', '.bateria_inici < 15', 'dies'));
E("On es carrega el patinet?", { llocs: 'as' }, `{llocs: ([${S}[] | .lloc] | unique)}`);
E("Qui carrega a l'escola?", { persones: 'as' }, lst(S, 'qui', has('lloc', 'escola'), 'persones', true));
E("Quina va ser la càrrega més llarga?", { dia: 'd', qui: 's' }, `${S} | max_by(.minuts) | {dia: .data, qui: .qui}`);
E("Càrrega que ha acabat amb menys bateria: dia i percentatge", { dia: 'd', percentatge: 'i' }, `${S} | min_by(.bateria_final) | {dia: .data, percentatge: .bateria_final}`);
E("Quan va carregar el patinet l'Aina per última vegada?", { dia: 'd' }, mx(S, `${eq('qui', 'aina')} and .data <= "${DATE}"`, 'data', 'dia: .data'));
E("Quantes vegades hem carregat el patinet aquesta setmana?", { total: 'i' }, cnt(S, WK));
E("Persones que han carregat el patinet la setmana passada", { persones: 'as' }, lst(S, 'qui', PW, 'persones', true));
E("Quants minuts hem carregat els últims 7 dies?", { minuts: 'n' }, sm(S, 'minuts', L7, 'minuts'));
E("Quantes càrregues hi ha hagut aquest mes?", { total: 'i' }, cnt(S, MO));
E("Quantes càrregues ha fet el Nil i quants minuts en total?", { total: 'i', minuts: 'n' },
  `{total: ([${S}[] | select(${eq('qui', 'nil')})] | length), minuts: (([${S}[] | select(${eq('qui', 'nil')}) | .minuts] | add) // 0)}`);
E("Càrrega més curta: qui i quants minuts", { qui: 's', minuts: 'n' }, `${S} | min_by(.minuts) | {qui: .qui, minuts: .minuts}`);
E("Quantes càrregues del patinet i quants trajectes en tren hi ha hagut aquesta setmana?", { carregues: 'i', trajectes: 'i' },
  `{carregues: ([@S[] | select(${WK})] | length), trajectes: ([@T[] | select(${WK})] | length)}`);
E("Quants quilòmetres fa el patinet amb una càrrega?", { quilometres: 'n' }, null);

// ---------- VOLS
const vK = ['data', 'desti', 'companyia', 'preu', 'viatgers', 'confirmat'];
const vols = rec(vK, [
  ['2027-02-27', 'París', 'Vueling', 92, ['Jordi'], true],
  ['2027-03-12', 'Londres', 'Vueling', 157, ['Marta', 'Jordi'], true],
  ['2027-03-26', 'Roma', 'Ryanair', 52, ['Pau'], true],
  ['2027-04-02', 'Lisboa', 'TAP', 188.5, ['Marta', 'Jordi'], true],
  ['2027-04-09', 'Palma', 'Vueling', 144, ['Marta', 'Jordi', 'Pau'], true],
  ['2027-04-16', 'Berlín', 'Ryanair', 63.5, ['Clara'], true],
  ['2027-04-24', 'Amsterdam', 'Transavia', 212, ['Marta', 'Jordi'], false],
  ['2027-05-03', 'Sevilla', 'Vueling', 87.5, ['Pau'], false],
  ['2027-05-14', 'Dublín', 'Aer Lingus', 176, ['Clara', 'Marta'], true]]);
tools.push({ name: 'Reserves de vols', queries: [{ name: Q.V, description: "Torna les reserves de vols: data de sortida, ciutat de destinació, companyia, preu total en euros, llista de viatgers i si la reserva està confirmada (sí o no).", records: vols }] });
const V = '@V';
E("A on va la Clara el 16 d'abril?", { ciutat: 's' }, one(V, `${D('2027-04-16')} and ${inl('viatgers', 'clara')}`, 'ciutat: .desti'));
E("Quant val el vol de Sevilla?", { euros: 'n' }, one(V, has('desti', 'sevilla'), 'euros: .preu'));
E("Companyia del vol a Amsterdam", { companyia: 's' }, one(V, has('desti', 'amsterdam'), 'companyia: .companyia'));
E("Quin dia vam anar a Lisboa?", { dia: 'd' }, one(V, has('desti', 'lisboa'), 'dia: .data'));
E("Ja està confirmat el vol de Sevilla?", { confirmat: 'b' }, one(V, has('desti', 'sevilla'), 'confirmat: .confirmat'));
E("Qui va a Palma?", { viatgers: 'as' }, one(V, has('desti', 'palma'), 'viatgers: .viatgers'));
E("Preu pagat pel vol a Londres", { euros: 'n' }, one(V, has('desti', 'londres'), 'euros: .preu'));
E("Quants vols té la Marta?", { total: 'i' }, cnt(V, inl('viatgers', 'marta')));
E("Nombre de vols sense confirmar", { total: 'i' }, cnt(V, '.confirmat | not'));
E("Quantes reserves de vol tenim?", { total: 'i' }, `{total: (${V} | length)}`);
E("Quants vols agafem amb Vueling?", { total: 'i' }, cnt(V, has('companyia', 'vueling')));
E("Total d'euros gastats en vols", { euros: 'n' }, `{euros: ([${V}[] | .preu] | add)}`);
E("Quant costa de mitjana un vol de Vueling?", { euros: 'n' }, av(V, 'preu', has('companyia', 'vueling'), 'euros'));
E("Quants euros sumen els vols que encara no estan confirmats?", { euros: 'n' }, sm(V, 'preu', '.confirmat | not', 'euros'));
E("Total d'euros dels vols amb el Jordi", { euros: 'n' }, sm(V, 'preu', inl('viatgers', 'jordi'), 'euros'));
E("A quines ciutats viatja el Pau?", { ciutats: 'as' }, lst(V, 'desti', inl('viatgers', 'pau'), 'ciutats'));
E("Ciutats dels vols sense confirmar", { ciutats: 'as' }, lst(V, 'desti', '.confirmat | not', 'ciutats'));
E("Amb quines companyies volem?", { companyies: 'as' }, `{companyies: ([${V}[] | .companyia] | unique)}`);
E("Quins vols costen més de 150 euros?", { ciutats: 'as' }, lst(V, 'desti', '.preu > 150', 'ciutats'));
E("Quin és el vol més car?", { ciutat: 's', euros: 'n' }, `${V} | max_by(.preu) | {ciutat: .desti, euros: .preu}`);
E("Proper vol: destinació i data", { ciutat: 's', dia: 'd' }, mx(V, `.data >= "${DATE}"`, 'data', 'ciutat: .desti, dia: .data', 'min_by'));
E("On vam anar l'últim cop en avió?", { ciutat: 's' }, mx(V, `.data <= "${DATE}"`, 'data', 'ciutat: .desti'));
E("Quants vols tenim aquesta setmana?", { total: 'i' }, cnt(V, WK));
E("Destinació dels vols de la setmana que ve", { ciutats: 'as' }, lst(V, 'desti', NW, 'ciutats'));
E("Quant vam pagar en vols la setmana passada?", { euros: 'n' }, sm(V, 'preu', PW, 'euros'));
E("Quants vols tenim aquest mes?", { total: 'i' }, cnt(V, MO));
E("Quants vols té el Jordi i quant paguen entre tots?", { total: 'i', euros: 'n' },
  `{total: ([${V}[] | select(${inl('viatgers', 'jordi')})] | length), euros: (([${V}[] | select(${inl('viatgers', 'jordi')}) | .preu] | add) // 0)}`);
E("Vol més barat: destinació i dia", { ciutat: 's', dia: 'd' }, `${V} | min_by(.preu) | {ciutat: .desti, dia: .data}`);
E("Quants vols tenim aquesta setmana i quantes coses falten a la maleta?", { vols: 'i', falten: 'i' },
  `{vols: ([@V[] | select(${WK})] | length), falten: ([@L[] | select(.posat | not)] | length)}`);
E("Quina porta d'embarcament tindrem a Palma?", { porta: 's' }, null);

// ---------- MALETA
const lK = ['article', 'categoria', 'per_a', 'quantitat', 'posat', 'data_limit'];
const mal = rec(lK, [
  ['Passaport', 'documents', 'Marta', 1, true, '2027-04-03'],
  ['Passaport', 'documents', 'Jordi', 1, true, '2027-04-03'],
  ["Adaptador d'endoll", 'electrònica', 'Marta', 1, false, '2027-04-07'],
  ['Banyador', 'roba', 'Pau', 2, false, '2027-04-08'],
  ['Crema solar', 'higiene', 'Marta', 1, false, '2027-04-07'],
  ['Samarretes', 'roba', 'Jordi', 5, false, '2027-04-08'],
  ["Targeta d'embarcament", 'documents', 'Marta', 1, false, '2027-04-09'],
  ['Carregador del mòbil', 'electrònica', 'Jordi', 1, true, '2027-04-05'],
  ['Raspall de dents', 'higiene', 'Pau', 1, false, '2027-04-08'],
  ['Jaqueta', 'roba', 'Marta', 1, true, '2027-04-02'],
  ['Auriculars', 'electrònica', 'Pau', 1, true, '2027-04-04'],
  ['Medicaments', 'higiene', 'Jordi', 1, false, '2027-04-10']]);
tools.push({ name: 'Llista de maleta', queries: [{ name: Q.L, description: "Torna els articles de la llista de la maleta: nom de l'article, categoria, de qui és (per_a), quantitat d'unitats, si ja està a la maleta (posat, sí o no) i data límit per tenir-lo llest.", records: mal }] });
const L = '@L';
E("Quantes samarretes s'ha d'endur el Jordi?", { quantitat: 'i' }, one(L, `${has('article', 'samarretes')} and ${eq('per_a', 'jordi')}`, 'quantitat: .quantitat'));
E("Per quan ha d'estar preparada la crema solar?", { dia: 'd' }, one(L, has('article', 'crema solar'), 'dia: .data_limit'));
E("Ja ha posat el passaport la Marta?", { posat: 'b' }, one(L, `${has('article', 'passaport')} and ${eq('per_a', 'marta')}`, 'posat: .posat'));
E("Propietari del banyador", { persona: 's' }, one(L, has('article', 'banyador'), 'persona: .per_a'));
E("A quina categoria pertany l'adaptador d'endoll?", { categoria: 's' }, one(L, has('article', 'adaptador'), 'categoria: .categoria'));
E("Fins quan puc deixar els medicaments?", { dia: 'd' }, one(L, has('article', 'medicaments'), 'dia: .data_limit'));
E("Unitats de banyadors del Pau", { quantitat: 'i' }, one(L, `${has('article', 'banyador')} and ${eq('per_a', 'pau')}`, 'quantitat: .quantitat'));
E("Quantes coses falten per posar a la maleta?", { total: 'i' }, cnt(L, '.posat | not'));
E("Nombre d'articles de la llista", { total: 'i' }, `{total: (${L} | length)}`);
E("Quantes coses du la Marta?", { total: 'i' }, cnt(L, eq('per_a', 'marta')));
E("Quants articles són de roba?", { total: 'i' }, cnt(L, eq('categoria', 'roba')));
E("Total de peces de roba", { unitats: 'i' }, sm(L, 'quantitat', eq('categoria', 'roba'), 'unitats'));
E("Quantes unitats en total du el Jordi?", { unitats: 'i' }, sm(L, 'quantitat', eq('per_a', 'jordi'), 'unitats'));
E("Quantes unitats té de mitjana cada article?", { unitats: 'n' }, `{unitats: ([${L}[] | .quantitat] | add / length)}`);
E("Quantes unitats ja estan dins la maleta?", { unitats: 'i' }, sm(L, 'quantitat', '.posat', 'unitats'));
E("Què ha de portar el Pau?", { articles: 'as' }, lst(L, 'article', eq('per_a', 'pau'), 'articles'));
E("Articles que falten per posar a la Marta", { articles: 'as' }, lst(L, 'article', `${eq('per_a', 'marta')} and (.posat | not)`, 'articles'));
E("Quins documents cal portar?", { articles: 'as' }, lst(L, 'article', eq('categoria', 'documents'), 'articles', true));
E("Què hi ha a la llista d'higiene?", { articles: 'as' }, lst(L, 'article', eq('categoria', 'higiene'), 'articles'));
E("De quin article se'n porten més unitats?", { article: 's', quantitat: 'i' }, `${L} | max_by(.quantitat) | {article: .article, quantitat: .quantitat}`);
E("Article amb la data límit més primerenca", { article: 's' }, `${L} | min_by(.data_limit) | {article: .article}`);
E("Quina és l'última cosa que cal tenir llesta?", { article: 's' }, `${L} | max_by(.data_limit) | {article: .article}`);
E("Què hem de tenir a punt demà?", { articles: 'as' }, lst(L, 'article', '.data_limit == "2027-04-07"', 'articles'));
E("Nombre d'articles amb data límit aquesta setmana", { total: 'i' }, cnt(L, R('2027-04-05', '2027-04-11', 'data_limit')));
E("Què havia d'estar llest ahir?", { articles: 'as' }, lst(L, 'article', '.data_limit == "2027-04-05"', 'articles'));
E("Què havia d'estar a punt la setmana passada?", { articles: 'as' }, lst(L, 'article', R('2027-03-29', '2027-04-04', 'data_limit'), 'articles', true));
E("Quantes coses falten i quantes unitats sumen?", { total: 'i', unitats: 'i' },
  `{total: ([${L}[] | select(.posat | not)] | length), unitats: (([${L}[] | select(.posat | not) | .quantitat] | add) // 0)}`);
E("Unitats de roba i nombre d'articles del Pau", { unitats: 'i', articles: 'i' },
  `{unitats: (([${L}[] | select(${eq('per_a', 'pau')} and ${eq('categoria', 'roba')}) | .quantitat] | add) // 0), articles: ([${L}[] | select(${eq('per_a', 'pau')})] | length)}`);
E("Quin és el proper vol i quantes coses falten per posar a la maleta?", { ciutat: 's', falten: 'i' },
  `{ciutat: ([@V[] | select(.data >= "${DATE}")] | min_by(.data) | .desti), falten: ([@L[] | select(.posat | not)] | length)}`);
E("Quant pesa la maleta?", { pes: 'n' }, null);

// ---------- verify
const data = { [Q.T]: tren, [Q.F]: fuel, [Q.M]: man, [Q.S]: pat, [Q.V]: vols, [Q.L]: mal };
const kept = [], log = [];
for (const e of ex) {
  if (e.filter === null) { kept.push(e); log.push(`NULL  ${e.question}`); continue; }
  const input = {}; for (const q of e.queries) input[q] = data[q];
  const r = spawnSync('jq', ['-c', e.filter], { input: JSON.stringify(input), encoding: 'utf8' });
  let ok = r.status === 0, out = r.stdout.trim();
  if (ok) {
    try {
      const o = JSON.parse(out);
      const ks = Object.keys(e.schema.properties).sort().join();
      if (typeof o !== 'object' || o === null || Array.isArray(o) || Object.keys(o).sort().join() !== ks) ok = false;
      else for (const [k, v] of Object.entries(o)) {
        const t = e.schema.properties[k].type;
        if (v === null || (t === 'integer' ? !Number.isInteger(v) : t === 'array' ? !Array.isArray(v) : typeof v !== t)) ok = false;
      }
    } catch { ok = false; }
  }
  log.push(`${ok ? 'OK  ' : 'FAIL'}  ${e.question}  =>  ${out || r.stderr.trim()}`);
  if (ok) kept.push(e);
}
fs.writeFileSync(__dirname + '/t20_verify.log', log.join('\n') + '\n');
fs.writeFileSync(__dirname + '/t20.json', JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log('kept', kept.length, 'dropped', ex.length - kept.length);
