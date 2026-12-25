const fs = require('fs');
const { execFileSync } = require('child_process');
const DATE = '2026-08-11';
const R = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

const tools = [];
const examples = [];
const ex = (q, props, queries, filter, expect) => examples.push({ q, props, queries, filter, expect });
const schema = props => {
  const p = {};
  for (const s of props) {
    const [n, t] = s.split(':');
    p[n] = t === 's' ? { type: 'string' } : t === 'n' ? { type: 'number' } : t === 'i' ? { type: 'integer' }
      : t === 'b' ? { type: 'boolean' } : t === 'a' ? { type: 'array', items: { type: 'string' } }
      : { type: 'string', description: 'AAAA-MM-DD' };
  }
  return { type: 'object', properties: p, required: props.map(s => s.split(':')[0]) };
};
const U = (q, props) => examples.push({ q, props, queries: [], filter: null, expect: null });

// ---------- 1 veins
tools.push({ name: 'Ajuda entre veïns', queries: [
  { name: 'peticions_obertes', description: 'Les peticions d\'ajuda que encara no s\'han resolt: qui les demana, què demana, el dia que les va demanar i si són urgents.',
    records: R(['qui','que_demana','data_peticio','urgent'], [
      ['Èlia','Compra al supermercat','2026-08-07',false],
      ['Àngel','Acompanyar al metge','2026-08-10',true],
      ['Núria','Regar les plantes','2026-08-09',false],
      ['Òscar','Pujar la compra al quart pis','2026-08-11',false],
      ['Èlia','Recollir medicines a la farmàcia','2026-08-10',true],
      ['Pere','Arreglar la llum del replà','2026-08-03',false],
      ['Úrsula','Passejar el gos','2026-08-06',false],
      ['Íngrid','Portar paperassa a l\'ajuntament','2026-07-28',true],
      ['Pere','Muntar un prestatge','2026-07-20',false]]) },
  { name: 'peticions_resoltes', description: 'Les peticions d\'ajuda que ja s\'han resolt: qui les va demanar, què demanava, el dia que es va resoldre i qui ho ha fet.',
    records: R(['qui','que_demana','data_resolta','qui_ho_ha_fet'], [
      ['Núria','Compra al supermercat','2026-08-08','Pau'],
      ['Àngel','Canviar una bombeta','2026-08-05','Marta'],
      ['Èlia','Passejar el gos','2026-07-30','Pau'],
      ['Òscar','Regar les plantes','2026-08-10','Úrsula'],
      ['Pere','Acompanyar al metge','2026-08-02','Marta'],
      ['Íngrid','Pujar la compra al tercer pis','2026-08-11','Pau'],
      ['Úrsula','Recollir medicines','2026-07-15','Núria'],
      ['Àngel','Muntar un moble','2026-08-09','Pau']]) }]});
const O = '.peticions_obertes', RS = '.peticions_resoltes';
const lw = (f, w) => `(${f} | ascii_downcase) == "${w}"`;
ex('Què necessita l\'Àngel?', ['demana:s'], ['peticions_obertes'], `first(${O}[] | select((.qui | ascii_downcase) == "àngel")) | {demana: .que_demana}`, {demana:'Acompanyar al metge'});
ex('Quan va demanar l\'Òscar que li pugessin la compra?', ['data:d'], ['peticions_obertes'], `first(${O}[] | select((.qui | ascii_downcase) == "òscar")) | {data: .data_peticio}`, {data:'2026-08-11'});
ex('Encara falta passejar el gos?', ['pendent:b'], ['peticions_obertes'], `{pendent: (([${O}[] | select(.que_demana | ascii_downcase | contains("gos"))] | length) > 0)}`, {pendent:true});
ex('Qui es va ocupar de regar per l\'Òscar?', ['qui:s'], ['peticions_resoltes'], `first(${RS}[] | select((.qui | ascii_downcase) == "òscar")) | {qui: .qui_ho_ha_fet}`, {qui:'Úrsula'});
ex('Quantes coses queden per fer?', ['total:i'], ['peticions_obertes'], `{total: (${O} | length)}`, {total:9});
ex('Quantes coses s\'han resolt en total?', ['total:i'], ['peticions_resoltes'], `{total: (${RS} | length)}`, {total:8});
ex('Quantes peticions són urgents?', ['total:i'], ['peticions_obertes'], `{total: ([${O}[] | select(.urgent)] | length)}`, {total:3});
ex('Quants favors ha fet en Pau?', ['total:i'], ['peticions_resoltes'], `{total: ([${RS}[] | select((.qui_ho_ha_fet | ascii_downcase) == "pau")] | length)}`, {total:4});
ex('L\'Èlia té res pendent?', ['pendent:b'], ['peticions_obertes'], `{pendent: (([${O}[] | select((.qui | ascii_downcase) == "èlia")] | length) > 0)}`, {pendent:true});
ex('Què hi ha apuntat per fer?', ['coses:a'], ['peticions_obertes'], `{coses: [${O}[] | .que_demana]}`, {coses:['Compra al supermercat','Acompanyar al metge','Regar les plantes','Pujar la compra al quart pis','Recollir medicines a la farmàcia','Arreglar la llum del replà','Passejar el gos','Portar paperassa a l\'ajuntament','Muntar un prestatge']});
ex('Qui té coses que corren pressa?', ['noms:a'], ['peticions_obertes'], `{noms: [${O}[] | select(.urgent) | .qui]}`, {noms:['Àngel','Èlia','Íngrid']});
ex('Qui ha ajudat aquesta setmana?', ['noms:a'], ['peticions_resoltes'], `{noms: [${RS}[] | select(.data_resolta >= "2026-08-10" and .data_resolta <= "2026-08-16") | .qui_ho_ha_fet]}`, {noms:['Úrsula','Pau']});
ex('Què es va resoldre la setmana passada?', ['coses:a'], ['peticions_resoltes'], `{coses: [${RS}[] | select(.data_resolta >= "2026-08-03" and .data_resolta <= "2026-08-09") | .que_demana]}`, {coses:['Compra al supermercat','Canviar una bombeta','Muntar un moble']});
ex('Què es va solucionar dissabte passat?', ['cosa:s'], ['peticions_resoltes'], `first(${RS}[] | select(.data_resolta == "2026-08-08")) | {cosa: .que_demana}`, {cosa:'Compra al supermercat'});
ex('Algú va demanar res abans-d\'ahir?', ['n_hi_ha:b'], ['peticions_obertes'], `{n_hi_ha: (([${O}[] | select(.data_peticio == "2026-08-09")] | length) > 0)}`, {n_hi_ha:true});
ex('Quantes peticions van arribar el 28 de juliol?', ['total:i'], ['peticions_obertes'], `{total: ([${O}[] | select(.data_peticio == "2026-07-28")] | length)}`, {total:1});
ex('Quina és la petició que porta més temps esperant?', ['qui:s','demana:s'], ['peticions_obertes'], `${O} | min_by(.data_peticio) | {qui: .qui, demana: .que_demana}`, {qui:'Pere',demana:'Muntar un prestatge'});
ex('Quina cosa es va resoldre l\'última?', ['cosa:s','data:d'], ['peticions_resoltes'], `[${RS}[] | select(.data_resolta <= "2026-08-11")] | max_by(.data_resolta) | {cosa: .que_demana, data: .data_resolta}`, {cosa:'Pujar la compra al tercer pis',data:'2026-08-11'});
ex('Qui va demanar ajuda més tard?', ['qui:s'], ['peticions_obertes'], `${O} | max_by(.data_peticio) | {qui: .qui}`, {qui:'Òscar'});
ex('Quantes peticions van entrar ahir?', ['total:i'], ['peticions_obertes'], `{total: ([${O}[] | select(.data_peticio == "2026-08-10")] | length)}`, {total:2});
ex('Què han demanat avui?', ['coses:a'], ['peticions_obertes'], `{coses: [${O}[] | select(.data_peticio == "2026-08-11") | .que_demana]}`, {coses:['Pujar la compra al quart pis']});
ex('Quantes peticions han arribat els últims 7 dies?', ['total:i'], ['peticions_obertes'], `{total: ([${O}[] | select(.data_peticio >= "2026-08-05" and .data_peticio <= "2026-08-11")] | length)}`, {total:6});
ex('Quantes peticions van arribar al juliol?', ['total:i'], ['peticions_obertes'], `{total: ([${O}[] | select(.data_peticio >= "2026-07-01" and .data_peticio <= "2026-07-31")] | length)}`, {total:2});
ex('Quantes coses queden i quantes corren pressa?', ['pendents:i','urgents:i'], ['peticions_obertes'], `{pendents: (${O} | length), urgents: ([${O}[] | select(.urgent)] | length)}`, {pendents:9,urgents:3});
ex('Quants favors han fet la Marta i en Pau?', ['marta:i','pau:i'], ['peticions_resoltes'], `{marta: ([${RS}[] | select((.qui_ho_ha_fet | ascii_downcase) == "marta")] | length), pau: ([${RS}[] | select((.qui_ho_ha_fet | ascii_downcase) == "pau")] | length)}`, {marta:2,pau:4});
ex('Quantes peticions hi ha entre les pendents i les fetes?', ['total:i'], ['peticions_obertes','peticions_resoltes'], `{total: ([${O}[], ${RS}[]] | length)}`, {total:17});
ex('Qui va ajudar l\'Íngrid i encara li queda res per resoldre?', ['ajuda:s','pendent:b'], ['peticions_obertes','peticions_resoltes'], `{ajuda: first(${RS}[] | select((.qui | ascii_downcase) == "íngrid") | .qui_ho_ha_fet), pendent: (([${O}[] | select((.qui | ascii_downcase) == "íngrid")] | length) > 0)}`, {ajuda:'Pau',pendent:true});
ex('Qui espera algun encàrrec de la farmàcia?', ['qui:s'], ['peticions_obertes'], `first(${O}[] | select(.que_demana | ascii_downcase | contains("farmàcia"))) | {qui: .qui}`, {qui:'Èlia'});
ex('Ja han canviat la bombeta?', ['fet:b'], ['peticions_resoltes'], `{fet: (([${RS}[] | select(.que_demana | ascii_downcase | contains("bombeta"))] | length) > 0)}`, {fet:true});
U('Quants veïns viuen a l\'escala?', ['total:i']);

