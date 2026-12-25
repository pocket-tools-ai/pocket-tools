const fs = require("fs");
const { execFileSync } = require("child_process");
const DATE = "2026-10-20";
const TYPES = { s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" }, a: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
const DATA = {};
const examples = [];
const checks = [];
function R(keys, rows) { return rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]]))); }

DATA.favors = R(["qui_ho_fa","qui_ho_rep","favor","data","hores","fet"], [
["Marta","Jordi","Regar les plantes","2026-10-02",1,true],
["Jordi","Núria","Passejar el gos","2026-10-08",2,true],
["Núria","Marta","Cangur de la nena","2026-10-14",3,true],
["Pau","Jordi","Pujar la compra","2026-10-17",1,true],
["Marta","Pau","Arreglar l'endoll","2026-10-19",2,true],
["Jordi","Marta","Recollir un paquet","2026-10-20",1,true],
["Núria","Pau","Cangur del nen","2026-10-23",4,false],
["Pau","Núria","Passejar el gos","2026-10-27",2,false],
["Marta","Núria","Portar la nena a l'escola","2026-11-03",1,false],
["Jordi","Pau","Ajudar amb el flexo","2026-09-25",2,true]]);
DATA.reserves_safareig = R(["veina","data","franja","maquina","cistells"], [
["Rosa","2026-10-12","matí","A",2],["Joan","2026-10-14","tarda","B",1],["Carme","2026-10-16","matí","A",3],
["Rosa","2026-10-19","vespre","B",2],["Albert","2026-10-20","matí","A",1],["Carme","2026-10-21","tarda","A",2],
["Joan","2026-10-22","matí","B",4],["Montse","2026-10-24","tarda","B",2],["Albert","2026-10-28","vespre","A",3],
["Rosa","2026-11-02","matí","B",1],["Montse","2026-10-05","matí","A",2]]);
DATA.reserves_terrassa = R(["qui","data","motiu","convidats","confirmada"], [
["Pere","2026-09-26","Aniversari",12,true],["Laia","2026-10-03","Dinar de família",8,true],["Marta","2026-10-10","Calçotada",15,true],
["Oriol","2026-10-17","Sopar d'amics",6,true],["Montse","2026-10-20","Reunió de veïns",20,true],["Laia","2026-10-24","Castanyada",10,true],
["Pere","2026-10-31","Festa de Halloween",18,false],["Marta","2026-11-07","Sopar d'amics",7,false],["Oriol","2026-11-14","Aniversari",9,true],
["Jordi","2026-10-21","Esmorzar",4,true]]);
DATA.pagaments_fons = R(["veina","pis","euros","data","concepte","pagat"], [
["Marta","1r 2a",40,"2026-10-01","Quota d'octubre",true],["Jordi","2n 1a",40,"2026-10-02","Quota d'octubre",true],
["Rosa","3r 1a",40,"2026-10-03","Quota d'octubre",true],["Pau","2n 2a",40,"2026-10-15","Quota d'octubre",false],
["Carme","1r 1a",40,"2026-10-19","Quota d'octubre",true],["Marta","1r 2a",25,"2026-10-12","Reparació de l'ascensor",true],
["Rosa","3r 1a",25,"2026-10-13","Reparació de l'ascensor",true],["Jordi","2n 1a",25,"2026-10-30","Reparació de l'ascensor",false],
["Pau","2n 2a",40,"2026-09-14","Quota de setembre",true],["Marta","1r 2a",40,"2026-09-12","Quota de setembre",true],
["Carme","1r 1a",60,"2026-11-10","Pintura del replà",false]]);
DATA.recollides_reciclatge = R(["residu","data","hora","contenidor","kg_previstos","avisat"], [
["Paper","2026-10-08","07:00","blau",120,true],["Envasos","2026-10-09","07:00","groc",85,true],["Orgànica","2026-10-12","20:00","marró",210,true],
["Vidre","2026-10-15","07:30","verd",60,true],["Paper","2026-10-22","07:00","blau",130,false],["Envasos","2026-10-23","07:00","groc",90,false],
["Orgànica","2026-10-20","20:00","marró",200,true],["Rebuig","2026-10-21","20:00","gris",300,true],["Vidre","2026-10-29","07:30","verd",55,false],
["Orgànica","2026-10-27","20:00","marró",215,false],["Paper","2026-11-05","07:00","blau",125,false],["Rebuig","2026-10-14","20:00","gris",310,true]]);
DATA.queixes_soroll = R(["qui_es_queixa","data","motiu","vegades","resolta"], [
["Carme","2026-09-28","Música alta",3,true],["Pau","2026-10-04","Obres",5,true],["Rosa","2026-10-10","Gos que lladra",2,true],
["Marta","2026-10-13","Música alta",1,true],["Pau","2026-10-17","Festa",1,false],["Carme","2026-10-19","Obres",4,false],
["Jordi","2026-10-20","Passes al pis de dalt",2,false],["Rosa","2026-10-15","Música alta",2,false],["Marta","2026-10-18","Festa",1,false],
["Joan","2026-10-06","Obres",6,true],["Pau","2026-10-12","Gos que lladra",3,true]]);

const DESC = {
 favors: "Torna els favors entre veïns: qui el fa, qui el rep, quin favor és, la data, les hores que dura i si ja s'ha fet.",
 reserves_safareig: "Torna les reserves del safareig compartit: la veïna, el dia, la franja del dia, la rentadora (A o B) i els cistells de roba.",
 reserves_terrassa: "Torna les reserves de la terrassa de la teulada: qui la reserva, el dia, el motiu, els convidats i si està confirmada.",
 pagaments_fons: "Torna els pagaments del fons de l'escala: la veïna, el pis, els euros, la data de pagament o venciment, el concepte i si està pagat.",
 recollides_reciclatge: "Torna les recollides de reciclatge: el residu, el dia, l'hora, el color del contenidor, els quilos previstos i si s'ha avisat els veïns.",
 queixes_soroll: "Torna les queixes de soroll: qui es queixa, el dia, el motiu, quantes vegades s'ha repetit el soroll i si s'ha resolt."
};

