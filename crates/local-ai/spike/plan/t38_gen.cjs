const fs = require('fs');
const cp = require('child_process');
const DATE = '2027-03-09';
const R = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));
const tools = [];
const examples = [];
function schemaOf(spec) {
  const properties = {};
  for (const p of spec.split(',')) {
    const [n, t] = p.split(':');
    if (t === 'date') properties[n] = { type: 'string', description: 'AAAA-MM-DD' };
    else if (t === 'list') properties[n] = { type: 'array', items: { type: 'string' } };
    else properties[n] = { type: t };
  }
  return { type: 'object', properties, required: Object.keys(properties) };
}
const E = (question, spec, queries, filter) =>
  examples.push({ question, schema: schemaOf(spec), queries, filter });
const N = (question) => examples.push({ question, schema: schemaOf('motiu:string'), queries: [], filter: null });

// ---------- 1 freelance
tools.push({ name: "Feina d'autònom", queries: [
 { name: 'pressupostos', description: "Els pressupostos enviats a clients, amb el client, el concepte, els euros, la data i l'estat (pendent, acceptat o rebutjat).",
   records: R(['client','concepte','euros','data','estat'], [
  ['Èlia Ferrer','web per a una botiga',1200,'2027-02-10','acceptat'],
  ['Taller Pujol','logotip nou',450,'2027-02-18','acceptat'],
  ['Núria Serra','fotos de producte',380,'2027-02-25','rebutjat'],
  ['Cafeteria Montseny','cartes del menú',260,'2027-03-02','pendent'],
  ['Àngel Roca','manteniment del web',600,'2027-03-05','pendent'],
  ['Òscar Vidal','vídeo promocional',1500,'2027-03-08','pendent'],
  ['Escola Bressol Sol','cartells de la festa',220,'2027-03-09','pendent'],
  ['Taller Pujol','targetes de visita',90,'2027-01-30','acceptat'],
  ['Íngrid Costa','disseny d\'un llibre',950,'2027-03-04','pendent']])},
 { name: 'factures', description: "Les factures emeses, amb el client, el concepte, els euros, la data i si ja s'han cobrat (cobrada, sí o no).",
   records: R(['client','concepte','euros','data','cobrada'], [
  ['Èlia Ferrer','primer pagament del web',600,'2027-02-12',true],
  ['Taller Pujol','logotip nou',450,'2027-02-20',true],
  ['Taller Pujol','targetes de visita',90,'2027-02-01',true],
  ['Èlia Ferrer','segon pagament del web',600,'2027-03-01',false],
  ['Mercè Puig','fotos de la carta',300,'2027-02-05',true],
  ['Cafeteria Montseny','cartes antigues',180,'2027-01-29',false],
  ['Àngel Roca','manteniment de gener',200,'2027-02-03',true],
  ['Àngel Roca','manteniment de febrer',200,'2027-03-03',false],
  ['Úrsula Mas','traducció de fulletons',340,'2027-03-06',false]])}]});
E("Quant val el vídeo que li hem proposat a l'Òscar?", 'euros:number', ['pressupostos'], `first(.pressupostos[] | select(.client | ascii_downcase | contains("òscar"))) | {euros: .euros}`);
E("El Taller Pujol ja ha dit que sí al logotip?", 'acceptat:boolean', ['pressupostos'], `first(.pressupostos[] | select(.concepte | ascii_downcase | contains("logotip"))) | {acceptat: (.estat == "acceptat")}`);
E("Quantes propostes encara no han contestat?", 'total:integer', ['pressupostos'], `{total: ([.pressupostos[] | select(.estat == "pendent")] | length)}`);
E("Quantes propostes tenim apuntades?", 'total:integer', ['pressupostos'], `{total: (.pressupostos | length)}`);
E("Quants diners en propostes ens han dit que no?", 'euros:number', ['pressupostos'], `{euros: (([.pressupostos[] | select(.estat == "rebutjat") | .euros] | add) // 0)}`);
E("Què estem esperant que ens confirmin?", 'conceptes:list', ['pressupostos'], `{conceptes: [.pressupostos[] | select(.estat == "pendent") | .concepte]}`);
E("Quina és la proposta més cara que hem fet?", 'client:string,euros:number', ['pressupostos'], `.pressupostos | max_by(.euros) | {client: .client, euros: .euros}`);
E("A qui vam fer l'últim pressupost?", 'client:string,concepte:string', ['pressupostos'], `[.pressupostos[] | select(.data <= "2027-03-09")] | max_by(.data) | {client: .client, concepte: .concepte}`);
E("Què vam pressupostar ahir?", 'conceptes:list', ['pressupostos'], `{conceptes: [.pressupostos[] | select(.data == "2027-03-08") | .concepte]}`);
E("Quantes propostes hem enviat aquest mes?", 'total:integer', ['pressupostos'], `{total: ([.pressupostos[] | select(.data >= "2027-03-01" and .data <= "2027-03-31")] | length)}`);
E("Quants euros van sumar les propostes del febrer?", 'euros:number', ['pressupostos'], `{euros: (([.pressupostos[] | select(.data >= "2027-02-01" and .data <= "2027-02-28") | .euros] | add) // 0)}`);
E("Què vam proposar el 30 de gener?", 'concepte:string', ['pressupostos'], `first(.pressupostos[] | select(.data == "2027-01-30")) | {concepte: .concepte}`);
E("Quantes ofertes ens han acceptat i quant sumen?", 'n:integer,euros:number', ['pressupostos'], `{n: ([.pressupostos[] | select(.estat == "acceptat")] | length), euros: (([.pressupostos[] | select(.estat == "acceptat") | .euros] | add) // 0)}`);
E("De mitjana, quant valen les propostes que no han contestat?", 'mitjana:number', ['pressupostos'], `{mitjana: ([.pressupostos[] | select(.estat == "pendent") | .euros] | add / length)}`);
E("Qui s'ha oblidat de pagar?", 'clients:list', ['factures'], `{clients: ([.factures[] | select(.cobrada | not) | .client] | unique)}`);
E("Quant ens falta per cobrar?", 'euros:number', ['factures'], `{euros: (([.factures[] | select(.cobrada | not) | .euros] | add) // 0)}`);
E("Quant portem facturat?", 'euros:number', ['factures'], `{euros: (([.factures[] | .euros] | add) // 0)}`);
E("Ja ha pagat la Mercè?", 'ha_pagat:boolean', ['factures'], `{ha_pagat: (first(.factures[] | select(.client | ascii_downcase | contains("mercè"))) | .cobrada)}`);
E("Quantes factures tenim fetes?", 'total:integer', ['factures'], `{total: (.factures | length)}`);
E("Quantes factures vam emetre la setmana passada?", 'total:integer', ['factures'], `{total: ([.factures[] | select(.data >= "2027-03-01" and .data <= "2027-03-07")] | length)}`);
E("Quina és la factura sense cobrar que fa més temps que espera?", 'client:string,euros:number', ['factures'], `[.factures[] | select(.cobrada | not)] | min_by(.data) | {client: .client, euros: .euros}`);
E("Què vam facturar dissabte passat?", 'concepte:string', ['factures'], `first(.factures[] | select(.data == "2027-03-06")) | {concepte: .concepte}`);
E("Quant ens ha pagat el Taller Pujol?", 'euros:number', ['factures'], `{euros: (([.factures[] | select((.client | ascii_downcase) == "taller pujol" and .cobrada) | .euros] | add) // 0)}`);
E("Tenim alguna factura de més de 500 euros per cobrar?", 'hi_ha:boolean', ['factures'], `{hi_ha: (([.factures[] | select(.euros > 500 and (.cobrada | not))] | length) > 0)}`);
E("Quin dia vam fer l'última factura a l'Àngel?", 'dia:date', ['factures'], `[.factures[] | select(.client | ascii_downcase | contains("àngel"))] | max_by(.data) | {dia: .data}`);
E("A l'Èlia Ferrer, quant li hem proposat i quant ens ha pagat?", 'proposat:number,pagat:number', ['pressupostos','factures'], `{proposat: (([.pressupostos[] | select(.client | ascii_downcase | contains("èlia")) | .euros] | add) // 0), pagat: (([.factures[] | select((.client | ascii_downcase | contains("èlia")) and .cobrada) | .euros] | add) // 0)}`);
E("Quant val la factura més barata?", 'euros:number', ['factures'], `.factures | min_by(.euros) | {euros: .euros}`);
E("A qui vam fer la factura del manteniment de febrer?", 'client:string', ['factures'], `first(.factures[] | select(.concepte | ascii_downcase | contains("febrer"))) | {client: .client}`);
N("Quant IVA hem repercutit?");
N("Quantes hores vam dedicar al web de l'Èlia?");

