const M = ["Marta","Pau","Joan","Núria"];
const rec = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k,i)=>[k,r[i]])));

const reserves_cotxe = rec(["qui","data","hora","hores","destinacio","km"],[
 ["Marta","2027-02-09","08:00",3,"Girona",120],
 ["Pau","2027-02-20","10:00",5,"Vic",90],
 ["Jordi","2027-03-02","17:30",2,"Mataró",60],
 ["Marta","2027-03-10","09:00",4,"Sabadell",70],
 ["Núria","2027-03-13","11:00",6,"Tarragona",210],
 ["Pau","2027-03-15","18:00",2,"Granollers",40],
 ["Joan","2027-03-16","07:30",3,"Manresa",110],
 ["Núria","2027-03-18","15:00",2,"Terrassa",50],
 ["Jordi","2027-03-20","09:30",8,"Lleida",320],
 ["Marta","2027-03-27","10:00",5,"Cardona",180],
 ["Pau","2027-04-03","08:30",4,"Igualada",130],
 ["Joan","2027-04-12","16:00",3,"Badalona",45]]);

const torns_escola = rec(["data","qui_condueix","nens","places_lliures","sortida"],[
 ["2027-02-16","Laia",["Arnau","Mia"],2,"08:10"],
 ["2027-02-23","Pau",["Biel","Mia","Aina"],1,"08:15"],
 ["2027-03-02","Marta",["Arnau","Pol"],2,"08:05"],
 ["2027-03-09","Núria",["Aina","Pol","Biel"],1,"08:10"],
 ["2027-03-12","Laia",["Mia","Arnau"],2,"08:10"],
 ["2027-03-15","Pau",["Biel","Aina","Pol"],1,"08:15"],
 ["2027-03-16","Marta",["Arnau","Pol","Mia"],1,"08:05"],
 ["2027-03-17","Núria",["Aina","Biel"],2,"08:10"],
 ["2027-03-19","Laia",["Mia","Pol"],2,"08:10"],
 ["2027-03-23","Pau",["Arnau","Biel","Aina"],1,"08:15"],
 ["2027-03-30","Marta",["Pol","Mia"],2,"08:05"],
 ["2027-04-06","Núria",["Aina","Arnau","Biel"],1,"08:10"]]);

const reparacions_bicis = rec(["bici","propietari","problema","euros","data","feta"],[
 ["Orbea verda","Marta","pneumàtic punxat",8,"2027-02-08",true],
 ["BH grisa","Pau","frens",25,"2027-02-17",true],
 ["Trek vermella","Joan","cadena",15,"2027-02-26",true],
 ["Orbea verda","Marta","canvi de marxes",30,"2027-03-05",true],
 ["Bici infantil blava","Núria","rodes",12,"2027-03-10",true],
 ["BH grisa","Pau","pneumàtic punxat",8,"2027-03-15",true],
 ["Trek vermella","Joan","frens",22,"2027-03-16",false],
 ["Giant blanca","Jordi","selló trencat",10,"2027-03-18",false],
 ["Orbea verda","Marta","llums",14,"2027-03-22",false],
 ["Giant blanca","Jordi","cadena",18,"2027-03-25",false],
 ["Bici infantil blava","Núria","frens",20,"2027-04-02",false]]);

const places_aparcament = rec(["numero","propietari","tipus","euros_mes","lliure"],[
 [1,"Marta","coberta",60,false],
 [2,"Pau","coberta",60,false],
 [3,"Jordi","descoberta",40,false],
 [4,"Joan","descoberta",40,true],
 [5,"Núria","moto",25,false],
 [6,"Laia","coberta",65,true],
 [7,"Rosa","descoberta",40,false],
 [8,"Quim","moto",25,true],
 [9,"Carles","coberta",60,false],
 [10,"Rosa","coberta",65,false]]);

const cessions_places = rec(["data","numero","cedida_per","ocupada_per"],[
 ["2027-02-12",3,"Jordi","Pau"],
 ["2027-02-27",5,"Núria","Quim"],
 ["2027-03-06",1,"Marta","Joan"],
 ["2027-03-12",10,"Rosa","Laia"],
 ["2027-03-15",2,"Pau","Carles"],
 ["2027-03-17",7,"Rosa","Joan"],
 ["2027-03-20",1,"Marta","Laia"],
 ["2027-03-26",9,"Carles","Jordi"],
 ["2027-04-05",3,"Jordi","Marta"]]);