function tool(q) {
  return (question, props, filt, exp, queries) => {
    const qs = queries || [q];
    const f = filt.split("@").join("." + q);
    const properties = {}; props.forEach(p => { const [n, t] = p.split(":"); properties[n] = TYPES[t]; });
    examples.push({ question, schema: { type: "object", properties, required: Object.keys(properties) }, queries: qs, filter: f });
    checks.push(exp);
  };
}
function noAnswer(question, props) {
  const properties = {}; props.forEach(p => { const [n, t] = p.split(":"); properties[n] = TYPES[t]; });
  examples.push({ question, schema: { type: "object", properties, required: Object.keys(properties) }, queries: [], filter: null });
  checks.push(null);
}
const T = "2026-10-20";

// ---------- 1 favors
{ const e = tool("favors");
const nm = (k, v) => `(.${k} | ascii_downcase) == "${v}"`;
e("Qui va passejar el gos el 8 d'octubre?", ["qui:s"], 'first(@[] | select((.favor | ascii_downcase | contains("gos")) and .data == "2026-10-08")) | {qui: .qui_ho_fa}', {qui:"Jordi"});
e("Quantes hores va durar el cangur de la nena?", ["hores:n"], 'first(@[] | select(.favor | ascii_downcase | contains("cangur de la nena"))) | {hores: .hores}', {hores:3});
e("Quin dia es va arreglar l'endoll?", ["dia:d"], 'first(@[] | select(.favor | ascii_downcase | contains("endoll"))) | {dia: .data}', {dia:"2026-10-19"});
e("A qui va ajudar el Jordi amb el flexo?", ["nom:s"], 'first(@[] | select(.favor | ascii_downcase | contains("flexo"))) | {nom: .qui_ho_rep}', {nom:"Pau"});
e("Ja s'ha fet el favor del paquet?", ["fet:b"], 'first(@[] | select(.favor | ascii_downcase | contains("paquet"))) | {fet: .fet}', {fet:true});
e("Qui s'ocupa del cangur del nen?", ["qui:s"], 'first(@[] | select(.favor | ascii_downcase | contains("cangur del nen"))) | {qui: .qui_ho_fa}', {qui:"Núria"});
e("Persona que rep el favor de portar la nena a l'escola", ["nom:s"], 'first(@[] | select(.favor | ascii_downcase | contains("escola"))) | {nom: .qui_ho_rep}', {nom:"Núria"});
e("Quants favors hi ha apuntats?", ["total:i"], '{total: (@ | length)}', {total:10});
e("Nombre de favors fets pel Pau", ["total:i"], '{total: ([@[] | select((.qui_ho_fa | ascii_downcase) == "pau")] | length)}', {total:2});
e("Quants favors queden per fer?", ["total:i"], '{total: ([@[] | select(.fet == false)] | length)}', {total:3});
e("Quantes vegades ha rebut ajuda la Núria?", ["total:i"], '{total: ([@[] | select((.qui_ho_rep | ascii_downcase) == "núria")] | length)}', {total:3});
e("Quantes hores ha dedicat la Marta als veïns?", ["hores:n"], '{hores: (([@[] | select((.qui_ho_fa | ascii_downcase) == "marta") | .hores] | add) // 0)}', {hores:4});
e("Total d'hores dels favors ja fets", ["hores:n"], '{hores: (([@[] | select(.fet == true) | .hores] | add) // 0)}', {hores:12});
e("De mitjana, quantes hores dura un favor?", ["hores:n"], '{hores: ([@[] | .hores] | add / length)}', {hores:1.9});
e("Quantes hores de favors ha rebut el Jordi?", ["hores:n"], '{hores: (([@[] | select((.qui_ho_rep | ascii_downcase) == "jordi") | .hores] | add) // 0)}', {hores:2});
e("Quins favors encara no s'han fet?", ["favors:a"], '{favors: [@[] | select(.fet == false) | .favor]}', {favors:["Cangur del nen","Passejar el gos","Portar la nena a l'escola"]});
e("Digues qui ha fet algun favor a la Marta", ["noms:a"], '{noms: [@[] | select((.qui_ho_rep | ascii_downcase) == "marta") | .qui_ho_fa]}', {noms:["Núria","Jordi"]});
e("Favors de més de dues hores", ["favors:a"], '{favors: [@[] | select(.hores > 2) | .favor]}', {favors:["Cangur de la nena","Cangur del nen"]});
e("Quins dies ha ajudat el Jordi?", ["dies:a"], '{dies: [@[] | select((.qui_ho_fa | ascii_downcase) == "jordi") | .data]}', {dies:["2026-10-08","2026-10-20","2026-09-25"]});
e("Quin ha estat el favor més llarg?", ["favor:s","hores:n"], '@ | max_by(.hores) | {favor: .favor, hores: .hores}', {favor:"Cangur del nen",hores:4});
e("Quin va ser l'últim favor que es va fer?", ["favor:s","qui:s"], `[@[] | select(.data <= "${T}")] | max_by(.data) | {favor: .favor, qui: .qui_ho_fa}`, {favor:"Recollir un paquet",qui:"Jordi"});
e("Quin és el proper favor pendent?", ["favor:s","qui:s"], `[@[] | select(.fet == false and .data >= "${T}")] | min_by(.data) | {favor: .favor, qui: .qui_ho_fa}`, {favor:"Cangur del nen",qui:"Núria"});
e("Què toca fer avui?", ["favors:a"], `{favors: [@[] | select(.data == "${T}") | .favor]}`, {favors:["Recollir un paquet"]});
e("Quin favor es va fer ahir?", ["favor:s"], 'first(@[] | select(.data == "2026-10-19")) | {favor: .favor}', {favor:"Arreglar l'endoll"});
e("Quantes hores de favors hi ha aquesta setmana?", ["hores:n"], '{hores: (([@[] | select(.data >= "2026-10-19" and .data <= "2026-10-25") | .hores] | add) // 0)}', {hores:7});
e("Quants favors hi ha la setmana que ve?", ["total:i"], '{total: ([@[] | select(.data >= "2026-10-26" and .data <= "2026-11-01")] | length)}', {total:1});
e("Quants favors ha fet la Marta i quantes hores sumen?", ["total:i","hores:n"], '[@[] | select((.qui_ho_fa | ascii_downcase) == "marta")] | {total: length, hores: (map(.hores) | add)}', {total:3,hores:4});
e("A qui va ajudar la Núria el 23 i quantes hores?", ["nom:s","hores:n"], 'first(@[] | select((.qui_ho_fa | ascii_downcase) == "núria" and .data == "2026-10-23")) | {nom: .qui_ho_rep, hores: .hores}', {nom:"Pau",hores:4});
e("Quants favors ha fet la Marta i quantes reserves de terrassa té?", ["favors:i","reserves:i"], '{favors: ([.favors[] | select((.qui_ho_fa | ascii_downcase) == "marta")] | length), reserves: ([.reserves_terrassa[] | select((.qui | ascii_downcase) == "marta")] | length)}', {favors:3,reserves:2}, ["favors","reserves_terrassa"]);
noAnswer("Quant va costar el material per arreglar l'endoll?", ["euros:n"]);
}
// ---------- 2 safareig
{ const e = tool("reserves_safareig");
const v = n => `(.veina | ascii_downcase) == "${n}"`;
e("A quina franja renta la Montse el 24?", ["franja:s"], `first(@[] | select(${v("montse")} and .data == "2026-10-24")) | {franja: .franja}`, {franja:"tarda"});
e("Quina rentadora fa servir l'Albert el 28?", ["rentadora:s"], `first(@[] | select(${v("albert")} and .data == "2026-10-28")) | {rentadora: .maquina}`, {rentadora:"A"});
e("Quan renta el Joan al matí?", ["dia:d"], `first(@[] | select(${v("joan")} and .franja == "matí")) | {dia: .data}`, {dia:"2026-10-22"});
e("Qui renta el 21 a la tarda?", ["veina:s"], 'first(@[] | select(.data == "2026-10-21" and .franja == "tarda")) | {veina: .veina}', {veina:"Carme"});
e("Quants cistells porta la Carme el 16?", ["cistells:i"], `first(@[] | select(${v("carme")} and .data == "2026-10-16")) | {cistells: .cistells}`, {cistells:3});
e("Quina màquina té la Rosa el 2 de novembre?", ["rentadora:s"], `first(@[] | select(${v("rosa")} and .data == "2026-11-02")) | {rentadora: .maquina}`, {rentadora:"B"});
e("Franja de la reserva del 19", ["franja:s"], 'first(@[] | select(.data == "2026-10-19")) | {franja: .franja}', {franja:"vespre"});
e("Quantes reserves hi ha en total?", ["total:i"], '{total: (@ | length)}', {total:11});
e("Quantes vegades ha reservat la Rosa?", ["total:i"], `{total: ([@[] | select(${v("rosa")})] | length)}`, {total:3});
e("Nombre de reserves a la rentadora B", ["total:i"], '{total: ([@[] | select(.maquina == "B")] | length)}', {total:5});
e("Quants cops es renta de matí?", ["total:i"], '{total: ([@[] | select(.franja == "matí")] | length)}', {total:6});
e("Quants cistells ha portat la Carme en total?", ["cistells:i"], `{cistells: (([@[] | select(${v("carme")}) | .cistells] | add) // 0)}`, {cistells:5});
e("Total de cistells de la rentadora A", ["cistells:i"], '{cistells: (([@[] | select(.maquina == "A") | .cistells] | add) // 0)}', {cistells:13});
e("De mitjana, quants cistells hi ha per reserva?", ["cistells:n"], '{cistells: ([@[] | .cistells] | add / length)}', {cistells:23/11});
e("Quants cistells fa en Joan?", ["cistells:i"], `{cistells: (([@[] | select(${v("joan")}) | .cistells] | add) // 0)}`, {cistells:5});
e("Qui renta a la tarda?", ["veines:a"], '{veines: [@[] | select(.franja == "tarda") | .veina]}', {veines:["Joan","Carme","Montse"]});
e("Quins dies renta la Rosa?", ["dies:a"], `{dies: [@[] | select(${v("rosa")}) | .data]}`, {dies:["2026-10-12","2026-10-19","2026-11-02"]});
e("Veïns amb reserves de més de dos cistells", ["veines:a"], '{veines: [@[] | select(.cistells > 2) | .veina]}', {veines:["Carme","Joan","Albert"]});
e("Qui té la rentadora B de vespre?", ["veines:a"], '{veines: [@[] | select(.maquina == "B" and .franja == "vespre") | .veina]}', {veines:["Rosa"]});
e("Qui porta més roba en una reserva?", ["veina:s","cistells:i"], '@ | max_by(.cistells) | {veina: .veina, cistells: .cistells}', {veina:"Joan",cistells:4});
e("Qui va ser l'últim a rentar fins avui?", ["veina:s","franja:s"], `[@[] | select(.data <= "${T}")] | max_by(.data) | {veina: .veina, franja: .franja}`, {veina:"Albert",franja:"matí"});
e("Quan renta la Carme la propera vegada?", ["dia:d"], `[@[] | select(${v("carme")} and .data >= "${T}")] | min_by(.data) | {dia: .data}`, {dia:"2026-10-21"});
e("Qui renta demà?", ["veina:s"], 'first(@[] | select(.data == "2026-10-21")) | {veina: .veina}', {veina:"Carme"});
e("Quantes reserves hi ha aquesta setmana?", ["total:i"], '{total: ([@[] | select(.data >= "2026-10-19" and .data <= "2026-10-25")] | length)}', {total:5});
e("Quants cistells es van rentar la setmana passada?", ["cistells:i"], '{cistells: (([@[] | select(.data >= "2026-10-12" and .data <= "2026-10-18") | .cistells] | add) // 0)}', {cistells:6});
e("Qui ha rentat els últims 7 dies?", ["veines:a"], `{veines: [@[] | select(.data >= "2026-10-14" and .data <= "${T}") | .veina]}`, {veines:["Joan","Carme","Rosa","Albert"]});
e("Quantes reserves té en Joan i quants cistells en total?", ["reserves:i","cistells:i"], `[@[] | select(${v("joan")})] | {reserves: length, cistells: (map(.cistells) | add)}`, {reserves:2,cistells:5});
e("Franja i rentadora de la Montse el 24", ["franja:s","rentadora:s"], `first(@[] | select(${v("montse")} and .data == "2026-10-24")) | {franja: .franja, rentadora: .maquina}`, {franja:"tarda",rentadora:"B"});
e("Quantes reserves de safareig té la Carme i quantes queixes de soroll ha fet?", ["reserves:i","queixes:i"], '{reserves: ([.reserves_safareig[] | select((.veina | ascii_downcase) == "carme")] | length), queixes: ([.queixes_soroll[] | select((.qui_es_queixa | ascii_downcase) == "carme")] | length)}', {reserves:2,queixes:2}, ["reserves_safareig","queixes_soroll"]);
noAnswer("Quant costa fer una rentadora?", ["euros:n"]);
}
// ---------- 3 terrassa
{ const e = tool("reserves_terrassa");
const q = n => `(.qui | ascii_downcase) == "${n}"`;
const m = w => `(.motiu | ascii_downcase | contains("${w}"))`;
e("Qui té la terrassa per la castanyada?", ["qui:s"], `first(@[] | select(${m("castanyada")})) | {qui: .qui}`, {qui:"Laia"});
e("Quanta gent ve a la calçotada?", ["convidats:i"], `first(@[] | select(${m("calçotada")})) | {convidats: .convidats}`, {convidats:15});
e("Quin dia és el sopar de l'Oriol?", ["dia:d"], `first(@[] | select(${q("oriol")} and ${m("sopar")})) | {dia: .data}`, {dia:"2026-10-17"});
e("Està confirmada la festa de Halloween?", ["confirmada:b"], `first(@[] | select(${m("halloween")})) | {confirmada: .confirmada}`, {confirmada:false});
e("Per què ha reservat la terrassa el Jordi?", ["motiu:s"], `first(@[] | select(${q("jordi")})) | {motiu: .motiu}`, {motiu:"Esmorzar"});
e("Dia de la reunió de veïns", ["dia:d"], `first(@[] | select(${m("reunió")})) | {dia: .data}`, {dia:"2026-10-20"});
e("Quants convidats té la Marta el 7 de novembre?", ["convidats:i"], `first(@[] | select(${q("marta")} and .data == "2026-11-07")) | {convidats: .convidats}`, {convidats:7});
e("Quantes reserves hi ha?", ["total:i"], '{total: (@ | length)}', {total:10});
e("Quants cops ha reservat la Laia?", ["total:i"], `{total: ([@[] | select(${q("laia")})] | length)}`, {total:2});
e("Nombre de reserves sense confirmar", ["total:i"], '{total: ([@[] | select(.confirmada == false)] | length)}', {total:2});
e("Quants aniversaris hi ha apuntats?", ["total:i"], `{total: ([@[] | select(${m("aniversari")})] | length)}`, {total:2});
e("Quanta gent porta la Marta en total?", ["convidats:i"], `{convidats: (([@[] | select(${q("marta")}) | .convidats] | add) // 0)}`, {convidats:22});
e("De mitjana, quants convidats té cada reserva?", ["convidats:n"], '{convidats: ([@[] | .convidats] | add / length)}', {convidats:10.9});
e("Total de convidats de les reserves confirmades", ["convidats:i"], '{convidats: (([@[] | select(.confirmada == true) | .convidats] | add) // 0)}', {convidats:84});
e("Quants convidats porta la Laia en total?", ["convidats:i"], `{convidats: (([@[] | select(${q("laia")}) | .convidats] | add) // 0)}`, {convidats:18});
e("Qui té reserves per confirmar?", ["noms:a"], '{noms: [@[] | select(.confirmada == false) | .qui]}', {noms:["Pere","Marta"]});
e("Quins motius té el Pere?", ["motius:a"], `{motius: [@[] | select(${q("pere")}) | .motiu]}`, {motius:["Aniversari","Festa de Halloween"]});
e("Dates de les reserves de més de deu convidats", ["dies:a"], '{dies: [@[] | select(.convidats > 10) | .data]}', {dies:["2026-09-26","2026-10-10","2026-10-20","2026-10-31"]});
e("Quins dies puja l'Oriol?", ["dies:a"], `{dies: [@[] | select(${q("oriol")}) | .data]}`, {dies:["2026-10-17","2026-11-14"]});
e("Quina és la reserva amb més gent?", ["motiu:s","convidats:i"], '@ | max_by(.convidats) | {motiu: .motiu, convidats: .convidats}', {motiu:"Reunió de veïns",convidats:20});
e("Qui va ser l'últim a fer servir la terrassa?", ["qui:s","motiu:s"], `[@[] | select(.data <= "${T}")] | max_by(.data) | {qui: .qui, motiu: .motiu}`, {qui:"Montse",motiu:"Reunió de veïns"});
e("Quan és el proper sopar?", ["dia:d"], `[@[] | select(${m("sopar")} and .data >= "${T}")] | min_by(.data) | {dia: .data}`, {dia:"2026-11-07"});
e("Qui té la terrassa avui?", ["qui:s"], `first(@[] | select(.data == "${T}")) | {qui: .qui}`, {qui:"Montse"});
e("Què hi ha demà a la terrassa?", ["motiu:s"], 'first(@[] | select(.data == "2026-10-21")) | {motiu: .motiu}', {motiu:"Esmorzar"});
e("Quantes reserves hi ha aquesta setmana?", ["total:i"], '{total: ([@[] | select(.data >= "2026-10-19" and .data <= "2026-10-25")] | length)}', {total:3});
e("Quanta gent ha vingut els últims 7 dies?", ["convidats:i"], `{convidats: (([@[] | select(.data >= "2026-10-14" and .data <= "${T}") | .convidats] | add) // 0)}`, {convidats:26});
e("Qui ha reservat per Halloween i quanta gent hi va?", ["qui:s","convidats:i"], `first(@[] | select(${m("halloween")})) | {qui: .qui, convidats: .convidats}`, {qui:"Pere",convidats:18});
e("Quantes reserves té el Pere i quants convidats sumen?", ["reserves:i","convidats:i"], `[@[] | select(${q("pere")})] | {reserves: length, convidats: (map(.convidats) | add)}`, {reserves:2,convidats:30});
e("Quants euros ha pagat la Marta al fons i quantes vegades ha reservat la terrassa?", ["euros:n","reserves:i"], '{euros: (([.pagaments_fons[] | select((.veina | ascii_downcase) == "marta" and .pagat == true) | .euros] | add) // 0), reserves: ([.reserves_terrassa[] | select((.qui | ascii_downcase) == "marta")] | length)}', {euros:105,reserves:2}, ["pagaments_fons","reserves_terrassa"]);
noAnswer("Quant costa llogar la terrassa?", ["euros:n"]);
}
// ---------- 4 fons
{ const e = tool("pagaments_fons");
const v = n => `(.veina | ascii_downcase) == "${n}"`;
const c = w => `(.concepte | ascii_downcase | contains("${w}"))`;
e("Quants euros va pagar la Rosa per l'ascensor?", ["euros:n"], `first(@[] | select(${v("rosa")} and ${c("ascensor")})) | {euros: .euros}`, {euros:25});
e("En quin pis viu en Pau?", ["pis:s"], `first(@[] | select(${v("pau")})) | {pis: .pis}`, {pis:"2n 2a"});
e("Ha pagat ja la Carme la pintura del replà?", ["pagat:b"], `first(@[] | select(${v("carme")} and ${c("pintura")})) | {pagat: .pagat}`, {pagat:false});
e("Quan va pagar en Jordi la quota d'octubre?", ["dia:d"], `first(@[] | select(${v("jordi")} and ${c("octubre")})) | {dia: .data}`, {dia:"2026-10-02"});
e("Import de la pintura del replà", ["euros:n"], `first(@[] | select(${c("pintura")})) | {euros: .euros}`, {euros:60});
e("Qui viu al 3r 1a?", ["nom:s"], 'first(@[] | select(.pis == "3r 1a")) | {nom: .veina}', {nom:"Rosa"});
e("De què era el pagament de la Marta del 12 d'octubre?", ["concepte:s"], `first(@[] | select(${v("marta")} and .data == "2026-10-12")) | {concepte: .concepte}`, {concepte:"Reparació de l'ascensor"});
e("Quants pagaments hi ha apuntats?", ["total:i"], '{total: (@ | length)}', {total:11});
e("Quants pagaments falten per fer?", ["total:i"], '{total: ([@[] | select(.pagat == false)] | length)}', {total:3});
e("Nombre de quotes d'octubre ja pagades", ["total:i"], `{total: ([@[] | select(${c("octubre")} and .pagat == true)] | length)}`, {total:4});
e("Quants pagaments ha fet la Marta?", ["total:i"], `{total: ([@[] | select(${v("marta")} and .pagat == true)] | length)}`, {total:3});
e("Quants diners ha posat la Marta al fons?", ["euros:n"], `{euros: (([@[] | select(${v("marta")} and .pagat == true) | .euros] | add) // 0)}`, {euros:105});
e("Total d'euros pendents de cobrar", ["euros:n"], '{euros: (([@[] | select(.pagat == false) | .euros] | add) // 0)}', {euros:125});
e("De mitjana, quant val un pagament?", ["euros:n"], '{euros: ([@[] | .euros] | add / length)}', {euros:415/11});
e("Quant s'ha recaptat en total?", ["euros:n"], '{euros: (([@[] | select(.pagat == true) | .euros] | add) // 0)}', {euros:290});
e("Qui encara no ha pagat?", ["noms:a"], '{noms: [@[] | select(.pagat == false) | .veina]}', {noms:["Pau","Jordi","Carme"]});
e("Per quins conceptes ha pagat la Rosa?", ["conceptes:a"], `{conceptes: [@[] | select(${v("rosa")} and .pagat == true) | .concepte]}`, {conceptes:["Quota d'octubre","Reparació de l'ascensor"]});
e("Veïns que han pagat més de trenta euros", ["noms:a"], '{noms: ([@[] | select(.euros > 30 and .pagat == true) | .veina] | unique)}', {noms:["Carme","Jordi","Marta","Pau","Rosa"]});
e("Quins pisos van pagar la quota de setembre?", ["pisos:a"], `{pisos: [@[] | select(${c("setembre")} and .pagat == true) | .pis]}`, {pisos:["2n 2a","1r 2a"]});
e("Quin és el pagament més gran?", ["veina:s","euros:n"], '@ | max_by(.euros) | {veina: .veina, euros: .euros}', {veina:"Carme",euros:60});
e("Qui va pagar l'últim?", ["veina:s","euros:n"], `[@[] | select(.pagat == true and .data <= "${T}")] | max_by(.data) | {veina: .veina, euros: .euros}`, {veina:"Carme",euros:40});
e("Quin és el següent pagament que toca a partir d'avui?", ["veina:s","dia:d"], `[@[] | select(.pagat == false and .data >= "${T}")] | min_by(.data) | {veina: .veina, dia: .data}`, {veina:"Jordi",dia:"2026-10-30"});
e("Total d'euros pagats per la Marta aquest mes", ["euros:n"], `{euros: (([@[] | select(${v("marta")} and .pagat == true and .data >= "2026-10-01" and .data <= "2026-10-31") | .euros] | add) // 0)}`, {euros:65});
e("Quants pagaments s'han fet la setmana passada?", ["total:i"], '{total: ([@[] | select(.pagat == true and .data >= "2026-10-12" and .data <= "2026-10-18")] | length)}', {total:2});
e("Qui ha de pagar la setmana que ve?", ["noms:a"], '{noms: [@[] | select(.pagat == false and .data >= "2026-10-26" and .data <= "2026-11-01") | .veina]}', {noms:["Jordi"]});
e("Qui va pagar ahir?", ["nom:s"], 'first(@[] | select(.pagat == true and .data == "2026-10-19")) | {nom: .veina}', {nom:"Carme"});
e("Quants pagaments ha fet la Marta i quant en total?", ["pagaments:i","euros:n"], `[@[] | select(${v("marta")} and .pagat == true)] | {pagaments: length, euros: (map(.euros) | add)}`, {pagaments:3,euros:105});
e("Qui paga la pintura del replà i quant?", ["nom:s","euros:n"], `first(@[] | select(${c("pintura")})) | {nom: .veina, euros: .euros}`, {nom:"Carme",euros:60});
e("Quants euros ha pagat en Pau i quantes queixes de soroll ha fet?", ["euros:n","queixes:i"], '{euros: (([.pagaments_fons[] | select((.veina | ascii_downcase) == "pau" and .pagat == true) | .euros] | add) // 0), queixes: ([.queixes_soroll[] | select((.qui_es_queixa | ascii_downcase) == "pau")] | length)}', {euros:40,queixes:3}, ["pagaments_fons","queixes_soroll"]);
noAnswer("Quant hi ha ara al compte de la comunitat?", ["euros:n"]);
}
// ---------- 5 reciclatge
{ const e = tool("recollides_reciclatge");
const r = w => `(.residu | ascii_downcase) == "${w}"`;
e("A quina hora passen pel vidre?", ["hora:s"], `first(@[] | select(${r("vidre")})) | {hora: .hora}`, {hora:"07:30"});
e("De quin color és el contenidor del paper?", ["color:s"], `first(@[] | select(${r("paper")})) | {color: .contenidor}`, {color:"blau"});
e("Ja han avisat de la recollida d'envasos del 23?", ["avisat:b"], `first(@[] | select(${r("envasos")} and .data == "2026-10-23")) | {avisat: .avisat}`, {avisat:false});
e("Què recullen el 21?", ["residu:s"], 'first(@[] | select(.data == "2026-10-21")) | {residu: .residu}', {residu:"Rebuig"});
e("A quina hora passen el 21?", ["hora:s"], 'first(@[] | select(.data == "2026-10-21")) | {hora: .hora}', {hora:"20:00"});
e("Contenidor del rebuig", ["color:s"], `first(@[] | select(${r("rebuig")})) | {color: .contenidor}`, {color:"gris"});
e("Què passen a recollir el 29 d'octubre?", ["residu:s"], 'first(@[] | select(.data == "2026-10-29")) | {residu: .residu}', {residu:"Vidre"});
e("Quantes recollides hi ha en total?", ["total:i"], '{total: (@ | length)}', {total:12});
e("Quantes vegades passen pel paper?", ["total:i"], `{total: ([@[] | select(${r("paper")})] | length)}`, {total:3});
e("Nombre de recollides no avisades", ["total:i"], '{total: ([@[] | select(.avisat == false)] | length)}', {total:5});
e("Quantes recollides hi ha al matí?", ["total:i"], '{total: ([@[] | select(.hora < "12:00")] | length)}', {total:7});
e("Quants quilos de paper es preveuen?", ["quilos:i"], `{quilos: (([@[] | select(${r("paper")}) | .kg_previstos] | add) // 0)}`, {quilos:375});
e("Total de quilos de vidre", ["quilos:i"], `{quilos: (([@[] | select(${r("vidre")}) | .kg_previstos] | add) // 0)}`, {quilos:115});
e("Quin pes mitjà té una recollida d'orgànica?", ["quilos:n"], `{quilos: ([@[] | select(${r("orgànica")}) | .kg_previstos] | add / length)}`, {quilos:625/3});
e("Quants quilos es preveuen en total?", ["quilos:i"], '{quilos: ([@[] | .kg_previstos] | add)}', {quilos:1900});
e("Quins residus no s'han avisat encara?", ["residus:a"], '{residus: ([@[] | select(.avisat == false) | .residu] | unique)}', {residus:["Envasos","Orgànica","Paper","Vidre"]});
e("Quins dies passen pel paper?", ["dies:a"], `{dies: [@[] | select(${r("paper")}) | .data]}`, {dies:["2026-10-08","2026-10-22","2026-11-05"]});
e("Residus de les recollides de més de 200 quilos", ["residus:a"], '{residus: ([@[] | select(.kg_previstos > 200) | .residu] | unique)}', {residus:["Orgànica","Rebuig"]});
e("Quins contenidors es buiden de nit?", ["contenidors:a"], '{contenidors: ([@[] | select(.hora >= "20:00") | .contenidor] | unique)}', {contenidors:["gris","marró"]});
e("Quina recollida és la més pesada?", ["residu:s","quilos:i"], '@ | max_by(.kg_previstos) | {residu: .residu, quilos: .kg_previstos}', {residu:"Rebuig",quilos:310});
e("Quina va ser l'última recollida fins avui?", ["residu:s","dia:d"], `[@[] | select(.data <= "${T}")] | max_by(.data) | {residu: .residu, dia: .data}`, {residu:"Orgànica",dia:"2026-10-20"});
e("Quan passen pel vidre la propera vegada?", ["dia:d"], `[@[] | select(${r("vidre")} and .data >= "${T}")] | min_by(.data) | {dia: .data}`, {dia:"2026-10-29"});
e("Què recullen avui?", ["residu:s"], `first(@[] | select(.data == "${T}")) | {residu: .residu}`, {residu:"Orgànica"});
e("Què passen a recollir demà?", ["residu:s"], 'first(@[] | select(.data == "2026-10-21")) | {residu: .residu}', {residu:"Rebuig"});
e("Quantes recollides hi ha aquesta setmana?", ["total:i"], '{total: ([@[] | select(.data >= "2026-10-19" and .data <= "2026-10-25")] | length)}', {total:4});
e("Quants quilos es van recollir la setmana passada?", ["quilos:i"], '{quilos: (([@[] | select(.data >= "2026-10-12" and .data <= "2026-10-18") | .kg_previstos] | add) // 0)}', {quilos:580});
e("A quina hora i en quin contenidor passen els envasos?", ["hora:s","color:s"], `first(@[] | select(${r("envasos")})) | {hora: .hora, color: .contenidor}`, {hora:"07:00",color:"groc"});
e("Nombre de recollides de paper i el seu pes total", ["recollides:i","quilos:i"], `[@[] | select(${r("paper")})] | {recollides: length, quilos: (map(.kg_previstos) | add)}`, {recollides:3,quilos:375});
e("Quantes recollides hi ha aquest mes i quantes queixes de soroll?", ["recollides:i","queixes:i"], '{recollides: ([.recollides_reciclatge[] | select(.data >= "2026-10-01" and .data <= "2026-10-31")] | length), queixes: ([.queixes_soroll[] | select(.data >= "2026-10-01" and .data <= "2026-10-31")] | length)}', {recollides:11,queixes:10}, ["recollides_reciclatge","queixes_soroll"]);
noAnswer("Qui és el conductor del camió del vidre?", ["nom:s"]);
}
// ---------- 6 queixes
{ const e = tool("queixes_soroll");
const q = n => `(.qui_es_queixa | ascii_downcase) == "${n}"`;
const m = w => `(.motiu | ascii_downcase | contains("${w}"))`;
e("De què es queixa en Jordi?", ["motiu:s"], `first(@[] | select(${q("jordi")})) | {motiu: .motiu}`, {motiu:"Passes al pis de dalt"});
e("Quants cops ha passat el soroll de les obres de la Carme?", ["cops:i"], `first(@[] | select(${q("carme")} and ${m("obres")})) | {cops: .vegades}`, {cops:4});
e("Ja s'ha resolt la queixa del Jordi?", ["resolta:b"], `first(@[] | select(${q("jordi")})) | {resolta: .resolta}`, {resolta:false});
e("Quan es va queixar la Rosa del gos?", ["dia:d"], `first(@[] | select(${q("rosa")} and ${m("gos")})) | {dia: .data}`, {dia:"2026-10-10"});
e("Qui es va queixar de la festa el 18?", ["nom:s"], `first(@[] | select(${m("festa")} and .data == "2026-10-18")) | {nom: .qui_es_queixa}`, {nom:"Marta"});
e("Motiu de la queixa del 6 d'octubre", ["motiu:s"], 'first(@[] | select(.data == "2026-10-06")) | {motiu: .motiu}', {motiu:"Obres"});
e("Quin motiu tenia la queixa de la Marta del 13?", ["motiu:s"], `first(@[] | select(${q("marta")} and .data == "2026-10-13")) | {motiu: .motiu}`, {motiu:"Música alta"});
e("Quantes queixes hi ha?", ["total:i"], '{total: (@ | length)}', {total:11});
e("Quantes queixes ha fet en Pau?", ["total:i"], `{total: ([@[] | select(${q("pau")})] | length)}`, {total:3});
e("Nombre de queixes per resoldre", ["total:i"], '{total: ([@[] | select(.resolta == false)] | length)}', {total:5});
e("Quantes queixes són per obres?", ["total:i"], `{total: ([@[] | select(${m("obres")})] | length)}`, {total:3});
e("Quants cops ha sonat el soroll de les obres?", ["cops:i"], `{cops: (([@[] | select(${m("obres")}) | .vegades] | add) // 0)}`, {cops:15});
e("Quants cops s'ha repetit el soroll de la Rosa?", ["cops:i"], `{cops: (([@[] | select(${q("rosa")}) | .vegades] | add) // 0)}`, {cops:4});
e("De mitjana, quants cops es repeteix un soroll?", ["cops:n"], '{cops: ([@[] | .vegades] | add / length)}', {cops:30/11});
e("Total de repeticions de les queixes pendents", ["cops:i"], '{cops: (([@[] | select(.resolta == false) | .vegades] | add) // 0)}', {cops:10});
e("Qui té queixes sense resoldre?", ["noms:a"], '{noms: ([@[] | select(.resolta == false) | .qui_es_queixa] | unique)}', {noms:["Carme","Jordi","Marta","Pau","Rosa"]});
e("De què s'ha queixat el Pau?", ["motius:a"], `{motius: [@[] | select(${q("pau")}) | .motiu]}`, {motius:["Obres","Festa","Gos que lladra"]});
e("Dates de les queixes per música alta", ["dies:a"], `{dies: [@[] | select(${m("música")}) | .data]}`, {dies:["2026-09-28","2026-10-13","2026-10-15"]});
e("Qui s'ha queixat més de dues vegades del mateix soroll?", ["noms:a"], '{noms: ([@[] | select(.vegades > 2) | .qui_es_queixa] | unique)}', {noms:["Carme","Joan","Pau"]});
e("Quina queixa és la que més es repeteix?", ["nom:s","motiu:s"], '@ | max_by(.vegades) | {nom: .qui_es_queixa, motiu: .motiu}', {nom:"Joan",motiu:"Obres"});
e("Quina és l'última queixa?", ["nom:s","motiu:s"], `[@[] | select(.data <= "${T}")] | max_by(.data) | {nom: .qui_es_queixa, motiu: .motiu}`, {nom:"Jordi",motiu:"Passes al pis de dalt"});
e("Data de la queixa més antiga", ["dia:d"], '@ | min_by(.data) | {dia: .data}', {dia:"2026-09-28"});
e("Qui s'ha queixat avui?", ["nom:s"], `first(@[] | select(.data == "${T}")) | {nom: .qui_es_queixa}`, {nom:"Jordi"});
e("De què es queixaven ahir?", ["motiu:s"], 'first(@[] | select(.data == "2026-10-19")) | {motiu: .motiu}', {motiu:"Obres"});
e("Quantes queixes hi ha aquesta setmana?", ["total:i"], '{total: ([@[] | select(.data >= "2026-10-19" and .data <= "2026-10-25")] | length)}', {total:2});
e("Qui s'ha queixat els últims 7 dies?", ["noms:a"], `{noms: [@[] | select(.data >= "2026-10-14" and .data <= "${T}") | .qui_es_queixa]}`, {noms:["Pau","Carme","Jordi","Rosa","Marta"]});
e("Quantes queixes té la Carme i quantes sense resoldre?", ["total:i","pendents:i"], `[@[] | select(${q("carme")})] | {total: length, pendents: ([.[] | select(.resolta == false)] | length)}`, {total:2,pendents:1});
e("Quantes queixes hi ha i quantes s'han resolt?", ["total:i","resoltes:i"], '{total: (@ | length), resoltes: ([@[] | select(.resolta == true)] | length)}', {total:11,resoltes:6});
e("Quantes queixes ha fet la Rosa i quantes reserves de safareig té?", ["queixes:i","reserves:i"], '{queixes: ([.queixes_soroll[] | select((.qui_es_queixa | ascii_downcase) == "rosa")] | length), reserves: ([.reserves_safareig[] | select((.veina | ascii_downcase) == "rosa")] | length)}', {queixes:2,reserves:3}, ["queixes_soroll","reserves_safareig"]);
noAnswer("Quina multa van posar al veí del soroll?", ["euros:n"]);
}