// ---------- 2 meetings
tools.push({ name: 'Reunions', queries: [
 { name: 'reunions_previstes', description: "Les reunions que encara han de fer-se, amb el tema, la data, l'hora, el lloc i la llista de convocats.",
   records: R(['tema','data','hora','lloc','convocats'], [
  ["Pressupost de l'AFA",'2027-03-10','18:30','Escola Pau Casals',['Núria','Òscar','Mireia']],
  ['Revisió del contracte','2027-03-11','10:00','Sala Montseny',['Àngel','Laia']],
  ['Festa de primavera','2027-03-13','11:00','Casal de barri',['Núria','Íngrid','Pere']],
  ['Reunió de veïns','2027-03-16','20:00',"Local de l'escala",['Òscar','Úrsula','Pere','Mireia']],
  ['Excursió de final de curs','2027-03-23','17:45','Escola Pau Casals',['Íngrid','Laia']],
  ['Comissió de cuina','2027-03-26','19:00','Casal de barri',['Núria','Pere']],
  ['Assemblea general','2027-03-30','19:30','Ateneu',['Àngel','Núria','Òscar','Úrsula']],
  ["Pla d'estiu",'2027-04-08','18:00','Sala Montseny',['Laia','Mireia']]])},
 { name: 'reunions_fetes', description: "Les reunions que ja s'han fet, amb el tema, la data, els minuts que van durar, qui les dirigia i quants acords es van prendre.",
   records: R(['tema','data','minuts','qui_dirigia','acords'], [
  ['Quotes del nou curs','2027-01-30',60,'Núria',3],
  ['Revisió de comptes','2027-02-04',45,'Òscar',2],
  ['Obres al pati','2027-02-11',90,'Àngel',5],
  ['Carnestoltes','2027-02-16',75,'Íngrid',4],
  ['Reunió de veïns','2027-02-18',50,'Pere',1],
  ['Sortida a la neu','2027-02-25',40,'Núria',2],
  ['Assemblea general','2027-03-02',120,'Àngel',6],
  ['Comissió de cuina','2027-03-04',35,'Mireia',0],
  ['Festa de primavera','2027-03-08',55,'Íngrid',3]])}]});