// ---------- 2 obres
tools.push({ name: 'Obres de la comunitat', queries: [
  { name: 'obres_previstes', description: 'Les obres que encara no s\'han fet: quina obra és, quina empresa la farà, quan comença i quin pressupost té en euros.',
    records: R(['obra','empresa','data_inici','pressupost'], [
      ['Pintar l\'escala','Pintures Vila','2026-08-17',3200],
      ['Canviar l\'ascensor','Elevadors Ribes','2026-09-07',18500],
      ['Arreglar la terrassa','Impermeabilitzacions Ponent','2026-08-24',6400],
      ['Revisar la caldera','Calors Garrotxa','2026-08-12',450],
      ['Reparar la façana','Rehabilitacions Òdena','2026-09-14',12800],
      ['Instal·lar un videoporter','Telecom Bages','2026-08-14',1900],
      ['Netejar els baixants','Desatascs Girona','2026-08-31',780],
      ['Pintar el garatge','Pintures Vila','2026-09-01',2100],
      ['Canviar les llums del replà','Electricitat Úbeda','2026-08-13',640]]) },
  { name: 'obres_acabades', description: 'Les obres que ja s\'han acabat: quina obra era, quina empresa la va fer, el dia que va acabar i el cost final en euros.',
    records: R(['obra','empresa','data_final','cost_final'], [
      ['Reparar el pou de llum','Electricitat Úbeda','2026-07-10',1350],
      ['Canviar la porta del carrer','Fusteria Serra','2026-07-22',2900],
      ['Desinsectar el soterrani','Plagues Osona','2026-08-04',380],
      ['Arreglar la canonada','Lampisteria Ferrer','2026-08-10',520],
      ['Pintar el vestíbul','Pintures Vila','2026-08-07',1750],
      ['Revisar l\'extintor','Seguretat Pirineu','2026-07-30',160],
      ['Netejar la teulada','Teulades Vic','2026-08-08',940],
      ['Canviar el pany del terrat','Fusteria Serra','2026-07-05',210],
      ['Tapar les goteres','Impermeabilitzacions Ponent','2026-08-11',1100],
      ['Repintar la barana','Pintures Ruiz','2026-07-18',600]]) }]});
{
const P = '.obres_previstes', A = '.obres_acabades';
const has = (c) => `.obra | ascii_downcase | contains("${c}")`;
const rng = (f, a, b) => `${f} >= "${a}" and ${f} <= "${b}"`;
ex('Quan comencen a pintar l\'escala?', ['data:d'], ['obres_previstes'], `first(${P}[] | select(${has('escala')})) | {data: .data_inici}`, {data:'2026-08-17'});
ex('Quant costarà canviar l\'ascensor?', ['euros:n'], ['obres_previstes'], `first(${P}[] | select(${has('ascensor')})) | {euros: .pressupost}`, {euros:18500});
ex('Qui farà la revisió de la caldera?', ['empresa:s'], ['obres_previstes'], `first(${P}[] | select(${has('caldera')})) | {empresa: .empresa}`, {empresa:'Calors Garrotxa'});
ex('Quant va costar al final arreglar la canonada?', ['euros:n'], ['obres_acabades'], `first(${A}[] | select(${has('canonada')})) | {euros: .cost_final}`, {euros:520});
ex('Quantes obres tenim al calendari?', ['total:i'], ['obres_previstes'], `{total: (${P} | length)}`, {total:9});
ex('Quantes feines s\'han enllestit?', ['total:i'], ['obres_acabades'], `{total: (${A} | length)}`, {total:10});
ex('Quantes obres té previstes la pintura Vila?', ['total:i'], ['obres_previstes'], `{total: ([${P}[] | select((.empresa | ascii_downcase) == "pintures vila")] | length)}`, {total:2});
ex('Quant ens hem gastat en obres ja fetes?', ['euros:n'], ['obres_acabades'], `{euros: (([${A}[] | .cost_final] | add) // 0)}`, {euros:9910});
ex('Quant sumen les obres que vindran?', ['euros:n'], ['obres_previstes'], `{euros: (([${P}[] | .pressupost] | add) // 0)}`, {euros:46770});
ex('Quant va costar de mitjana cada obra acabada?', ['mitjana:n'], ['obres_acabades'], `{mitjana: ([${A}[] | .cost_final] | add / length)}`, {mitjana:991});
ex('Quines obres va fer la fusteria Serra?', ['obres:a'], ['obres_acabades'], `{obres: [${A}[] | select((.empresa | ascii_downcase) == "fusteria serra") | .obra]}`, {obres:['Canviar la porta del carrer','Canviar el pany del terrat']});
ex('Quines obres comencen aquesta setmana?', ['obres:a'], ['obres_previstes'], `{obres: [${P}[] | select(${rng('.data_inici','2026-08-10','2026-08-16')}) | .obra]}`, {obres:['Revisar la caldera','Instal·lar un videoporter','Canviar les llums del replà']});
ex('Què s\'ha acabat la setmana passada?', ['obres:a'], ['obres_acabades'], `{obres: [${A}[] | select(${rng('.data_final','2026-08-03','2026-08-09')}) | .obra]}`, {obres:['Desinsectar el soterrani','Pintar el vestíbul','Netejar la teulada']});
ex('Quantes obres s\'han acabat aquest mes?', ['total:i'], ['obres_acabades'], `{total: ([${A}[] | select(${rng('.data_final','2026-08-01','2026-08-31')})] | length)}`, {total:5});
ex('Quina obra comença divendres que ve?', ['obra:s'], ['obres_previstes'], `first(${P}[] | select(.data_inici == "2026-08-14")) | {obra: .obra}`, {obra:'Instal·lar un videoporter'});
ex('Quina empresa vindrà d\'aquí a tres dies?', ['empresa:s'], ['obres_previstes'], `first(${P}[] | select(.data_inici == "2026-08-14")) | {empresa: .empresa}`, {empresa:'Telecom Bages'});
ex('Encara falta pintar el garatge?', ['falta:b'], ['obres_previstes'], `{falta: (([${P}[] | select(${has('garatge')})] | length) > 0)}`, {falta:true});
ex('Quina és la propera obra a començar?', ['obra:s','data:d'], ['obres_previstes'], `[${P}[] | select(.data_inici >= "2026-08-11")] | min_by(.data_inici) | {obra: .obra, data: .data_inici}`, {obra:'Revisar la caldera',data:'2026-08-12'});
ex('Quina va ser l\'última obra que es va acabar?', ['obra:s'], ['obres_acabades'], `[${A}[] | select(.data_final <= "2026-08-11")] | max_by(.data_final) | {obra: .obra}`, {obra:'Tapar les goteres'});
ex('Quina és l\'obra més cara que queda?', ['obra:s','euros:n'], ['obres_previstes'], `${P} | max_by(.pressupost) | {obra: .obra, euros: .pressupost}`, {obra:'Canviar l\'ascensor',euros:18500});
ex('Quina de les acabades va sortir més barata?', ['obra:s','euros:n'], ['obres_acabades'], `${A} | min_by(.cost_final) | {obra: .obra, euros: .cost_final}`, {obra:'Revisar l\'extintor',euros:160});
ex('Quines obres començaran a finals de mes?', ['obres:a'], ['obres_previstes'], `{obres: [${P}[] | select(${rng('.data_inici','2026-08-25','2026-08-31')}) | .obra]}`, {obres:['Netejar els baixants']});
ex('Què hi ha previst al setembre?', ['obres:a'], ['obres_previstes'], `{obres: [${P}[] | select(${rng('.data_inici','2026-09-01','2026-09-30')}) | .obra]}`, {obres:['Canviar l\'ascensor','Reparar la façana','Pintar el garatge']});
ex('Què es va acabar el 22 de juliol?', ['obra:s'], ['obres_acabades'], `first(${A}[] | select(.data_final == "2026-07-22")) | {obra: .obra}`, {obra:'Canviar la porta del carrer'});
ex('Quantes obres s\'han acabat els últims 7 dies?', ['total:i'], ['obres_acabades'], `{total: ([${A}[] | select(${rng('.data_final','2026-08-05','2026-08-11')})] | length)}`, {total:4});
ex('Quantes obres queden i quant costaran entre totes?', ['total:i','euros:n'], ['obres_previstes'], `{total: (${P} | length), euros: (([${P}[] | .pressupost] | add) // 0)}`, {total:9,euros:46770});
ex('Ja han tapat les goteres?', ['fet:b'], ['obres_acabades'], `{fet: (([${A}[] | select(${has('goteres')})] | length) > 0)}`, {fet:true});
ex('Quantes obres hi ha en total, entre fetes i per fer?', ['total:i'], ['obres_previstes','obres_acabades'], `{total: ([${P}[], ${A}[]] | length)}`, {total:19});
ex('Quantes obres ha fet i en farà Pintures Vila?', ['fetes:i','previstes:i'], ['obres_previstes','obres_acabades'], `{fetes: ([${A}[] | select((.empresa | ascii_downcase) == "pintures vila")] | length), previstes: ([${P}[] | select((.empresa | ascii_downcase) == "pintures vila")] | length)}`, {fetes:1,previstes:2});
U('Quins veïns han pagat la derrama?', ['noms:a']);
}