// ---------- verify
const tools = [
 ["Intercanvi de favors","favors"],["Safareig de l'escala","reserves_safareig"],["Terrassa de la teulada","reserves_terrassa"],
 ["Fons de l'escala","pagaments_fons"],["Reciclatge del barri","recollides_reciclatge"],["Queixes de soroll","queixes_soroll"]];
const keep = [], log = [];
let dropped = 0;
examples.forEach((ex, idx) => {
  const exp = checks[idx];
  if (ex.filter === null) { keep.push(ex); return; }
  const input = {}; ex.queries.forEach(q => input[q] = DATA[q]);
  let out;
  try { out = JSON.parse(execFileSync("jq", ["-c", ex.filter], { input: JSON.stringify(input) }).toString()); }
  catch (err) { log.push(`FAIL jq #${idx} ${ex.question}`); dropped++; return; }
  const props = Object.keys(ex.schema.properties);
  let ok = out && typeof out === "object" && JSON.stringify(Object.keys(out).sort()) === JSON.stringify([...props].sort());
  if (ok) for (const p of props) {
    const t = ex.schema.properties[p], v = out[p];
    if (v === null || v === undefined) ok = false;
    else if (t.type === "integer" && !Number.isInteger(v)) ok = false;
    else if (t.type === "number" && typeof v !== "number") ok = false;
    else if (t.type === "string" && typeof v !== "string") ok = false;
    else if (t.type === "boolean" && typeof v !== "boolean") ok = false;
    else if (t.type === "array" && !Array.isArray(v)) ok = false;
    const e = exp[p];
    if (typeof e === "number") { if (Math.abs(v - e) > 1e-9) ok = false; }
    else if (JSON.stringify(v) !== JSON.stringify(e)) ok = false;
  }
  if (!ok) { log.push(`MISMATCH #${idx} ${ex.question} => ${JSON.stringify(out)} expected ${JSON.stringify(exp)}`); dropped++; return; }
  keep.push(ex);
});
const out = { date: DATE, tools: tools.map(([name, q]) => ({ name, queries: [{ name: q, description: DESC[q], records: DATA[q] }] })), examples: keep };
fs.writeFileSync(__dirname + "/t21.json", JSON.stringify(out, null, 1));
fs.writeFileSync(__dirname + "/t21_report.txt", log.join("\n") + `\nkept ${keep.length} dropped ${dropped} total ${examples.length}\n`);
console.log(log.join("\n")); console.log(`kept ${keep.length} dropped ${dropped} total ${examples.length}`);