E("A quina hora és la reunió de l'AFA?", 'hora:string', ['reunions_previstes'], `first(.reunions_previstes[] | select(.tema | ascii_downcase | contains("afa"))) | {hora: .hora}`);
E("On hem d'anar per l'assemblea?", 'lloc:string', ['reunions_previstes'], `first(.reunions_previstes[] | select(.tema | ascii_downcase | contains("assemblea"))) | {lloc: .lloc}`);
E("Qui està convocat a la reunió de veïns que ve?", 'convocats:list', ['reunions_previstes'], `first(.reunions_previstes[] | select(.tema | ascii_downcase | contains("veïns"))) | {convocats: .convocats}`);
E("Quantes reunions queden?", 'total:integer', ['reunions_previstes'], `{total: (.reunions_previstes | length)}`);
E("Quantes reunions portem fetes?", 'total:integer', ['reunions_fetes'], `{total: (.reunions_fetes | length)}`);
E("Quantes reunions hem fet aquest mes?", 'total:integer', ['reunions_fetes'], `{total: ([.reunions_fetes[] | select(.data >= "2027-03-01" and .data <= "2027-03-31")] | length)}`);
E("Quants minuts hem passat reunits en total?", 'minuts:number', ['reunions_fetes'], `{minuts: (([.reunions_fetes[] | .minuts] | add) // 0)}`);
E("Quina va ser la reunió més llarga?", 'tema:string,minuts:number', ['reunions_fetes'], `.reunions_fetes | max_by(.minuts) | {tema: .tema, minuts: .minuts}`);
E("Quant duren de mitjana les reunions que porta la Núria?", 'minuts:number', ['reunions_fetes'], `{minuts: ([.reunions_fetes[] | select((.qui_dirigia | ascii_downcase) == "núria") | .minuts] | add / length)}`);
E("Qui va portar la comissió de cuina?", 'qui:string', ['reunions_fetes'], `first(.reunions_fetes[] | select(.tema | ascii_downcase | contains("cuina"))) | {qui: .qui_dirigia}`);
E("Quina és la propera reunió?", 'tema:string,data:date', ['reunions_previstes'], `[.reunions_previstes[] | select(.data >= "2027-03-09")] | min_by(.data) | {tema: .tema, data: .data}`);
E("Quin dia és l'excursió?", 'dia:date', ['reunions_previstes'], `first(.reunions_previstes[] | select(.tema | ascii_downcase | contains("excursió"))) | {dia: .data}`);
E("Què tenim demà?", 'temes:list', ['reunions_previstes'], `{temes: [.reunions_previstes[] | select(.data == "2027-03-10") | .tema]}`);
E("Quines reunions hi ha aquesta setmana?", 'temes:list', ['reunions_previstes'], `{temes: [.reunions_previstes[] | select(.data >= "2027-03-08" and .data <= "2027-03-14") | .tema]}`);
E("I la setmana que ve, què hi ha?", 'temes:list', ['reunions_previstes'], `{temes: [.reunions_previstes[] | select(.data >= "2027-03-15" and .data <= "2027-03-21") | .tema]}`);
E("De què va anar la reunió d'ahir?", 'tema:string', ['reunions_fetes'], `first(.reunions_fetes[] | select(.data == "2027-03-08")) | {tema: .tema}`);
E("Hi ha alguna reunió divendres que ve?", 'hi_ha:boolean', ['reunions_previstes'], `{hi_ha: (([.reunions_previstes[] | select(.data == "2027-03-12")] | length) > 0)}`);
E("Hi ha reunió dissabte?", 'hi_ha:boolean', ['reunions_previstes'], `{hi_ha: (([.reunions_previstes[] | select(.data == "2027-03-13")] | length) > 0)}`);
E("Quantes reunions tenim a finals de mes?", 'total:integer', ['reunions_previstes'], `{total: ([.reunions_previstes[] | select(.data >= "2027-03-25" and .data <= "2027-03-31")] | length)}`);
E("Quants acords va donar l'assemblea del 2 de març?", 'acords:integer', ['reunions_fetes'], `first(.reunions_fetes[] | select(.data == "2027-03-02")) | {acords: .acords}`);
E("Quants acords hem tancat entre totes les reunions?", 'acords:number', ['reunions_fetes'], `{acords: (([.reunions_fetes[] | .acords] | add) // 0)}`);
E("Quan va ser l'última reunió de veïns?", 'dia:date', ['reunions_fetes'], `[.reunions_fetes[] | select(.tema | ascii_downcase | contains("veïns"))] | max_by(.data) | {dia: .data}`);
E("Quant va durar la sortida a la neu?", 'minuts:number', ['reunions_fetes'], `first(.reunions_fetes[] | select(.tema | ascii_downcase | contains("neu"))) | {minuts: .minuts}`);
E("La Laia ha d'anar a alguna reunió?", 'hi_va:boolean', ['reunions_previstes'], `{hi_va: any(.reunions_previstes[]; any(.convocats[]; ascii_downcase == "laia"))}`);
E("A quantes reunions han convocat l'Òscar?", 'total:integer', ['reunions_previstes'], `{total: ([.reunions_previstes[] | select(any(.convocats[]; ascii_downcase == "òscar"))] | length)}`);
E("Quines reunions té l'Úrsula?", 'temes:list', ['reunions_previstes'], `{temes: [.reunions_previstes[] | select(any(.convocats[]; ascii_downcase == "úrsula")) | .tema]}`);
E("Quantes reunions ha portat l'Íngrid i quants minuts sumen?", 'n:integer,minuts:number', ['reunions_fetes'], `{n: ([.reunions_fetes[] | select((.qui_dirigia | ascii_downcase) == "íngrid")] | length), minuts: (([.reunions_fetes[] | select((.qui_dirigia | ascii_downcase) == "íngrid") | .minuts] | add) // 0)}`);
E("Quantes reunions de veïns hem fet i quantes en queden?", 'fetes:integer,previstes:integer', ['reunions_fetes','reunions_previstes'], `{fetes: ([.reunions_fetes[] | select(.tema | ascii_downcase | contains("veïns"))] | length), previstes: ([.reunions_previstes[] | select(.tema | ascii_downcase | contains("veïns"))] | length)}`);
N("Qui va escriure l'acta de l'assemblea?");
N("Quant costa llogar la sala Montseny?");

// ---------- 3 tasks
tools.push({ name: 'Tasques de casa', queries: [
 { name: 'tasques_per_fer', description: "Les tasques que encara no s'han fet, amb la tasca, el responsable, el termini i la prioritat (alta, mitjana o baixa).",
   records: R(['tasca','responsable','termini','prioritat'], [
  ['Pintar la porta','Laia','2027-03-12','alta'],
  ['Comprar bombetes','Pere','2027-03-10','baixa'],
  ['Arreglar la persiana','Òscar','2027-03-20','mitjana'],
  ['Netejar el balcó','Núria','2027-03-14','baixa'],
  ['Reservar la furgoneta','Àngel','2027-03-15','alta'],
  ["Muntar l'armari",'Íngrid','2027-03-27','mitjana'],
  ['Cridar el lampista','Òscar','2027-03-09','alta'],
  ['Repassar la declaració','Úrsula','2027-04-05','alta'],
  ['Regar les plantes','Núria','2027-03-11','baixa'],
  ['Canviar el filtre','Pere','2027-03-31','mitjana']])},
 { name: 'tasques_fetes', description: "Les tasques ja acabades, amb la tasca, qui l'ha feta, la data i els minuts que ha costat.",
   records: R(['tasca','qui_ho_ha_fet','data','minuts'], [
  ['Fer la compra gran','Pere','2027-03-08',90],
  ['Pujar les caixes','Laia','2027-03-07',120],
  ['Rentar les cortines','Núria','2027-03-03',60],
  ['Pagar el rebut de la llum','Àngel','2027-03-01',10],
  ['Revisar la caldera','Òscar','2027-02-24',45],
  ['Penjar els quadres','Íngrid','2027-02-20',50],
  ['Ordenar el traster','Pere','2027-02-14',150],
  ['Canviar els llençols','Núria','2027-03-09',25],
  ['Portar el reciclatge','Laia','2027-03-09',15]])}]});