// ---------- 3 reunions
tools.push({ name: 'Reunions de veïns', queries: [
  { name: 'reunions_convocades', description: 'Les reunions que encara s\'han de fer: de què tracten, quin dia, a quina hora i a quin lloc.',
    records: R(['tema','data','hora','lloc'], [
      ['Pressupost de l\'any','2026-08-13','19:00','Sala d\'actes'],
      ['Normes de la piscina','2026-08-18','20:30','Local social'],
      ['Festa major','2026-08-25','19:30','Sala d\'actes'],
      ['Eleccions de president','2026-09-08','18:00','Local social'],
      ['Obres de la façana','2026-08-12','21:00','Sala d\'actes'],
      ['Ús de l\'ascensor','2026-09-15','19:00','Casal de barri'],
      ['Neteja de l\'escala','2026-08-16','11:00','Hall de l\'edifici'],
      ['Horari del pàrquing','2026-08-30','12:00','Local social'],
      ['Contractes de neteja','2026-09-10','20:00','Casal de barri']]) },
  { name: 'actes', description: 'Les actes de les reunions que ja s\'han fet: tema, dia, què es va acordar, quanta gent va assistir-hi i qui va escriure l\'acta.',
    records: R(['tema','data','acord','assistents','qui_ha_escrit'], [
      ['Pressupost del trimestre','2026-07-08','Apujar la quota 5 euros',24,'Àngel'],
      ['Gestió de les escombraries','2026-07-15','Posar contenidors nous',18,'Núria'],
      ['Reparació del terrat','2026-07-22','Demanar tres pressupostos',21,'Òscar'],
      ['Festa del barri','2026-07-29','Fer sopar al carrer',30,'Èlia'],
      ['Soroll a la nit','2026-08-05','Silenci a partir de les onze',16,'Àngel'],
      ['Neteja del soterrani','2026-08-07','Contractar una empresa',14,'Úrsula'],
      ['Jardí comú','2026-08-10','Plantar tres arbres',12,'Núria'],
      ['Aparcament de bicicletes','2026-07-03','Comprar uns suports',20,'Pere']]) }]});
{
const C = '.reunions_convocades', M = '.actes';
const has = c => `.tema | ascii_downcase | contains("${c}")`;
const rng = (f, a, b) => `${f} >= "${a}" and ${f} <= "${b}"`;
ex('A quina hora és la reunió del pressupost?', ['hora:s'], ['reunions_convocades'], `first(${C}[] | select(${has('pressupost')})) | {hora: .hora}`, {hora:'19:00'});
ex('On es farà la reunió per triar president?', ['lloc:s'], ['reunions_convocades'], `first(${C}[] | select(${has('eleccions')})) | {lloc: .lloc}`, {lloc:'Local social'});
ex('Quan es parla de la festa major?', ['data:d'], ['reunions_convocades'], `first(${C}[] | select(${has('festa major')})) | {data: .data}`, {data:'2026-08-25'});
ex('Què es va acordar amb el soroll?', ['acord:s'], ['actes'], `first(${M}[] | select(${has('soroll')})) | {acord: .acord}`, {acord:'Silenci a partir de les onze'});
ex('Quanta gent va venir a la de les escombraries?', ['assistents:i'], ['actes'], `first(${M}[] | select(${has('escombraries')})) | {assistents: .assistents}`, {assistents:18});
ex('Qui va escriure l\'acta del jardí?', ['qui:s'], ['actes'], `first(${M}[] | select(${has('jardí')})) | {qui: .qui_ha_escrit}`, {qui:'Núria'});
ex('Quantes reunions hi ha convocades?', ['total:i'], ['reunions_convocades'], `{total: (${C} | length)}`, {total:9});
ex('Quantes actes tenim?', ['total:i'], ['actes'], `{total: (${M} | length)}`, {total:8});
ex('Quantes reunions es faran al local social?', ['total:i'], ['reunions_convocades'], `{total: ([${C}[] | select((.lloc | ascii_downcase) == "local social")] | length)}`, {total:3});
ex('Quantes actes ha escrit la Núria?', ['total:i'], ['actes'], `{total: ([${M}[] | select((.qui_ha_escrit | ascii_downcase) == "núria")] | length)}`, {total:2});
ex('Quanta gent ha anat a reunions en total?', ['persones:i'], ['actes'], `{persones: (([${M}[] | .assistents] | add) // 0)}`, {persones:155});
ex('Quanta gent ve de mitjana a una reunió?', ['mitjana:n'], ['actes'], `{mitjana: ([${M}[] | .assistents] | add / length)}`, {mitjana:19.375});
ex('Quines reunions tenim aquesta setmana?', ['temes:a'], ['reunions_convocades'], `{temes: [${C}[] | select(${rng('.data','2026-08-10','2026-08-16')}) | .tema]}`, {temes:['Pressupost de l\'any','Obres de la façana','Neteja de l\'escala']});
ex('Què hi ha la setmana que ve?', ['temes:a'], ['reunions_convocades'], `{temes: [${C}[] | select(${rng('.data','2026-08-17','2026-08-23')}) | .tema]}`, {temes:['Normes de la piscina']});
ex('Hi ha alguna reunió demà?', ['n_hi_ha:b'], ['reunions_convocades'], `{n_hi_ha: (([${C}[] | select(.data == "2026-08-12")] | length) > 0)}`, {n_hi_ha:true});
ex('A quina hora és la de diumenge que ve?', ['hora:s'], ['reunions_convocades'], `first(${C}[] | select(.data == "2026-08-16")) | {hora: .hora}`, {hora:'11:00'});
ex('Quina és la propera reunió?', ['tema:s','data:d'], ['reunions_convocades'], `[${C}[] | select(.data >= "2026-08-11")] | min_by(.data) | {tema: .tema, data: .data}`, {tema:'Obres de la façana',data:'2026-08-12'});
ex('De què va l\'última reunió que ja té acta?', ['tema:s','data:d'], ['actes'], `[${M}[] | select(.data <= "2026-08-11")] | max_by(.data) | {tema: .tema, data: .data}`, {tema:'Jardí comú',data:'2026-08-10'});
ex('En quina reunió hi va haver menys gent?', ['tema:s','assistents:i'], ['actes'], `${M} | min_by(.assistents) | {tema: .tema, assistents: .assistents}`, {tema:'Jardí comú',assistents:12});
ex('Quantes reunions hi ha a finals de mes?', ['total:i'], ['reunions_convocades'], `{total: ([${C}[] | select(${rng('.data','2026-08-25','2026-08-31')})] | length)}`, {total:2});
ex('Quines reunions hi ha al setembre?', ['temes:a'], ['reunions_convocades'], `{temes: [${C}[] | select(${rng('.data','2026-09-01','2026-09-30')}) | .tema]}`, {temes:['Eleccions de president','Ús de l\'ascensor','Contractes de neteja']});
ex('De què es va parlar el 29 de juliol?', ['tema:s'], ['actes'], `first(${M}[] | select(.data == "2026-07-29")) | {tema: .tema}`, {tema:'Festa del barri'});
ex('Què es va decidir divendres passat?', ['acord:s'], ['actes'], `first(${M}[] | select(.data == "2026-08-07")) | {acord: .acord}`, {acord:'Contractar una empresa'});
ex('Quantes reunions s\'han fet els últims 7 dies?', ['total:i'], ['actes'], `{total: ([${M}[] | select(${rng('.data','2026-08-05','2026-08-11')})] | length)}`, {total:3});
ex('Quantes actes són de la setmana passada?', ['total:i'], ['actes'], `{total: ([${M}[] | select(${rng('.data','2026-08-03','2026-08-09')})] | length)}`, {total:2});
ex('Quantes reunions vam fer al juliol?', ['total:i'], ['actes'], `{total: ([${M}[] | select(${rng('.data','2026-07-01','2026-07-31')})] | length)}`, {total:5});
ex('Quantes reunions queden per fer i quantes ja tenen acta?', ['convocades:i','actes:i'], ['reunions_convocades','actes'], `{convocades: (${C} | length), actes: (${M} | length)}`, {convocades:9,actes:8});
ex('A quina hora és la propera reunió i què es va acordar a l\'última?', ['hora:s','acord:s'], ['reunions_convocades','actes'], `{hora: ([${C}[] | select(.data >= "2026-08-11")] | min_by(.data) | .hora), acord: ([${M}[] | select(.data <= "2026-08-11")] | max_by(.data) | .acord)}`, {hora:'21:00',acord:'Plantar tres arbres'});
ex('Ja s\'ha parlat de les escombraries?', ['fet:b'], ['actes'], `{fet: (([${M}[] | select(${has('escombraries')})] | length) > 0)}`, {fet:true});
U('Qui és el president de la comunitat?', ['qui:s']);
}