const articles_maleta = rec(["article","categoria","qui_ho_porta","pes_grams","a_la_maleta","data_limit"],[
 ["Banyador","roba","Marta",150,true,"2027-03-20"],
 ["Crema solar","higiene","Pau",250,true,"2027-03-25"],
 ["Passaports","documents","Joan",80,true,"2027-03-18"],
 ["Jaqueta de pluja","roba","Núria",400,false,"2027-03-26"],
 ["Càrregador del mòbil","electrònica","Pau",120,true,"2027-03-16"],
 ["Tenda de campanya","acampada","Jordi",3200,false,"2027-03-22"],
 ["Raspall de dents","higiene","Marta",40,true,"2027-03-27"],
 ["Botes de muntanya","calçat","Joan",1100,false,"2027-03-17"],
 ["Càmera de fotos","electrònica","Núria",650,true,"2027-03-24"],
 ["Sac de dormir","acampada","Jordi",1800,false,"2027-03-22"],
 ["Medicaments","higiene","Núria",200,true,"2027-03-19"],
 ["Entrades del museu","documents","Marta",30,true,"2027-03-15"]]);

const despeses_viatge = rec(["concepte","categoria","euros","qui_ho_ha_pagat","data","repartit_entre"],[
 ["Vols Barcelona-Lisboa","transport",320,"Marta","2027-02-10",M],
 ["Hotel 3 nits","allotjament",540,"Pau","2027-02-14",M],
 ["Lloguer del cotxe","transport",180,"Joan","2027-03-05",["Pau","Joan","Núria"]],
 ["Entrades del museu","activitats",64,"Marta","2027-03-10",M],
 ["Sopar del primer dia","menjar",112,"Núria","2027-03-12",M],
 ["Assegurança de viatge","altres",48,"Pau","2027-03-14",M],
 ["Peatges","transport",36,"Joan","2027-03-16",["Pau","Joan","Núria"]],
 ["Dinar a la platja","menjar",76,"Marta","2027-03-19",["Marta","Pau","Núria"]],
 ["Excursió en vaixell","activitats",120,"Pau","2027-03-21",M],
 ["Souvenirs","altres",55,"Núria","2027-03-22",["Núria"]],
 ["Taxi a l'aeroport","transport",42,"Marta","2027-03-23",["Marta","Pau"]],
 ["Sopar d'acomiadament","menjar",130,"Joan","2027-03-24",M]]);

const tools = [
 {name:"Cotxe compartit", queries:[{name:"reserves_cotxe", description:"Les reserves del cotxe compartit: qui l'agafa, el dia, l'hora de sortida, les hores que el té, la destinació i els quilòmetres del viatge.", records:reserves_cotxe}]},
 {name:"Cotxe a l'escola", queries:[{name:"torns_escola", description:"Els torns per portar els nens a l'escola: el dia, qui condueix, la llista de nens que porta, les places lliures que li queden al cotxe i l'hora de sortida.", records:torns_escola}]},
 {name:"Taller de bicis", queries:[{name:"reparacions_bicis", description:"Les reparacions de bicicletes: quina bici, de qui és, quin problema té, quants euros costa, el dia de la reparació i si ja està feta.", records:reparacions_bicis}]},
 {name:"Places d'aparcament", queries:[
   {name:"places_aparcament", description:"Les places d'aparcament de l'escala: el número, qui n'és el propietari, el tipus (coberta, descoberta o moto), els euros al mes que costa i si està lliure per deixar.", records:places_aparcament},
   {name:"cessions_places", description:"Les vegades que algú ha deixat la seva plaça a un altre: el dia, el número de plaça, qui la cedeix i qui l'ocupa.", records:cessions_places}]},
 {name:"Maleta del viatge", queries:[{name:"articles_maleta", description:"Les coses per a la maleta: l'article, la categoria, qui el porta, el pes en grams, si ja és a la maleta i el dia límit per tenir-lo llest.", records:articles_maleta}]},
 {name:"Pressupost del viatge", queries:[{name:"despeses_viatge", description:"Les despeses del viatge: el concepte, la categoria, els euros, qui les ha pagat, el dia i entre quines persones es reparteixen.", records:despeses_viatge}]}
];
module.exports = {tools, db:{reserves_cotxe,torns_escola,reparacions_bicis,places_aparcament,cessions_places,articles_maleta,despeses_viatge}};