E("Qui s'ocupa de pintar la porta?", 'responsable:string', ['tasques_per_fer'], `first(.tasques_per_fer[] | select(.tasca | ascii_downcase | contains("porta"))) | {responsable: .responsable}`);
E("Per quan he de cridar el lampista?", 'termini:date', ['tasques_per_fer'], `first(.tasques_per_fer[] | select(.tasca | ascii_downcase | contains("lampista"))) | {termini: .termini}`);
E("Quantes coses queden?", 'total:integer', ['tasques_per_fer'], `{total: (.tasques_per_fer | length)}`);
E("Quantes coses hem acabat?", 'total:integer', ['tasques_fetes'], `{total: (.tasques_fetes | length)}`);
E("Quines tasques corren pressa?", 'tasques:list', ['tasques_per_fer'], `{tasques: [.tasques_per_fer[] | select(.prioritat == "alta") | .tasca]}`);
E("Què li queda a la Núria?", 'tasques:list', ['tasques_per_fer'], `{tasques: [.tasques_per_fer[] | select((.responsable | ascii_downcase) == "núria") | .tasca]}`);
E("Què ha de fer l'Òscar abans de divendres que ve?", 'tasques:list', ['tasques_per_fer'], `{tasques: [.tasques_per_fer[] | select((.responsable | ascii_downcase) == "òscar" and .termini <= "2027-03-12") | .tasca]}`);
E("Quina tasca caduca primer?", 'tasca:string,termini:date', ['tasques_per_fer'], `.tasques_per_fer | min_by(.termini) | {tasca: .tasca, termini: .termini}`);
E("Fins quan tenim de marge per a l'última tasca?", 'termini:date', ['tasques_per_fer'], `.tasques_per_fer | max_by(.termini) | {termini: .termini}`);
E("Encara falta pintar la porta?", 'falta:boolean', ['tasques_per_fer'], `{falta: any(.tasques_per_fer[]; .tasca | ascii_downcase | contains("pintar"))}`);
E("Ja està feta la revisió de la caldera?", 'feta:boolean', ['tasques_fetes'], `{feta: any(.tasques_fetes[]; .tasca | ascii_downcase | contains("caldera"))}`);
E("Què caduca d'aquí a tres dies?", 'tasques:list', ['tasques_per_fer'], `{tasques: [.tasques_per_fer[] | select(.termini == "2027-03-12") | .tasca]}`);
E("Què vam acabar ahir?", 'tasca:string', ['tasques_fetes'], `first(.tasques_fetes[] | select(.data == "2027-03-08")) | {tasca: .tasca}`);
E("Què hem enllestit avui?", 'tasques:list', ['tasques_fetes'], `{tasques: [.tasques_fetes[] | select(.data == "2027-03-09") | .tasca]}`);
E("Quantes tasques vam fer la setmana passada?", 'total:integer', ['tasques_fetes'], `{total: ([.tasques_fetes[] | select(.data >= "2027-03-01" and .data <= "2027-03-07")] | length)}`);
E("Quants minuts hem dedicat a tasques aquest mes?", 'minuts:number', ['tasques_fetes'], `{minuts: (([.tasques_fetes[] | select(.data >= "2027-03-01" and .data <= "2027-03-31") | .minuts] | add) // 0)}`);
E("Quant temps ha dedicat el Pere en total?", 'minuts:number', ['tasques_fetes'], `{minuts: (([.tasques_fetes[] | select((.qui_ho_ha_fet | ascii_downcase) == "pere") | .minuts] | add) // 0)}`);
E("Qui ha fet la feina que ha costat més?", 'qui:string,minuts:number', ['tasques_fetes'], `.tasques_fetes | max_by(.minuts) | {qui: .qui_ho_ha_fet, minuts: .minuts}`);
E("Quant triga de mitjana la Laia en cada cosa?", 'minuts:number', ['tasques_fetes'], `{minuts: ([.tasques_fetes[] | select((.qui_ho_ha_fet | ascii_downcase) == "laia") | .minuts] | add / length)}`);
E("Qui va penjar els quadres?", 'qui:string', ['tasques_fetes'], `first(.tasques_fetes[] | select(.tasca | ascii_downcase | contains("quadres"))) | {qui: .qui_ho_ha_fet}`);
E("Quan es va revisar la caldera?", 'dia:date', ['tasques_fetes'], `first(.tasques_fetes[] | select(.tasca | ascii_downcase | contains("caldera"))) | {dia: .data}`);
E("L'Òscar té alguna cosa urgent pendent?", 'hi_ha:boolean', ['tasques_per_fer'], `{hi_ha: any(.tasques_per_fer[]; (.responsable | ascii_downcase) == "òscar" and .prioritat == "alta")}`);
E("Quantes tasques són de poca importància?", 'total:integer', ['tasques_per_fer'], `{total: ([.tasques_per_fer[] | select(.prioritat == "baixa")] | length)}`);
E("Quantes tasques caduquen aquest mes?", 'total:integer', ['tasques_per_fer'], `{total: ([.tasques_per_fer[] | select(.termini >= "2027-03-01" and .termini <= "2027-03-31")] | length)}`);
E("Quantes tasques ha fet la Núria i quant temps hi ha dedicat?", 'n:integer,minuts:number', ['tasques_fetes'], `{n: ([.tasques_fetes[] | select((.qui_ho_ha_fet | ascii_downcase) == "núria")] | length), minuts: (([.tasques_fetes[] | select((.qui_ho_ha_fet | ascii_downcase) == "núria") | .minuts] | add) // 0)}`);
E("Quina és la feina acabada més antiga?", 'tasca:string', ['tasques_fetes'], `.tasques_fetes | min_by(.data) | {tasca: .tasca}`);
E("Quina importància té muntar l'armari?", 'prioritat:string', ['tasques_per_fer'], `first(.tasques_per_fer[] | select(.tasca | ascii_downcase | contains("armari"))) | {prioritat: .prioritat}`);
E("Quantes tasques hi ha fetes i quantes en queden?", 'fetes:integer,per_fer:integer', ['tasques_fetes','tasques_per_fer'], `{fetes: (.tasques_fetes | length), per_fer: (.tasques_per_fer | length)}`);
E("De la Núria, quantes coses ha acabat i quantes li falten?", 'fetes:integer,per_fer:integer', ['tasques_fetes','tasques_per_fer'], `{fetes: ([.tasques_fetes[] | select((.qui_ho_ha_fet | ascii_downcase) == "núria")] | length), per_fer: ([.tasques_per_fer[] | select((.responsable | ascii_downcase) == "núria")] | length)}`);
N("Quant ens costarà el lampista?");
N("Qui va comprar la pintura de la porta?");