// ---------- 4 espais
tools.push({ name: 'Espais compartits', queries: [
  { name: 'reserves_properes', description: 'Les reserves d\'espais comuns que encara no han arribat: quin espai, qui el reserva, quin dia i en quina franja del dia.',
    records: R(['espai','qui','data','franja'], [
      ['Sala de festes','Íngrid','2026-08-15','vespre'],
      ['Pista de pàdel','Pau','2026-08-12','matí'],
      ['Barbacoa','Òscar','2026-08-16','migdia'],
      ['Sala de festes','Marta','2026-08-29','tarda'],
      ['Piscina','Èlia','2026-08-13','tarda'],
      ['Pista de pàdel','Àngel','2026-08-19','vespre'],
      ['Barbacoa','Núria','2026-09-05','migdia'],
      ['Sala de reunions','Úrsula','2026-08-14','matí'],
      ['Pista de pàdel','Pau','2026-08-21','tarda'],
      ['Sala de festes','Pere','2026-09-12','vespre']]) },
  { name: 'usos_passats', description: 'Les vegades que ja s\'ha fet servir un espai comú: quin espai, qui el va fer servir, quin dia i quantes hores.',
    records: R(['espai','qui','data','hores'], [
      ['Pista de pàdel','Àngel','2026-08-09',2],
      ['Sala de festes','Núria','2026-07-25',5],
      ['Barbacoa','Pau','2026-08-08',3],
      ['Piscina','Òscar','2026-08-10',4],
      ['Sala de reunions','Èlia','2026-07-14',2],
      ['Pista de pàdel','Íngrid','2026-08-02',1],
      ['Barbacoa','Marta','2026-07-19',4],
      ['Sala de festes','Pau','2026-08-01',6],
      ['Piscina','Pere','2026-08-11',3],
      ['Pista de pàdel','Pau','2026-07-31',2],
      ['Sala de reunions','Úrsula','2026-08-06',3]]) }]});
{
const B = '.reserves_properes', Us = '.usos_passats';
const sp = (c) => `(.espai | ascii_downcase | contains("${c}"))`;
const rng = (f, a, b) => `${f} >= "${a}" and ${f} <= "${b}"`;
ex('Qui fa la barbacoa diumenge?', ['qui:s'], ['reserves_properes'], `first(${B}[] | select(${sp('barbacoa')} and .data == "2026-08-16")) | {qui: .qui}`, {qui:'Òscar'});
ex('Quan ha reservat la piscina l\'Èlia?', ['data:d'], ['reserves_properes'], `first(${B}[] | select((.qui | ascii_downcase) == "èlia")) | {data: .data}`, {data:'2026-08-13'});
ex('A quin moment del dia té la pista l\'Àngel?', ['franja:s'], ['reserves_properes'], `first(${B}[] | select((.qui | ascii_downcase) == "àngel")) | {franja: .franja}`, {franja:'vespre'});
ex('Quantes hores va estar la Núria a la sala de festes?', ['hores:n'], ['usos_passats'], `first(${Us}[] | select((.qui | ascii_downcase) == "núria")) | {hores: .hores}`, {hores:5});
ex('Quantes reserves hi ha en total?', ['total:i'], ['reserves_properes'], `{total: (${B} | length)}`, {total:10});
ex('Quants cops s\'han fet servir els espais?', ['total:i'], ['usos_passats'], `{total: (${Us} | length)}`, {total:11});
ex('Quantes vegades ha reservat la pista en Pau?', ['total:i'], ['reserves_properes'], `{total: ([${B}[] | select((.qui | ascii_downcase) == "pau" and ${sp('pàdel')})] | length)}`, {total:2});
ex('Quantes hores ha fet servir els espais en Pau?', ['hores:n'], ['usos_passats'], `{hores: (([${Us}[] | select((.qui | ascii_downcase) == "pau") | .hores] | add) // 0)}`, {hores:11});
ex('Quantes hores sumen tots els usos?', ['hores:n'], ['usos_passats'], `{hores: (([${Us}[] | .hores] | add) // 0)}`, {hores:35});
ex('Quantes hores dura de mitjana la barbacoa?', ['mitjana:n'], ['usos_passats'], `{mitjana: ([${Us}[] | select(${sp('barbacoa')}) | .hores] | add / length)}`, {mitjana:3.5});
ex('Qui ha estat a la piscina?', ['noms:a'], ['usos_passats'], `{noms: [${Us}[] | select(${sp('piscina')}) | .qui]}`, {noms:['Òscar','Pere']});
ex('Què hi ha reservat aquesta setmana?', ['espais:a'], ['reserves_properes'], `{espais: [${B}[] | select(${rng('.data','2026-08-10','2026-08-16')}) | .espai]}`, {espais:['Sala de festes','Pista de pàdel','Barbacoa','Piscina','Sala de reunions']});
ex('Quantes reserves hi ha la setmana que ve?', ['total:i'], ['reserves_properes'], `{total: ([${B}[] | select(${rng('.data','2026-08-17','2026-08-23')})] | length)}`, {total:2});
ex('Què es va fer servir dissabte passat i qui ho va fer?', ['espai:s','qui:s'], ['usos_passats'], `first(${Us}[] | select(.data == "2026-08-08")) | {espai: .espai, qui: .qui}`, {espai:'Barbacoa',qui:'Pau'});
ex('Hi ha res reservat per demà?', ['n_hi_ha:b'], ['reserves_properes'], `{n_hi_ha: (([${B}[] | select(.data == "2026-08-12")] | length) > 0)}`, {n_hi_ha:true});
ex('Qui va a la sala de reunions divendres que ve?', ['qui:s'], ['reserves_properes'], `first(${B}[] | select(.data == "2026-08-14")) | {qui: .qui}`, {qui:'Úrsula'});
ex('Quina és la propera reserva?', ['espai:s','qui:s'], ['reserves_properes'], `[${B}[] | select(.data >= "2026-08-11")] | min_by(.data) | {espai: .espai, qui: .qui}`, {espai:'Pista de pàdel',qui:'Pau'});
ex('Qui va ser l\'últim a fer servir un espai?', ['qui:s','espai:s'], ['usos_passats'], `[${Us}[] | select(.data <= "2026-08-11")] | max_by(.data) | {qui: .qui, espai: .espai}`, {qui:'Pere',espai:'Piscina'});
ex('Quin va ser l\'ús més llarg?', ['espai:s','hores:n'], ['usos_passats'], `${Us} | max_by(.hores) | {espai: .espai, hores: .hores}`, {espai:'Sala de festes',hores:6});
ex('Qui té reserva a finals de mes?', ['noms:a'], ['reserves_properes'], `{noms: [${B}[] | select(${rng('.data','2026-08-25','2026-08-31')}) | .qui]}`, {noms:['Marta']});
ex('Què hi ha reservat al setembre?', ['espais:a'], ['reserves_properes'], `{espais: [${B}[] | select(${rng('.data','2026-09-01','2026-09-30')}) | .espai]}`, {espais:['Barbacoa','Sala de festes']});
ex('Quantes vegades es va fer servir la pista la setmana passada?', ['total:i'], ['usos_passats'], `{total: ([${Us}[] | select(${rng('.data','2026-08-03','2026-08-09')} and ${sp('pàdel')})] | length)}`, {total:1});
ex('Quants usos hi ha hagut els últims 7 dies?', ['total:i'], ['usos_passats'], `{total: ([${Us}[] | select(${rng('.data','2026-08-05','2026-08-11')})] | length)}`, {total:5});
ex('Quant va durar l\'ús del 31 de juliol?', ['hores:n'], ['usos_passats'], `first(${Us}[] | select(.data == "2026-07-31")) | {hores: .hores}`, {hores:2});
ex('Quantes hores s\'han fet servir els espais aquest mes?', ['hores:n'], ['usos_passats'], `{hores: (([${Us}[] | select(${rng('.data','2026-08-01','2026-08-31')}) | .hores] | add) // 0)}`, {hores:22});
ex('Quantes reserves té l\'Èlia i quantes hores va fer servir abans?', ['reserves:i','hores:n'], ['reserves_properes','usos_passats'], `{reserves: ([${B}[] | select((.qui | ascii_downcase) == "èlia")] | length), hores: (([${Us}[] | select((.qui | ascii_downcase) == "èlia") | .hores] | add) // 0)}`, {reserves:1,hores:2});
ex('Quan és la propera barbacoa reservada i de qui?', ['data:d','qui:s'], ['reserves_properes'], `[${B}[] | select(${sp('barbacoa')} and .data >= "2026-08-11")] | min_by(.data) | {data: .data, qui: .qui}`, {data:'2026-08-16',qui:'Òscar'});
ex('Ja s\'ha fet servir la sala de reunions aquest mes?', ['fet:b'], ['usos_passats'], `{fet: (([${Us}[] | select(${sp('sala de reunions')} and ${rng('.data','2026-08-01','2026-08-31')})] | length) > 0)}`, {fet:true});
ex('Algú té la pista divendres que ve?', ['reservat:b'], ['reserves_properes'], `{reservat: (([${B}[] | select(${sp('pàdel')} and .data == "2026-08-14")] | length) > 0)}`, {reservat:false});
U('Quant costa llogar la sala de festes?', ['euros:n']);
}

