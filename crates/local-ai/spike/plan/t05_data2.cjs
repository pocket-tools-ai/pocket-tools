const R = String.raw;
const tools = [], examples = [];
const ex = (question, schema, queries, filter) => examples.push({ question, schema, queries, filter });

// ---------- Tool 3: Torns de neteja de l'escala ----------
tools.push({ name: "Torns de neteja de l'escala", queries: [
 { name: "torns_neteja", description: "Llista dels torns setmanals de neteja de l'escala, amb el dilluns d'inici de la setmana, qui neteja, de quin pis és, si ja s'ha fet i quants minuts s'hi han dedicat.",
  records: [
  {setmana_inici:"2026-08-17",qui:"Marta Cases",pis:"3r 1a",fet:true,minuts_dedicats:40},
  {setmana_inici:"2026-08-24",qui:"Joan Serra",pis:"2n 2a",fet:true,minuts_dedicats:35},
  {setmana_inici:"2026-08-31",qui:"Anna Mas",pis:"5è 1a",fet:true,minuts_dedicats:50},
  {setmana_inici:"2026-09-07",qui:"Pau Vidal",pis:"1r 1a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-09-14",qui:"Laia Roca",pis:"4t 2a",fet:true,minuts_dedicats:45},
  {setmana_inici:"2026-09-21",qui:"Marta Cases",pis:"3r 1a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-09-28",qui:"Joan Serra",pis:"2n 2a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-10-05",qui:"Anna Mas",pis:"5è 1a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-10-12",qui:"Pau Vidal",pis:"1r 1a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-10-19",qui:"Laia Roca",pis:"4t 2a",fet:false,minuts_dedicats:0},
  {setmana_inici:"2026-10-26",qui:"Marta Cases",pis:"3r 1a",fet:false,minuts_dedicats:0}]}]});