// ---------- 4 supplies
tools.push({ name: 'Material i comandes', queries: [
 { name: 'material_demanat', description: "El material que s'ha demanat i encara no ha arribat, amb el producte, el proveïdor, les unitats, els euros i el dia previst d'arribada.",
   records: R(['producte','proveidor','unitats','euros','arribada'], [
  ['Paper de cuina','Papereres Vallès',40,32,'2027-03-11'],
  ['Bolígrafs blaus','Llibreria Roca',200,48,'2027-03-15'],
  ['Pintura blanca','Pintures Òliva',12,96,'2027-03-12'],
  ['Sabó de mans','Neteges Solé',30,45,'2027-03-10'],
  ['Cartolines','Llibreria Roca',100,22,'2027-03-18'],
  ["Bosses d'escombraries",'Neteges Solé',500,38,'2027-03-22'],
  ['Piles AA','Electrònica Ribes',60,54,'2027-03-13'],
  ['Tisores','Llibreria Roca',15,30,'2027-04-02'],
  ['Llum LED','Electrònica Ribes',25,150,'2027-03-26']])},
 { name: 'material_rebut', description: "El material que ja ha arribat, amb el producte, el proveïdor, les unitats, la data de recepció i si ha arribat en bon estat (correcte, sí o no).",
   records: R(['producte','proveidor','unitats','data','correcte'], [
  ['Fulls A4','Papereres Vallès',20,'2027-03-08',true],
  ['Retoladors','Llibreria Roca',80,'2027-03-05',true],
  ['Fregall','Neteges Solé',50,'2027-03-02',false],
  ['Cola de contacte','Llibreria Roca',24,'2027-02-26',true],
  ['Guants','Neteges Solé',100,'2027-02-22',true],
  ['Cinta adhesiva','Papereres Vallès',36,'2027-02-17',false],
  ['Bombetes','Electrònica Ribes',40,'2027-02-10',true],
  ['Pinzells','Pintures Òliva',30,'2027-03-09',true],
  ['Esponges','Neteges Solé',70,'2027-01-29',true]])}]});
E("Quan arriba la pintura?", 'dia:date', ['material_demanat'], `first(.material_demanat[] | select(.producte | ascii_downcase | contains("pintura"))) | {dia: .arribada}`);
E("Quant val la comanda dels llums?", 'euros:number', ['material_demanat'], `first(.material_demanat[] | select(.producte | ascii_downcase | contains("llum"))) | {euros: .euros}`);
E("Què ens ha de portar la Llibreria Roca?", 'productes:list', ['material_demanat'], `{productes: [.material_demanat[] | select((.proveidor | ascii_downcase) == "llibreria roca") | .producte]}`);
E("Quantes comandes estan en camí?", 'total:integer', ['material_demanat'], `{total: (.material_demanat | length)}`);
E("Quantes coses ens han portat?", 'total:integer', ['material_rebut'], `{total: (.material_rebut | length)}`);
E("Quant portem gastat en comandes?", 'euros:number', ['material_demanat'], `{euros: (([.material_demanat[] | .euros] | add) // 0)}`);
E("Quants diners ens costa tot el que ha d'arribar de Neteges Solé?", 'euros:number', ['material_demanat'], `{euros: (([.material_demanat[] | select((.proveidor | ascii_downcase) == "neteges solé") | .euros] | add) // 0)}`);
E("Què arriba demà?", 'productes:list', ['material_demanat'], `{productes: [.material_demanat[] | select(.arribada == "2027-03-10") | .producte]}`);
E("Què arribarà divendres que ve?", 'productes:list', ['material_demanat'], `{productes: [.material_demanat[] | select(.arribada == "2027-03-12") | .producte]}`);
E("Arriba res dissabte?", 'productes:list', ['material_demanat'], `{productes: [.material_demanat[] | select(.arribada == "2027-03-13") | .producte]}`);
E("Què ens portaran la setmana que ve?", 'productes:list', ['material_demanat'], `{productes: [.material_demanat[] | select(.arribada >= "2027-03-15" and .arribada <= "2027-03-21") | .producte]}`);
E("Quantes comandes arriben a finals de mes?", 'total:integer', ['material_demanat'], `{total: ([.material_demanat[] | select(.arribada >= "2027-03-25" and .arribada <= "2027-03-31")] | length)}`);
E("Quina és la propera comanda en arribar?", 'producte:string,dia:date', ['material_demanat'], `[.material_demanat[] | select(.arribada >= "2027-03-09")] | min_by(.arribada) | {producte: .producte, dia: .arribada}`);
E("Quina comanda és la que triga més?", 'producte:string', ['material_demanat'], `.material_demanat | max_by(.arribada) | {producte: .producte}`);
E("Quina comanda ens ha sortit més cara?", 'producte:string,euros:number', ['material_demanat'], `.material_demanat | max_by(.euros) | {producte: .producte, euros: .euros}`);
E("Quantes unitats tenim encarregades en total?", 'unitats:number', ['material_demanat'], `{unitats: (([.material_demanat[] | .unitats] | add) // 0)}`);
E("Què ha arribat malament?", 'productes:list', ['material_rebut'], `{productes: [.material_rebut[] | select(.correcte | not) | .producte]}`);
E("Han arribat bé els guants?", 'correcte:boolean', ['material_rebut'], `{correcte: (first(.material_rebut[] | select(.producte | ascii_downcase | contains("guants"))) | .correcte)}`);
E("Quantes entregues han vingut amb problemes?", 'total:integer', ['material_rebut'], `{total: ([.material_rebut[] | select(.correcte | not)] | length)}`);
E("Què vam rebre ahir?", 'productes:list', ['material_rebut'], `{productes: [.material_rebut[] | select(.data == "2027-03-08") | .producte]}`);
E("Què ens van portar la setmana passada?", 'productes:list', ['material_rebut'], `{productes: [.material_rebut[] | select(.data >= "2027-03-01" and .data <= "2027-03-07") | .producte]}`);
E("Quantes unitats hem rebut aquest mes?", 'unitats:number', ['material_rebut'], `{unitats: (([.material_rebut[] | select(.data >= "2027-03-01" and .data <= "2027-03-31") | .unitats] | add) // 0)}`);
E("Qui ens va servir els retoladors?", 'proveidor:string', ['material_rebut'], `first(.material_rebut[] | select(.producte | ascii_downcase | contains("retoladors"))) | {proveidor: .proveidor}`);
E("Què és l'últim que ens ha arribat?", 'producte:string', ['material_rebut'], `[.material_rebut[] | select(.data <= "2027-03-09")] | max_by(.data) | {producte: .producte}`);
E("De quin proveïdor és l'entrega més antiga?", 'proveidor:string', ['material_rebut'], `.material_rebut | min_by(.data) | {proveidor: .proveidor}`);
E("Quantes comandes de la Llibreria Roca estan en camí i quant sumen?", 'n:integer,euros:number', ['material_demanat'], `{n: ([.material_demanat[] | select((.proveidor | ascii_downcase) == "llibreria roca")] | length), euros: (([.material_demanat[] | select((.proveidor | ascii_downcase) == "llibreria roca") | .euros] | add) // 0)}`);
E("De Neteges Solé, quantes entregues hem rebut i quantes en queden?", 'rebudes:integer,pendents:integer', ['material_rebut','material_demanat'], `{rebudes: ([.material_rebut[] | select((.proveidor | ascii_downcase) == "neteges solé")] | length), pendents: ([.material_demanat[] | select((.proveidor | ascii_downcase) == "neteges solé")] | length)}`);
E("Les Papereres Vallès ja ens han portat res? I n'hi ha més en camí?", 'rebut:boolean,en_cami:boolean', ['material_rebut','material_demanat'], `{rebut: any(.material_rebut[]; (.proveidor | ascii_downcase) == "papereres vallès"), en_cami: any(.material_demanat[]; (.proveidor | ascii_downcase) == "papereres vallès")}`);
N("Quant ens van costar els retoladors?");
N("Qui va fer les comandes?");

