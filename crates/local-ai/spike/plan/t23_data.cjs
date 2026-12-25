const Q = {
A: "autoritzacions_sortides", C: "calendari_sortides", B: "aniversaris_classe",
L: "lectures_repte", P: "projectes_fira", X: "assajos_fira",
R: "parades_bus", V: "avisos_bus", O: "objectes_perduts",
};
const rec = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

const data = {};
data.A = rec(["alumne","curs","excursio","autoritzat","euros","data_limit"], [
 ["Laia Puig","3r A","Museu de la Ciència",true,8,"2026-11-27"],
 ["Biel Serra","3r A","Museu de la Ciència",true,8,"2026-11-27"],
 ["Nora Vidal","3r B","Museu de la Ciència",false,8,"2026-11-27"],
 ["Marc Soler","4t A","Granja Cal Rull",true,12,"2026-12-11"],
 ["Júlia Ferrer","4t A","Granja Cal Rull",false,12,"2026-12-11"],
 ["Pol Roca","4t B","Granja Cal Rull",true,12,"2026-12-11"],
 ["Aina Mas","5è A","Colònia a la Garrotxa",true,95,"2026-12-18"],
 ["Arnau Pons","5è A","Colònia a la Garrotxa",false,95,"2026-12-18"],
 ["Clàudia Bosch","5è B","Colònia a la Garrotxa",true,95,"2026-12-18"],
 ["Èric Camps","5è B","Colònia a la Garrotxa",true,95,"2026-12-18"],
]);
data.C = rec(["excursio","data","hora_sortida","professora"], [
 ["Museu de la Ciència","2026-12-02","08:30","Montse Ribas"],
 ["Granja Cal Rull","2026-12-15","09:00","Carles Nogué"],
 ["Colònia a la Garrotxa","2027-01-11","09:30","Elena Prat"],
 ["Teatre de Sabadell","2026-12-09","10:00","Montse Ribas"],
 ["Visita a la biblioteca","2026-12-10","11:00","Carles Nogué"],
 ["Sortida al bosc","2026-11-20","09:15","Elena Prat"],
]);
data.B = rec(["nom","data","qui_porta_pastis","sabor","celebrat","convidats"], [
 ["Mireia Oliver","2026-11-12","Sandra","xocolata",true,22],
 ["Ferran Gil","2026-11-25","Jordi","llimona",true,18],
 ["Anna Torres","2026-12-03","Núria","nata",true,20],
 ["Oriol Bagés","2026-12-09","Jordi","xocolata",false,25],
 ["Mar Casals","2026-12-10","Pere","maduixa",false,15],
 ["Quim Ros","2026-12-15","Sandra","galetes",false,19],
 ["Sara Vila","2026-12-21","Núria","xocolata",false,24],
 ["Dani Mas","2026-12-30","Pere","llimona",false,16],
 ["Berta Font","2027-01-08","Jordi","nata",false,21],
 ["Joel Costa","2027-01-15","Sandra","maduixa",false,17],
]);
data.L = rec(["alumne","llibre","pagines","data_acabat","valoracio"], [
 ["Anna Torres","El gat que llegia",120,"2026-11-05",4],
 ["Anna Torres","Les bruixes",200,"2026-11-28",5],
 ["Oriol Bagés","Manolito Gafotas",150,"2026-11-18",3],
 ["Mar Casals","La Maria i el drac",90,"2026-12-01",5],
 ["Mar Casals","Pere Prims",110,"2026-12-07",4],
 ["Quim Ros","Les bruixes",200,"2026-12-04",4],
 ["Sara Vila","El petit príncep",96,"2026-12-08",5],
 ["Mireia Oliver","La Maria i el drac",90,"2026-11-22",3],
 ["Mireia Oliver","Manolito Gafotas",150,"2026-12-09",4],
 ["Ferran Gil","El gat que llegia",120,"2026-12-02",2],
 ["Dani Mas","El petit príncep",96,"2026-11-12",4],
]);
data.P = rec(["titol","autors","tema","data_presentacio","vots","llest"], [
 ["Volcà de bicarbonat",["Anna Torres","Mar Casals"],"química","2026-12-16",14,true],
 ["Cotxe de globus",["Oriol Bagés"],"física","2026-12-16",9,true],
 ["El cicle de l'aigua",["Sara Vila","Dani Mas"],"natura","2026-12-17",21,true],
 ["Llum amb patates",["Quim Ros","Berta Font"],"física","2026-12-17",17,false],
 ["Plantes sense terra",["Mireia Oliver"],"biologia","2026-12-16",11,false],
 ["Cristalls de sal",["Ferran Gil","Joel Costa"],"química","2026-12-18",8,true],
 ["Hotel d'insectes",["Laia Puig","Biel Serra","Nora Vidal"],"biologia","2026-12-17",25,true],
 ["Aigua neta amb filtres",["Aina Mas","Èric Camps"],"química","2026-12-18",19,false],
 ["Terratrèmol de maqueta",["Pol Roca"],"física","2026-12-16",13,true],
]);
data.X = rec(["data","projecte","responsable","durada_minuts"], [
 ["2026-11-26","Volcà de bicarbonat","Montse Ribas",20],
 ["2026-12-02","Cotxe de globus","Carles Nogué",15],
 ["2026-12-08","El cicle de l'aigua","Montse Ribas",25],
 ["2026-12-09","Llum amb patates","Elena Prat",30],
 ["2026-12-10","Hotel d'insectes","Carles Nogué",20],
 ["2026-12-14","Cristalls de sal","Elena Prat",15],
]);
data.R = rec(["parada","ruta","hora","nens_pugen","coberta"], [
 ["Plaça Major","Ruta A","07:40",6,true],
 ["Carrer del Carme","Ruta A","07:48",4,false],
 ["Ambulatori","Ruta A","07:55",5,true],
 ["Pont Vell","Ruta B","07:35",3,false],
 ["Biblioteca","Ruta B","07:45",7,true],
 ["Farmàcia Roca","Ruta B","07:52",2,false],
 ["Camp de Futbol","Ruta C","07:42",8,true],
 ["Carrer Nou","Ruta C","07:50",5,false],
 ["Mercat","Ruta C","07:58",4,true],
]);
data.V = rec(["data","ruta","tipus","minuts","conductor"], [
 ["2026-11-18","Ruta A","retard",10,"Josep Mas"],
 ["2026-11-30","Ruta B","retard",15,"Maria Vives"],
 ["2026-12-02","Ruta C","avaria",25,"Toni Roig"],
 ["2026-12-04","Ruta A","retard",5,"Josep Mas"],
 ["2026-12-07","Ruta B","canvi de parada",0,"Maria Vives"],
 ["2026-12-08","Ruta C","retard",12,"Toni Roig"],
 ["2026-12-09","Ruta A","retard",8,"Josep Mas"],
 ["2026-12-14","Ruta C","canvi de parada",0,"Toni Roig"],
]);
data.O = rec(["objecte","lloc","data_trobat","trobat_per","reclamat","valor_euros"], [
 ["Jersei blau","Pati","2026-11-20","Montse Ribas",true,20],
 ["Ampolla d'aigua","Gimnàs","2026-11-27","Carles Nogué",false,6],
 ["Bufanda vermella","Ruta B","2026-12-01","Maria Vives",true,12],
 ["Estoig de colors","Aula 3r A","2026-12-02","Montse Ribas",false,10],
 ["Guants negres","Pati","2026-12-03","Elena Prat",false,8],
 ["Motxilla verda","Ruta A","2026-12-04","Josep Mas",true,35],
 ["Gorra de l'escola","Gimnàs","2026-12-07","Carles Nogué",false,7],
 ["Rellotge digital","Menjador","2026-12-08","Elena Prat",false,25],
 ["Bossa d'esport","Ruta C","2026-12-09","Toni Roig",false,18],
 ["Abric gris","Pati","2026-12-09","Montse Ribas",false,30],
]);