// ---------- 5 reparacions
tools.push({ name: 'Reparacions de l\'edifici', queries: [
  { name: 'averies_reportades', description: 'Les avaries que s\'han avisat i encara no estan arreglades: què és, on és, el dia de l\'avís i qui ha avisat.',
    records: R(['que','lloc','data_avis','qui_ho_ha_avisat'], [
      ['Llum fosa','Escala','2026-08-09','Pere'],
      ['Porta encallada','Garatge','2026-08-04','Núria'],
      ['Fuita d\'aigua','Terrat','2026-08-10','Òscar'],
      ['Timbre trencat','Entrada','2026-07-27','Èlia'],
      ['Ascensor parat','Escala','2026-08-11','Àngel'],
      ['Baranes soltes','Terrat','2026-07-16','Pere'],
      ['Finestra que no tanca','Sala comuna','2026-08-06','Úrsula'],
      ['Vidre trencat','Entrada','2026-07-31','Íngrid'],
      ['Llum fosa','Garatge','2026-08-08','Núria'],
      ['Gotera','Garatge','2026-08-02','Pere']]) },
  { name: 'averies_arreglades', description: 'Les avaries que ja s\'han arreglat: què era, on era, el dia que es va arreglar i el cost en euros.',
    records: R(['que','lloc','data_arreglat','cost'], [
      ['Cadena del lavabo','Sala comuna','2026-08-10',25],
      ['Pany espatllat','Entrada','2026-08-06',80],
      ['Llum fosa','Terrat','2026-07-29',12],
      ['Reixa de l\'aigua','Garatge','2026-08-01',45],
      ['Interruptor trencat','Escala','2026-08-09',30],
      ['Porta encallada','Entrada','2026-07-12',60],
      ['Ascensor parat','Escala','2026-07-20',210],
      ['Fuita d\'aigua','Garatge','2026-08-11',150],
      ['Persiana trencada','Sala comuna','2026-07-24',95]]) }]});
{
const G = '.averies_reportades', F = '.averies_arreglades';
const has = c => `.que | ascii_downcase | contains("${c}")`;
const rng = (f, a, b) => `${f} >= "${a}" and ${f} <= "${b}"`;
ex('Qui va avisar que l\'ascensor estava parat?', ['qui:s'], ['averies_reportades'], `first(${G}[] | select(${has('ascensor')})) | {qui: .qui_ho_ha_avisat}`, {qui:'Àngel'});
ex('On hi ha una fuita d\'aigua?', ['lloc:s'], ['averies_reportades'], `first(${G}[] | select(${has('fuita')})) | {lloc: .lloc}`, {lloc:'Terrat'});
ex('Quan es va avisar de la porta encallada?', ['data:d'], ['averies_reportades'], `first(${G}[] | select(${has('porta')})) | {data: .data_avis}`, {data:'2026-08-04'});
ex('Quant va costar arreglar el pany?', ['euros:n'], ['averies_arreglades'], `first(${F}[] | select(${has('pany')})) | {euros: .cost}`, {euros:80});
ex('Quantes avaries queden per arreglar?', ['total:i'], ['averies_reportades'], `{total: (${G} | length)}`, {total:10});
ex('Quantes coses s\'han arreglat ja?', ['total:i'], ['averies_arreglades'], `{total: (${F} | length)}`, {total:9});
ex('Quantes avaries hi ha al terrat?', ['total:i'], ['averies_reportades'], `{total: ([${G}[] | select((.lloc | ascii_downcase) == "terrat")] | length)}`, {total:2});
ex('Quantes llums fosses s\'han avisat?', ['total:i'], ['averies_reportades'], `{total: ([${G}[] | select(${has('llum')})] | length)}`, {total:2});
ex('Quant s\'ha gastat en reparacions?', ['euros:n'], ['averies_arreglades'], `{euros: (([${F}[] | .cost] | add) // 0)}`, {euros:707});
ex('Quant hem pagat en arreglaments de l\'escala?', ['euros:n'], ['averies_arreglades'], `{euros: (([${F}[] | select((.lloc | ascii_downcase) == "escala") | .cost] | add) // 0)}`, {euros:240});
ex('Quant costa de mitjana arreglar una cosa de l\'escala?', ['mitjana:n'], ['averies_arreglades'], `{mitjana: ([${F}[] | select((.lloc | ascii_downcase) == "escala") | .cost] | add / length)}`, {mitjana:120});
ex('Què han avisat en Pere?', ['coses:a'], ['averies_reportades'], `{coses: [${G}[] | select((.qui_ho_ha_avisat | ascii_downcase) == "pere") | .que]}`, {coses:['Llum fosa','Baranes soltes','Gotera']});
ex('Què s\'ha avisat aquesta setmana?', ['coses:a'], ['averies_reportades'], `{coses: [${G}[] | select(${rng('.data_avis','2026-08-10','2026-08-16')}) | .que]}`, {coses:['Fuita d\'aigua','Ascensor parat']});
ex('Què es va arreglar la setmana passada?', ['coses:a'], ['averies_arreglades'], `{coses: [${F}[] | select(${rng('.data_arreglat','2026-08-03','2026-08-09')}) | .que]}`, {coses:['Pany espatllat','Interruptor trencat']});
ex('Algú ha avisat de res ahir?', ['n_hi_ha:b'], ['averies_reportades'], `{n_hi_ha: (([${G}[] | select(.data_avis == "2026-08-10")] | length) > 0)}`, {n_hi_ha:true});
ex('Què van arreglar abans-d\'ahir?', ['que:s'], ['averies_arreglades'], `first(${F}[] | select(.data_arreglat == "2026-08-09")) | {que: .que}`, {que:'Interruptor trencat'});
ex('Quina avaria fa més dies que espera?', ['que:s','lloc:s'], ['averies_reportades'], `${G} | min_by(.data_avis) | {que: .que, lloc: .lloc}`, {que:'Baranes soltes',lloc:'Terrat'});
ex('Quina cosa es va arreglar l\'última?', ['que:s','lloc:s'], ['averies_arreglades'], `[${F}[] | select(.data_arreglat <= "2026-08-11")] | max_by(.data_arreglat) | {que: .que, lloc: .lloc}`, {que:'Fuita d\'aigua',lloc:'Garatge'});
ex('Quina va ser la reparació més cara?', ['que:s','euros:n'], ['averies_arreglades'], `${F} | max_by(.cost) | {que: .que, euros: .cost}`, {que:'Ascensor parat',euros:210});
ex('Quantes avaries han avisat els últims 7 dies?', ['total:i'], ['averies_reportades'], `{total: ([${G}[] | select(${rng('.data_avis','2026-08-05','2026-08-11')})] | length)}`, {total:5});
ex('Quantes avaries es van avisar al juliol?', ['total:i'], ['averies_reportades'], `{total: ([${G}[] | select(${rng('.data_avis','2026-07-01','2026-07-31')})] | length)}`, {total:3});
ex('Quantes coses es van arreglar al juliol?', ['total:i'], ['averies_arreglades'], `{total: ([${F}[] | select(${rng('.data_arreglat','2026-07-01','2026-07-31')})] | length)}`, {total:4});
ex('Encara falta arreglar el vidre?', ['falta:b'], ['averies_reportades'], `{falta: (([${G}[] | select(${has('vidre')})] | length) > 0)}`, {falta:true});
ex('Qui va avisar de la finestra?', ['qui:s'], ['averies_reportades'], `first(${G}[] | select(${has('finestra')})) | {qui: .qui_ho_ha_avisat}`, {qui:'Úrsula'});
ex('Ja han arreglat el pany?', ['fet:b'], ['averies_arreglades'], `{fet: (([${F}[] | select(${has('pany')})] | length) > 0)}`, {fet:true});
ex('Quant va costar el que es va arreglar ahir?', ['euros:n'], ['averies_arreglades'], `{euros: (([${F}[] | select(.data_arreglat == "2026-08-10") | .cost] | add) // 0)}`, {euros:25});
ex('Quantes avaries queden i quantes són al garatge?', ['total:i','garatge:i'], ['averies_reportades'], `{total: (${G} | length), garatge: ([${G}[] | select((.lloc | ascii_downcase) == "garatge")] | length)}`, {total:10,garatge:3});
ex('Quant va costar l\'última reparació i qui ha avisat de l\'avaria més recent?', ['euros:n','qui:s'], ['averies_reportades','averies_arreglades'], `{euros: ([${F}[] | select(.data_arreglat <= "2026-08-11")] | max_by(.data_arreglat) | .cost), qui: ([${G}[] | select(.data_avis <= "2026-08-11")] | max_by(.data_avis) | .qui_ho_ha_avisat)}`, {euros:150,qui:'Àngel'});
ex('Què hi ha trencat?', ['coses:a'], ['averies_reportades'], `{coses: [${G}[] | .que]}`, {coses:['Llum fosa','Porta encallada','Fuita d\'aigua','Timbre trencat','Ascensor parat','Baranes soltes','Finestra que no tanca','Vidre trencat','Llum fosa','Gotera']});
U('Quin lampista és el millor?', ['nom:s']);
}