// ---------- 5 hours
tools.push({ name: 'Torns i hores', queries: [
 { name: 'hores_planificades', description: "Els torns que encara s'han de fer, amb la persona, el dia, les hores previstes i el lloc.",
   records: R(['persona','dia','hores','lloc'], [
  ['Núria','2027-03-10',4,'Botiga del carrer Gran'],
  ['Òscar','2027-03-10',6,'Magatzem'],
  ['Àngel','2027-03-11',5,'Botiga del carrer Gran'],
  ['Èlia','2027-03-12',8,'Magatzem'],
  ['Núria','2027-03-13',3,'Fira del poble'],
  ['Íngrid','2027-03-15',7,'Botiga del carrer Gran'],
  ['Òscar','2027-03-17',4,'Fira del poble'],
  ['Èlia','2027-03-22',6,'Magatzem'],
  ['Núria','2027-03-29',5,'Botiga del carrer Gran']])},
 { name: 'hores_registrades', description: "Els torns ja fets, amb la persona, el dia, les hores treballades, el lloc i si eren hores extres (extra, sí o no).",
   records: R(['persona','dia','hores','lloc','extra'], [
  ['Núria','2027-03-08',5,'Botiga del carrer Gran',false],
  ['Òscar','2027-03-08',7,'Magatzem',true],
  ['Èlia','2027-03-06',6,'Fira del poble',true],
  ['Àngel','2027-03-04',4,'Botiga del carrer Gran',false],
  ['Íngrid','2027-03-02',8,'Magatzem',false],
  ['Núria','2027-02-26',6,'Botiga del carrer Gran',false],
  ['Òscar','2027-02-19',9,'Fira del poble',true],
  ['Èlia','2027-02-12',5,'Magatzem',false],
  ['Àngel','2027-02-05',3,'Magatzem',false],
  ['Íngrid','2027-03-09',4,'Botiga del carrer Gran',false]])}]});