const desc = {
 A: "Torna cada autorització de sortida: nom de l'alumne, curs, excursió, si està autoritzat, euros a pagar i data límit.",
 C: "Torna les sortides del calendari: nom de l'excursió, data, hora de sortida i professora responsable.",
 B: "Torna els aniversaris de la classe: nom, data, qui porta el pastís, sabor, si ja s'ha celebrat i nombre de convidats.",
 L: "Torna els llibres llegits al repte: alumne, títol del llibre, pàgines, data d'acabament i valoració de l'1 al 5.",
 P: "Torna els projectes de la fira de ciències: títol, autors, tema, data de presentació, vots rebuts i si està llest.",
 X: "Torna els assajos de la fira: data, projecte, professor responsable i durada en minuts.",
 R: "Torna les parades del bus escolar: nom de la parada, ruta, hora de recollida, nens que hi pugen i si té coberta.",
 V: "Torna els avisos del bus escolar: data, ruta, tipus d'avís, minuts d'endarreriment i conductor.",
 O: "Torna els objectes perduts: objecte, lloc, data en què es va trobar, qui el va trobar, si s'ha reclamat i valor aproximat en euros.",
};
const tools = [
 ["Permisos de sortides", ["A","C"]],
 ["Aniversaris de classe", ["B"]],
 ["Repte de lectura", ["L"]],
 ["Fira de ciències", ["P","X"]],
 ["Autobús escolar", ["R","V"]],
 ["Objectes perduts", ["O"]],
];
module.exports = { Q, data, desc, tools };