ex("A qui li toca la setmana del 5 d'octubre?","qui:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici == "2026-10-05")) | {qui: .qui}`);
ex("De quin pis és la Laia?","pis:s",["torns_neteja"],R`first(.torns_neteja[] | select(.qui | ascii_downcase | contains("laia"))) | {pis: .pis}`);
ex("Quan li toca netejar a en Pau a partir d'avui?","setmana_inici:d",["torns_neteja"],R`first(.torns_neteja[] | select((.setmana_inici >= "2026-09-24") and (.qui | ascii_downcase | contains("pau")))) | {setmana_inici: .setmana_inici}`);
ex("En Pau va netejar la setmana del 7 de setembre?","fet:b",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici == "2026-09-07")) | {fet: .fet}`);
ex("Quanta estona va estar la Laia a l'escala el 14 de setembre?","minuts:i",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici == "2026-09-14")) | {minuts: .minuts_dedicats}`);
ex("Quin pis neteja el 28 de setembre?","pis:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici == "2026-09-28")) | {pis: .pis}`);
ex("Qui va fer la neteja a final d'agost, el 31?","qui:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici == "2026-08-31")) | {qui: .qui}`);
ex("Quantes setmanes s'han netejat de debò?","total:i",["torns_neteja"],R`{total: ([.torns_neteja[] | select(.fet == true)] | length)}`);
ex("Quants torns hi ha repartits?","total:i",["torns_neteja"],R`{total: (.torns_neteja | length)}`);
ex("Quantes vegades neteja la Marta?","total:i",["torns_neteja"],R`{total: ([.torns_neteja[] | select(.qui | ascii_downcase | contains("marta"))] | length)}`);
ex("Quants torns es van quedar sense fer abans d'aquesta setmana?","total:i",["torns_neteja"],R`{total: ([.torns_neteja[] | select(.setmana_inici < "2026-09-21" and .fet == false)] | length)}`);
ex("Quants minuts hem dedicat a netejar l'escala en total?","minuts:i",["torns_neteja"],R`{minuts: (([.torns_neteja[] | .minuts_dedicats] | add) // 0)}`);
ex("Quant triga de mitjana la neteja quan es fa?","mitjana:n",["torns_neteja"],R`{mitjana: ([.torns_neteja[] | select(.fet == true) | .minuts_dedicats] | add / length)}`);
ex("Quants minuts ha posat la Marta?","minuts:i",["torns_neteja"],R`{minuts: (([.torns_neteja[] | select(.qui | ascii_downcase | contains("marta")) | .minuts_dedicats] | add) // 0)}`);
ex("Quants minuts de neteja es van fer a l'agost?","minuts:i",["torns_neteja"],R`{minuts: (([.torns_neteja[] | select(.setmana_inici >= "2026-08-01" and .setmana_inici <= "2026-08-31") | .minuts_dedicats] | add) // 0)}`);
ex("Quins pisos ja han fet la seva setmana?","pisos:a",["torns_neteja"],R`{pisos: ([.torns_neteja[] | select(.fet == true) | .pis] | unique)}`);
ex("Qui neteja a l'octubre?","noms:a",["torns_neteja"],R`{noms: [.torns_neteja[] | select(.setmana_inici >= "2026-10-01" and .setmana_inici <= "2026-10-31") | .qui]}`);
ex("Qui es va deixar la neteja sense fer?","noms:a",["torns_neteja"],R`{noms: [.torns_neteja[] | select(.setmana_inici < "2026-09-21" and .fet == false) | .qui]}`);
ex("Quines setmanes li toca a l'Anna?","setmanes:a",["torns_neteja"],R`{setmanes: [.torns_neteja[] | select(.qui | ascii_downcase | contains("anna")) | .setmana_inici]}`);
ex("Qui ha estat més estona netejant?","qui:s,minuts:i",["torns_neteja"],R`.torns_neteja | max_by(.minuts_dedicats) | {qui: .qui, minuts: .minuts_dedicats}`);
ex("Quin és l'últim torn que hi ha apuntat?","setmana_inici:d,qui:s",["torns_neteja"],R`.torns_neteja | max_by(.setmana_inici) | {setmana_inici: .setmana_inici, qui: .qui}`);
ex("Qui va netejar l'última vegada?","qui:s",["torns_neteja"],R`[.torns_neteja[] | select(.fet == true)] | max_by(.setmana_inici) | {qui: .qui}`);
ex("Qui neteja aquesta setmana?","qui:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici >= "2026-09-21" and .setmana_inici <= "2026-09-27")) | {qui: .qui}`);
ex("A qui li tocarà la setmana que ve?","qui:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici >= "2026-09-28" and .setmana_inici <= "2026-10-04")) | {qui: .qui}`);
ex("Qui s'ocupava de l'escala la setmana passada?","qui:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici >= "2026-09-14" and .setmana_inici <= "2026-09-20")) | {qui: .qui}`);
ex("Quants torns hi ha aquest mes?","total:i",["torns_neteja"],R`{total: ([.torns_neteja[] | select(.setmana_inici >= "2026-09-01" and .setmana_inici <= "2026-09-30")] | length)}`);
ex("Qui neteja aquesta setmana i de quin pis és?","qui:s,pis:s",["torns_neteja"],R`first(.torns_neteja[] | select(.setmana_inici >= "2026-09-21" and .setmana_inici <= "2026-09-27")) | {qui: .qui, pis: .pis}`);
ex("Quantes setmanes s'han fet i quants minuts sumen?","torns_fets:i,minuts:i",["torns_neteja"],R`{torns_fets: ([.torns_neteja[] | select(.fet == true)] | length), minuts: (([.torns_neteja[] | .minuts_dedicats] | add) // 0)}`);
ex("Qui neteja aquesta setmana i quants avisos han fet els veïns aquesta setmana?","qui_neteja:s,avisos:i",["torns_neteja","incidencies_edifici"],R`{qui_neteja: (first(.torns_neteja[] | select(.setmana_inici >= "2026-09-21" and .setmana_inici <= "2026-09-27")) | .qui), avisos: ([.incidencies_edifici[] | select(.data >= "2026-09-21" and .data <= "2026-09-27")] | length)}`);
ex("Quin producte de neteja fem servir a l'escala?","producte:s",[],null);

// ---------- Tool 4: Hort comunitari ----------
tools.push({ name: "Hort comunitari", queries: [
 { name: "parceles_hort", description: "Llista de les parcel·les de l'hort comunitari, amb el número, qui la porta, què hi cultiva, els metres quadrats, si ha pagat la quota i quan la va rebre.",
  records: [
  {numero:1,qui_la_porta:"Joan Serra",cultiu:"tomàquets",metres:12,quota_pagada:true,data_assignacio:"2026-08-18"},
  {numero:2,qui_la_porta:"Montserrat Puig",cultiu:"cebes",metres:10,quota_pagada:true,data_assignacio:"2026-08-18"},
  {numero:3,qui_la_porta:"Núria Soler",cultiu:"carbassons",metres:15,quota_pagada:false,data_assignacio:"2026-08-25"},
  {numero:4,qui_la_porta:"Anna Mas",cultiu:"enciams",metres:8,quota_pagada:true,data_assignacio:"2026-09-01"},
  {numero:5,qui_la_porta:"Pau Vidal",cultiu:"tomàquets",metres:12,quota_pagada:false,data_assignacio:"2026-09-07"},
  {numero:6,qui_la_porta:"Marta Cases",cultiu:"pebrots",metres:10,quota_pagada:true,data_assignacio:"2026-09-14"},
  {numero:7,qui_la_porta:"Jordi Ferrer",cultiu:"mongetes",metres:15,quota_pagada:true,data_assignacio:"2026-09-14"},
  {numero:8,qui_la_porta:"Laia Roca",cultiu:"cebes",metres:8,quota_pagada:true,data_assignacio:"2026-09-21"},
  {numero:9,qui_la_porta:"Carme Pons",cultiu:"espinacs",metres:10,quota_pagada:false,data_assignacio:"2026-09-22"},
  {numero:10,qui_la_porta:"Ramon Gil",cultiu:"patates",metres:20,quota_pagada:true,data_assignacio:"2026-09-24"}]},
 { name: "tasques_hort", description: "Llista de les tasques comunitàries de l'hort, passades i properes, amb la data, la tasca, els voluntaris apuntats i les hores previstes.",
  records: [
  {data:"2026-09-05",tasca:"Desherbar els camins",voluntaris:["Joan Serra","Anna Mas"],hores:3},
  {data:"2026-09-12",tasca:"Muntar el compostador",voluntaris:["Pau Vidal","Jordi Ferrer","Laia Roca"],hores:4},
  {data:"2026-09-19",tasca:"Regar les parcel·les",voluntaris:["Montserrat Puig"],hores:2},
  {data:"2026-09-23",tasca:"Collir tomàquets",voluntaris:["Joan Serra","Núria Soler"],hores:2},
  {data:"2026-09-26",tasca:"Preparar la terra per a l'hivern",voluntaris:["Marta Cases","Pau Vidal","Ramon Gil"],hores:5},
  {data:"2026-10-03",tasca:"Plantar alls",voluntaris:["Anna Mas","Carme Pons"],hores:3},
  {data:"2026-10-10",tasca:"Netejar les eines",voluntaris:["Jordi Ferrer"],hores:1},
  {data:"2026-10-17",tasca:"Reparar la tanca",voluntaris:["Ramon Gil","Joan Serra","Laia Roca"],hores:4}]}]});

ex("Quina parcel·la té la Marta?","numero:i",["parceles_hort"],R`first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("marta"))) | {numero: .numero}`);
ex("Què cultiva en Ramon?","cultiu:s",["parceles_hort"],R`first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("ramon"))) | {cultiu: .cultiu}`);
ex("Quants metres té la parcel·la 7?","metres:i",["parceles_hort"],R`first(.parceles_hort[] | select(.numero == 7)) | {metres: .metres}`);
ex("De qui és la parcel·la 3?","qui:s",["parceles_hort"],R`first(.parceles_hort[] | select(.numero == 3)) | {qui: .qui_la_porta}`);
ex("La Carme ja ha pagat la quota?","pagada:b",["parceles_hort"],R`first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("carme"))) | {pagada: .quota_pagada}`);
ex("Quan va rebre la parcel·la en Pau?","data:d",["parceles_hort"],R`first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("pau"))) | {data: .data_assignacio}`);
ex("Què farem a l'hort el 3 d'octubre?","tasca:s",["tasques_hort"],R`first(.tasques_hort[] | select(.data == "2026-10-03")) | {tasca: .tasca}`);
ex("Quantes parcel·les hi ha?","total:i",["parceles_hort"],R`{total: (.parceles_hort | length)}`);
ex("Quanta gent deu la quota?","total:i",["parceles_hort"],R`{total: ([.parceles_hort[] | select(.quota_pagada == false)] | length)}`);
ex("Quantes parcel·les tenen tomàquets?","total:i",["parceles_hort"],R`{total: ([.parceles_hort[] | select(.cultiu | ascii_downcase | contains("tomàquets"))] | length)}`);
ex("Quantes tasques té apuntades en Joan?","total:i",["tasques_hort"],R`{total: ([.tasques_hort[] | select(any(.voluntaris[]; ascii_downcase == "joan serra"))] | length)}`);
ex("Quants metres quadrats fan totes les parcel·les juntes?","metres:i",["parceles_hort"],R`{metres: (([.parceles_hort[] | .metres] | add) // 0)}`);
ex("Quina mida tenen de mitjana les parcel·les?","mitjana:n",["parceles_hort"],R`{mitjana: ([.parceles_hort[] | .metres] | add / length)}`);
ex("Quantes hores de feina comunitària tenim a l'octubre?","hores:i",["tasques_hort"],R`{hores: (([.tasques_hort[] | select(.data >= "2026-10-01" and .data <= "2026-10-31") | .hores] | add) // 0)}`);
ex("Quants metres sumen les parcel·les de qui no ha pagat?","metres:i",["parceles_hort"],R`{metres: (([.parceles_hort[] | select(.quota_pagada == false) | .metres] | add) // 0)}`);
ex("Qui no ha pagat encara?","noms:a",["parceles_hort"],R`{noms: [.parceles_hort[] | select(.quota_pagada == false) | .qui_la_porta]}`);
ex("Qui té cebes plantades?","persones:a",["parceles_hort"],R`{persones: [.parceles_hort[] | select(.cultiu | ascii_downcase | contains("cebes")) | .qui_la_porta]}`);
ex("Què es planta a l'hort?","cultius:a",["parceles_hort"],R`{cultius: ([.parceles_hort[] | .cultiu] | unique)}`);
ex("Qui ve a plantar alls?","voluntaris:a",["tasques_hort"],R`first(.tasques_hort[] | select(.tasca | ascii_downcase | contains("alls"))) | {voluntaris: .voluntaris}`);
ex("Quina és la parcel·la més gran i de qui és?","qui:s,metres:i",["parceles_hort"],R`.parceles_hort | max_by(.metres) | {qui: .qui_la_porta, metres: .metres}`);
ex("Quina és la feina que porta més hores?","tasca:s,hores:i",["tasques_hort"],R`.tasques_hort | max_by(.hores) | {tasca: .tasca, hores: .hores}`);
ex("Quina serà la propera feina de l'hort?","tasca:s,data:d",["tasques_hort"],R`[.tasques_hort[] | select(.data >= "2026-09-24")] | min_by(.data) | {tasca: .tasca, data: .data}`);
ex("Quines feines hi ha aquesta setmana a l'hort?","tasques:a",["tasques_hort"],R`{tasques: [.tasques_hort[] | select(.data >= "2026-09-21" and .data <= "2026-09-27") | .tasca]}`);
ex("Què van fer ahir a l'hort?","tasques:a",["tasques_hort"],R`{tasques: [.tasques_hort[] | select(.data == "2026-09-23") | .tasca]}`);
ex("Quantes hores de tasques hi ha la setmana que ve?","hores:i",["tasques_hort"],R`{hores: (([.tasques_hort[] | select(.data >= "2026-09-28" and .data <= "2026-10-04") | .hores] | add) // 0)}`);
ex("Qui ha rebut parcel·la en els últims 7 dies?","noms:a",["parceles_hort"],R`{noms: [.parceles_hort[] | select(.data_assignacio >= "2026-09-18" and .data_assignacio <= "2026-09-24") | .qui_la_porta]}`);
ex("Quina parcel·la té en Pau i què hi cultiva?","numero:i,cultiu:s",["parceles_hort"],R`first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("pau"))) | {numero: .numero, cultiu: .cultiu}`);
ex("Quantes parcel·les hi ha i quants metres sumen?","total:i,metres:i",["parceles_hort"],R`{total: (.parceles_hort | length), metres: (([.parceles_hort[] | .metres] | add) // 0)}`);
ex("Quina parcel·la té la Laia i quina eina ha agafat?","numero:i,eina:s",["parceles_hort","prestecs_eines"],R`{numero: (first(.parceles_hort[] | select(.qui_la_porta | ascii_downcase | contains("laia"))) | .numero), eina: (first(.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("laia"))) | .eina)}`);
ex("Quan plourà aquesta setmana?","dia_de_pluja:s",[],null);

module.exports = { tools, examples };