// ---------- 6 fons
tools.push({ name: 'Fons de la comunitat', queries: [
  { name: 'ingressos', description: 'Els diners que han entrat al fons: concepte, qui els ha posat, el dia i els euros.',
    records: R(['concepte','qui','data','euros'], [
      ['Quota d\'agost','Pau','2026-08-03',40],
      ['Quota d\'agost','Èlia','2026-08-04',40],
      ['Venda de roses','Marta','2026-07-23',120],
      ['Donació','Àngel','2026-08-10',200],
      ['Quota de juliol','Núria','2026-07-06',40],
      ['Quota d\'agost','Òscar','2026-08-08',40],
      ['Sorteig de la festa','Úrsula','2026-07-30',85],
      ['Quota de juliol','Pere','2026-07-08',40],
      ['Quota d\'agost','Íngrid','2026-08-11',40]]) },
  { name: 'despeses', description: 'Els diners que han sortit del fons: concepte, qui ho ha pagat, el dia i els euros.',
    records: R(['concepte','qui_ho_ha_pagat','data','euros'], [
      ['Material de neteja','Núria','2026-08-05',36],
      ['Bombetes','Pau','2026-07-28',18],
      ['Pintura','Àngel','2026-08-09',150],
      ['Flors per a la festa','Marta','2026-07-25',60],
      ['Llum del local','Èlia','2026-08-01',72],
      ['Taules i cadires','Òscar','2026-07-14',210],
      ['Aigua del local','Núria','2026-08-10',45],
      ['Material de neteja','Pau','2026-07-09',28],
      ['Decoració','Úrsula','2026-08-07',55],
      ['Impressió de cartells','Pere','2026-08-11',15]]) }]});
{
const I = '.ingressos', D = '.despeses';
const has = c => `.concepte | ascii_downcase | contains("${c}")`;
const rng = (f, a, b) => `${f} >= "${a}" and ${f} <= "${b}"`;
const sumI = c => `(([${I}[] ${c} | .euros] | add) // 0)`;
const sumD = c => `(([${D}[] ${c} | .euros] | add) // 0)`;
ex('Quant va posar l\'Àngel?', ['euros:n'], ['ingressos'], `first(${I}[] | select((.qui | ascii_downcase) == "àngel")) | {euros: .euros}`, {euros:200});
ex('Quan va pagar la quota l\'Òscar?', ['data:d'], ['ingressos'], `first(${I}[] | select((.qui | ascii_downcase) == "òscar")) | {data: .data}`, {data:'2026-08-08'});
ex('Què va pagar la Núria ahir?', ['concepte:s'], ['despeses'], `first(${D}[] | select((.qui_ho_ha_pagat | ascii_downcase) == "núria" and .data == "2026-08-10")) | {concepte: .concepte}`, {concepte:'Aigua del local'});
ex('Quant va costar la pintura?', ['euros:n'], ['despeses'], `first(${D}[] | select(${has('pintura')})) | {euros: .euros}`, {euros:150});
ex('Quants ingressos hi ha apuntats?', ['total:i'], ['ingressos'], `{total: (${I} | length)}`, {total:9});
ex('Quantes despeses tenim?', ['total:i'], ['despeses'], `{total: (${D} | length)}`, {total:10});
ex('Quants han pagat la quota d\'agost?', ['total:i'], ['ingressos'], `{total: ([${I}[] | select(${has('quota d\'agost')})] | length)}`, {total:4});
ex('Quantes quotes de juliol s\'han cobrat?', ['total:i'], ['ingressos'], `{total: ([${I}[] | select(${has('quota de juliol')})] | length)}`, {total:2});
ex('Quant hem ingressat en total?', ['euros:n'], ['ingressos'], `{euros: ${sumI('')}}`, {euros:645});
ex('Quant portem gastat?', ['euros:n'], ['despeses'], `{euros: ${sumD('')}}`, {euros:689});
ex('Quant hem gastat en material de neteja?', ['euros:n'], ['despeses'], `{euros: ${sumD(`| select(${has('neteja')})`)}}`, {euros:64});
ex('Quants diners ha avançat en Pau?', ['euros:n'], ['despeses'], `{euros: ${sumD('| select((.qui_ho_ha_pagat | ascii_downcase) == "pau")')}}`, {euros:46});
ex('Quant hem recaptat amb les quotes?', ['euros:n'], ['ingressos'], `{euros: ${sumI(`| select(${has('quota')})`)}}`, {euros:240});
ex('Quant ens costa de mitjana el local?', ['mitjana:n'], ['despeses'], `{mitjana: ([${D}[] | select(${has('local')}) | .euros] | add / length)}`, {mitjana:58.5});
ex('Quines despeses hi ha hagut aquesta setmana?', ['conceptes:a'], ['despeses'], `{conceptes: [${D}[] | select(${rng('.data','2026-08-10','2026-08-16')}) | .concepte]}`, {conceptes:['Aigua del local','Impressió de cartells']});
ex('Qui va posar diners la setmana passada?', ['noms:a'], ['ingressos'], `{noms: [${I}[] | select(${rng('.data','2026-08-03','2026-08-09')}) | .qui]}`, {noms:['Pau','Èlia','Òscar']});
ex('Quant s\'ha cobrat dissabte passat?', ['euros:n'], ['ingressos'], `{euros: ${sumI('| select(.data == "2026-08-08")')}}`, {euros:40});
ex('S\'ha gastat res avui?', ['n_hi_ha:b'], ['despeses'], `{n_hi_ha: (([${D}[] | select(.data == "2026-08-11")] | length) > 0)}`, {n_hi_ha:true});
ex('Quin va ser l\'ingrés més gran?', ['concepte:s','euros:n'], ['ingressos'], `${I} | max_by(.euros) | {concepte: .concepte, euros: .euros}`, {concepte:'Donació',euros:200});
ex('Quina és la despesa més petita?', ['concepte:s','euros:n'], ['despeses'], `${D} | min_by(.euros) | {concepte: .concepte, euros: .euros}`, {concepte:'Impressió de cartells',euros:15});
ex('Què es va pagar l\'última vegada i qui ho va pagar?', ['concepte:s','qui:s'], ['despeses'], `[${D}[] | select(.data <= "2026-08-11")] | max_by(.data) | {concepte: .concepte, qui: .qui_ho_ha_pagat}`, {concepte:'Impressió de cartells',qui:'Pere'});
ex('Qui va ingressar l\'últim?', ['qui:s'], ['ingressos'], `[${I}[] | select(.data <= "2026-08-11")] | max_by(.data) | {qui: .qui}`, {qui:'Íngrid'});
ex('Quants diners han entrat els últims 7 dies?', ['euros:n'], ['ingressos'], `{euros: ${sumI(`| select(${rng('.data','2026-08-05','2026-08-11')})`)}}`, {euros:280});
ex('Quant es va gastar fa sis dies?', ['euros:n'], ['despeses'], `{euros: ${sumD('| select(.data == "2026-08-05")')}}`, {euros:36});
ex('Quant es va gastar al juliol?', ['euros:n'], ['despeses'], `{euros: ${sumD(`| select(${rng('.data','2026-07-01','2026-07-31')})`)}}`, {euros:316});
ex('Quant hem cobrat i quant hem gastat?', ['ingressos:n','despeses:n'], ['ingressos','despeses'], `{ingressos: ${sumI('')}, despeses: ${sumD('')}}`, {ingressos:645,despeses:689});
ex('Ens sobren diners?', ['sobren:b'], ['ingressos','despeses'], `{sobren: (${sumI('')} > ${sumD('')})}`, {sobren:false});
ex('Qui va fer la donació i quant va donar?', ['qui:s','euros:n'], ['ingressos'], `first(${I}[] | select(${has('donació')})) | {qui: .qui, euros: .euros}`, {qui:'Àngel',euros:200});
ex('Qui s\'ha encarregat de les flors?', ['qui:s'], ['despeses'], `first(${D}[] | select(${has('flors')})) | {qui: .qui_ho_ha_pagat}`, {qui:'Marta'});
U('Quant val el lloguer del local?', ['euros:n']);
}