E("Quantes hores té la Núria demà?", 'hores:number', ['hores_planificades'], `{hores: (([.hores_planificades[] | select((.persona | ascii_downcase) == "núria" and .dia == "2027-03-10") | .hores] | add) // 0)}`);
E("On és l'Òscar demà?", 'lloc:string', ['hores_planificades'], `first(.hores_planificades[] | select((.persona | ascii_downcase) == "òscar" and .dia == "2027-03-10")) | {lloc: .lloc}`);
E("Qui treballa d'aquí a tres dies?", 'persona:string', ['hores_planificades'], `first(.hores_planificades[] | select(.dia == "2027-03-12")) | {persona: .persona}`);
E("Quantes hores queden per cobrir?", 'hores:number', ['hores_planificades'], `{hores: (([.hores_planificades[] | .hores] | add) // 0)}`);
E("Quants torns queden?", 'total:integer', ['hores_planificades'], `{total: (.hores_planificades | length)}`);
E("Quantes vegades hem anat a treballar?", 'total:integer', ['hores_registrades'], `{total: (.hores_registrades | length)}`);
E("Quantes hores ha fet l'Òscar en total?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select((.persona | ascii_downcase) == "òscar") | .hores] | add) // 0)}`);
E("Quantes hores es van fer dissabte passat?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select(.dia == "2027-03-06") | .hores] | add) // 0)}`);
E("Quantes hores vam fer la setmana passada?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select(.dia >= "2027-03-01" and .dia <= "2027-03-07") | .hores] | add) // 0)}`);
E("Quantes hores portem aquest mes?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select(.dia >= "2027-03-01" and .dia <= "2027-03-31") | .hores] | add) // 0)}`);
E("Quantes hores hem fet els últims 7 dies?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select(.dia >= "2027-03-03" and .dia <= "2027-03-09") | .hores] | add) // 0)}`);
E("Qui ha fet el torn més llarg?", 'persona:string,hores:number', ['hores_registrades'], `.hores_registrades | max_by(.hores) | {persona: .persona, hores: .hores}`);
E("Quin és el torn més curt que s'ha fet?", 'persona:string,hores:number', ['hores_registrades'], `.hores_registrades | min_by(.hores) | {persona: .persona, hores: .hores}`);
E("Quantes hores extres hem fet?", 'hores:number', ['hores_registrades'], `{hores: (([.hores_registrades[] | select(.extra) | .hores] | add) // 0)}`);
E("Qui s'ha quedat més hores del compte?", 'persones:list', ['hores_registrades'], `{persones: ([.hores_registrades[] | select(.extra) | .persona] | unique)}`);
E("L'Èlia ha fet hores extres?", 'ha_fet_extres:boolean', ['hores_registrades'], `{ha_fet_extres: any(.hores_registrades[]; (.persona | ascii_downcase) == "èlia" and .extra)}`);
E("Quantes hores té l'Òscar la setmana que ve?", 'hores:number', ['hores_planificades'], `{hores: (([.hores_planificades[] | select((.persona | ascii_downcase) == "òscar" and .dia >= "2027-03-15" and .dia <= "2027-03-21") | .hores] | add) // 0)}`);
E("Quantes hores fa la Núria dissabte?", 'hores:number', ['hores_planificades'], `{hores: (([.hores_planificades[] | select((.persona | ascii_downcase) == "núria" and .dia == "2027-03-13") | .hores] | add) // 0)}`);
E("Qui anirà a la fira del poble?", 'persones:list', ['hores_planificades'], `{persones: ([.hores_planificades[] | select(.lloc | ascii_downcase | contains("fira")) | .persona] | unique)}`);
E("Quantes hores falten per acabar aquesta setmana?", 'hores:number', ['hores_planificades'], `{hores: (([.hores_planificades[] | select(.dia >= "2027-03-08" and .dia <= "2027-03-14") | .hores] | add) // 0)}`);
E("Quants torns hi ha a finals de mes?", 'total:integer', ['hores_planificades'], `{total: ([.hores_planificades[] | select(.dia >= "2027-03-25" and .dia <= "2027-03-31")] | length)}`);
E("Quants torns s'han fet al magatzem?", 'total:integer', ['hores_registrades'], `{total: ([.hores_registrades[] | select(.lloc | ascii_downcase | contains("magatzem"))] | length)}`);
E("On ha treballat l'Íngrid avui?", 'lloc:string', ['hores_registrades'], `first(.hores_registrades[] | select((.persona | ascii_downcase) == "íngrid" and .dia == "2027-03-09")) | {lloc: .lloc}`);
E("Quin dia va treballar per última vegada la Núria?", 'dia:date', ['hores_registrades'], `[.hores_registrades[] | select((.persona | ascii_downcase) == "núria" and .dia <= "2027-03-09")] | max_by(.dia) | {dia: .dia}`);
E("Quan té la feina següent l'Àngel i on?", 'dia:date,lloc:string', ['hores_planificades'], `[.hores_planificades[] | select((.persona | ascii_downcase) == "àngel" and .dia >= "2027-03-09")] | min_by(.dia) | {dia: .dia, lloc: .lloc}`);
E("Quantes hores fa de mitjana l'Èlia cada cop?", 'hores:number', ['hores_registrades'], `{hores: ([.hores_registrades[] | select((.persona | ascii_downcase) == "èlia") | .hores] | add / length)}`);
E("Quants torns ha fet la Núria i quantes hores en total?", 'n:integer,hores:number', ['hores_registrades'], `{n: ([.hores_registrades[] | select((.persona | ascii_downcase) == "núria")] | length), hores: (([.hores_registrades[] | select((.persona | ascii_downcase) == "núria") | .hores] | add) // 0)}`);
E("L'Òscar, quantes hores ha fet i quantes en té previstes?", 'fetes:number,previstes:number', ['hores_registrades','hores_planificades'], `{fetes: (([.hores_registrades[] | select((.persona | ascii_downcase) == "òscar") | .hores] | add) // 0), previstes: (([.hores_planificades[] | select((.persona | ascii_downcase) == "òscar") | .hores] | add) // 0)}`);
E("A la fira del poble, quantes hores s'han fet i quantes en queden?", 'fetes:number,previstes:number', ['hores_registrades','hores_planificades'], `{fetes: (([.hores_registrades[] | select(.lloc | ascii_downcase | contains("fira")) | .hores] | add) // 0), previstes: (([.hores_planificades[] | select(.lloc | ascii_downcase | contains("fira")) | .hores] | add) // 0)}`);
N("Quant cobra l'Èlia per hora?");

// ---------- 6 clients
tools.push({ name: 'Clients', queries: [
 { name: 'possibles_clients', description: "Els contactes que encara no són clients, amb el nom, el poble, com ens han trobat, el dia del primer contacte i l'interès (alt, mitjà o baix).",
   records: R(['nom','poble','origen','primer_contacte','interes'], [
  ['Mercè Vilaró','Vic','recomanació','2027-03-08','alt'],
  ['Joan Bosch','Manresa','web','2027-03-05','mitjà'],
  ['Fleca Can Rius','Sabadell','fira','2027-03-02','alt'],
  ['Òscar Tarrés','Girona','web','2027-02-24','baix'],
  ['Taller Mas','Terrassa','recomanació','2027-02-17','mitjà'],
  ['Íngrid Soler','Vic','xarxes','2027-02-10','baix'],
  ['Residència Roser','Mataró','fira','2027-03-09','alt'],
  ['Gestoria Pons','Girona','web','2027-01-30','mitjà']])},
 { name: 'clients_actius', description: "Els clients que ja ens paguen, amb el nom, el poble, els euros al mes, el dia que van començar i qui se'n ocupa.",
   records: R(['nom','poble','euros_al_mes','des_de','responsable'], [
  ['Bar Ca la Núria','Vic',120,'2027-02-01','Laia'],
  ['Escola Montserrat','Manresa',300,'2027-02-15','Pere'],
  ['Àngel Ferrer','Sabadell',80,'2027-02-20','Laia'],
  ['Clínica Sant Jordi','Girona',450,'2027-03-01','Pere'],
  ['Úrsula Pla','Terrassa',95,'2027-03-04','Marta'],
  ['Cooperativa del Pla','Vic',210,'2027-02-08','Marta'],
  ['Ferreteria Guix','Mataró',150,'2027-03-08','Laia'],
  ['Perruqueria Èlia','Girona',70,'2027-01-30','Pere']])}]});
E("De quin poble és la fleca?", 'poble:string', ['possibles_clients'], `first(.possibles_clients[] | select(.nom | ascii_downcase | contains("fleca"))) | {poble: .poble}`);
E("Com ens va trobar la residència?", 'origen:string', ['possibles_clients'], `first(.possibles_clients[] | select(.nom | ascii_downcase | contains("residència"))) | {origen: .origen}`);
E("Quant ens paga la clínica cada mes?", 'euros:number', ['clients_actius'], `first(.clients_actius[] | select(.nom | ascii_downcase | contains("clínica"))) | {euros: .euros_al_mes}`);
E("Quants contactes tenim pendents de convèncer?", 'total:integer', ['possibles_clients'], `{total: (.possibles_clients | length)}`);
E("Quanta gent ens paga?", 'total:integer', ['clients_actius'], `{total: (.clients_actius | length)}`);
E("Quant ingressem cada mes?", 'euros:number', ['clients_actius'], `{euros: (([.clients_actius[] | .euros_al_mes] | add) // 0)}`);
E("Quantes oportunitats molt bones hi ha?", 'total:integer', ['possibles_clients'], `{total: ([.possibles_clients[] | select(.interes == "alt")] | length)}`);
E("Qui ens ha escrit per la web?", 'noms:list', ['possibles_clients'], `{noms: [.possibles_clients[] | select(.origen == "web") | .nom]}`);
E("Qui s'ocupa dels clients de Girona?", 'responsables:list', ['clients_actius'], `{responsables: ([.clients_actius[] | select((.poble | ascii_downcase) == "girona") | .responsable] | unique)}`);
E("Quants clients porta la Laia?", 'total:integer', ['clients_actius'], `{total: ([.clients_actius[] | select((.responsable | ascii_downcase) == "laia")] | length)}`);
E("Quants diners al mes porta la Laia?", 'euros:number', ['clients_actius'], `{euros: (([.clients_actius[] | select((.responsable | ascii_downcase) == "laia") | .euros_al_mes] | add) // 0)}`);
E("Quin és el client que paga més?", 'nom:string,euros:number', ['clients_actius'], `.clients_actius | max_by(.euros_al_mes) | {nom: .nom, euros: .euros_al_mes}`);
E("Quin és l'últim client que hem aconseguit?", 'nom:string', ['clients_actius'], `[.clients_actius[] | select(.des_de <= "2027-03-09")] | max_by(.des_de) | {nom: .nom}`);
E("Quin contacte fa més temps que el tenim?", 'nom:string', ['possibles_clients'], `.possibles_clients | min_by(.primer_contacte) | {nom: .nom}`);
E("Qui ens va trucar ahir?", 'nom:string', ['possibles_clients'], `first(.possibles_clients[] | select(.primer_contacte == "2027-03-08")) | {nom: .nom}`);
E("Quins contactes han arribat aquesta setmana?", 'noms:list', ['possibles_clients'], `{noms: [.possibles_clients[] | select(.primer_contacte >= "2027-03-08" and .primer_contacte <= "2027-03-14") | .nom]}`);
E("Quants contactes vam rebre la setmana passada?", 'total:integer', ['possibles_clients'], `{total: ([.possibles_clients[] | select(.primer_contacte >= "2027-03-01" and .primer_contacte <= "2027-03-07")] | length)}`);
E("Quants clients nous hem fet aquest mes?", 'total:integer', ['clients_actius'], `{total: ([.clients_actius[] | select(.des_de >= "2027-03-01" and .des_de <= "2027-03-31")] | length)}`);
E("Quins clients van començar al febrer?", 'noms:list', ['clients_actius'], `{noms: [.clients_actius[] | select(.des_de >= "2027-02-01" and .des_de <= "2027-02-28") | .nom]}`);
E("Qui es va posar en contacte divendres passat?", 'nom:string', ['possibles_clients'], `first(.possibles_clients[] | select(.primer_contacte == "2027-03-05")) | {nom: .nom}`);
E("L'Úrsula Pla ja és clienta?", 'es_clienta:boolean', ['clients_actius'], `{es_clienta: any(.clients_actius[]; (.nom | ascii_downcase) == "úrsula pla")}`);
E("Hi ha algun contacte de Mataró?", 'hi_ha:boolean', ['possibles_clients'], `{hi_ha: any(.possibles_clients[]; (.poble | ascii_downcase) == "mataró")}`);
E("Quant d'interès té la Gestoria Pons?", 'interes:string', ['possibles_clients'], `first(.possibles_clients[] | select(.nom | ascii_downcase | contains("gestoria"))) | {interes: .interes}`);
E("Quants contactes tenim de Vic?", 'total:integer', ['possibles_clients'], `{total: ([.possibles_clients[] | select((.poble | ascii_downcase) == "vic")] | length)}`);
E("Quants clients porta el Pere i quant sumen al mes?", 'n:integer,euros:number', ['clients_actius'], `{n: ([.clients_actius[] | select((.responsable | ascii_downcase) == "pere")] | length), euros: (([.clients_actius[] | select((.responsable | ascii_downcase) == "pere") | .euros_al_mes] | add) // 0)}`);
E("Quin és el client més veterà i des de quan ens paga?", 'nom:string,des_de:date', ['clients_actius'], `.clients_actius | min_by(.des_de) | {nom: .nom, des_de: .des_de}`);
E("Quant paga de mitjana un client de Vic?", 'euros:number', ['clients_actius'], `{euros: ([.clients_actius[] | select((.poble | ascii_downcase) == "vic") | .euros_al_mes] | add / length)}`);
E("A Girona, quants contactes tenim i quants clients?", 'possibles:integer,actius:integer', ['possibles_clients','clients_actius'], `{possibles: ([.possibles_clients[] | select((.poble | ascii_downcase) == "girona")] | length), actius: ([.clients_actius[] | select((.poble | ascii_downcase) == "girona")] | length)}`);
E("De Vic, quants diners ingressem al mes i quants contactes nous hi ha?", 'euros:number,contactes:integer', ['clients_actius','possibles_clients'], `{euros: (([.clients_actius[] | select((.poble | ascii_downcase) == "vic") | .euros_al_mes] | add) // 0), contactes: ([.possibles_clients[] | select((.poble | ascii_downcase) == "vic")] | length)}`);
N("Quants clients hem perdut aquest any?");

// ---------- verify
const out = { date: DATE, tools, examples };
const base = '/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t38';
const low = s => s.replace(/[ÀÈÉÍÒÓÚÇÏ]/g, c => c.toLowerCase());
const qmap = {};
tools.forEach(t => t.queries.forEach(q => qmap[q.name] = q.records));
let kept = [], dropped = 0, per = {};
examples.forEach((ex, i) => {
  if (ex.filter === null) { kept.push(ex); return; }
  const input = {};
  ex.queries.forEach(q => input[q] = qmap[q]);
  const r = cp.spawnSync('jq', ['-c', ex.filter], { input: low(JSON.stringify(input)), encoding: 'utf8' });
  let ok = r.status === 0;
  let res = r.stdout.trim();
  if (ok) {
    const o = JSON.parse(res);
    const keys = Object.keys(ex.schema.properties).sort().join();
    ok = o && typeof o === 'object' && Object.keys(o).sort().join() === keys && Object.values(o).every(v => v !== null);
  }
  console.log((i + 1) + ' ' + (ok ? 'OK ' : 'BAD') + ' ' + ex.question + '  =>  ' + (ok ? res : r.stderr));
  if (ok) kept.push(ex); else dropped++;
});
out.examples = kept;
fs.writeFileSync(base + '.json', JSON.stringify(out, null, 1));
console.log('kept', kept.length, 'dropped', dropped);