// ---------- assemble, verify
const out = { date: DATE, tools, examples: [] };
const all = {};
for (const t of tools) for (const q of t.queries) all[q.name] = q.records;
const lc = 'def lc: ascii_downcase' + [['È','è'],['À','à'],['Ò','ò'],['Ú','ú'],['Í','í'],['É','é'],['Ó','ó']].map(([a,b])=>` | gsub("${a}";"${b}")`).join('') + '; ';
let dropped = 0, bad = 0;
const eq = (a, b) => typeof a === 'number' && typeof b === 'number' ? Math.abs(a - b) < 1e-9 : JSON.stringify(a) === JSON.stringify(b);
for (const e of examples) {
  const sc = schema(e.props);
  const rec = { question: e.q, schema: sc, queries: e.queries, filter: e.filter };
  if (e.filter !== null) {
    const input = Object.fromEntries(e.queries.map(n => [n, all[n]]));
    let res;
    try {
      res = JSON.parse(execFileSync('jq', ['-c', lc + e.filter.replaceAll('ascii_downcase', 'lc')], { input: JSON.stringify(input) }).toString());
    } catch (err) { console.log('FAIL', e.q, String(err.stderr || err)); dropped++; continue; }
    const keys = Object.keys(sc.properties).sort().join();
    const okShape = res && typeof res === 'object' && Object.keys(res).sort().join() === keys && Object.values(res).every(v => v !== null);
    const okVal = e.expect && Object.keys(e.expect).every(k => eq(res[k], e.expect[k]));
    if (!okShape || !okVal) { console.log('MISMATCH', e.q, JSON.stringify(res), JSON.stringify(e.expect)); bad++; dropped++; continue; }
  }
  out.examples.push(rec);
}
fs.writeFileSync(__dirname + '/t41.json', JSON.stringify(out, null, 1));
console.log('kept', out.examples.length, 'dropped', dropped);
