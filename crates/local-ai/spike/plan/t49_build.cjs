const fs = require('fs'), cp = require('child_process');
const T = "2026-12-09";
const nm = (f, v) => `(.${f} | ascii_downcase | contains("${v}"))`;
const eq = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const dr = (f, a, b) => `.${f} >= "${a}" and .${f} <= "${b}"`;
const sel = c => c ? ` | select(${c})` : "";
const C = (q, c, k = "total") => `{${k}: ([.${q}[]${sel(c)}] | length)}`;
const S = (q, f, c, k = "total") => `{${k}: (([.${q}[]${sel(c)} | .${f}] | add) // 0)}`;
const A = (q, f, c, k = "total") => `{${k}: ([.${q}[]${sel(c)} | .${f}] | add / length)}`;
const L = (q, f, c, k) => `{${k}: [.${q}[]${sel(c)} | .${f}]}`;
const O = (q, c, m) => `first(.${q}[]${sel(c)}) | {${Object.entries(m).map(([a, b]) => `${a}: .${b}`).join(", ")}}`;
const X = (q, fn, f, m, c) => `${c ? `[.${q}[]${sel(c)}]` : `.${q}`} | ${fn}(.${f}) | {${Object.entries(m).map(([a, b]) => `${a}: .${b}`).join(", ")}}`;
const TY = { i: { type: "integer" }, n: { type: "number" }, s: { type: "string" }, b: { type: "boolean" }, a: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
const ex = [];
const E = (question, props, queries, filter) => {
  const properties = {}; for (const [k, v] of Object.entries(props)) properties[k] = TY[v];
  ex.push({ question, schema: { type: "object", properties, required: Object.keys(props) }, queries, filter });
};
const U = (question, props) => E(question, props, [], null);

const data = {};
const R = (name, keys, rows) => data[name] = rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));
const tools = [];

// ---------- 1 taller
R("feines_taller", ["client","feina","euros","urgent","estat","data_entrada"], [
 ["Marta Puig","Canvi de cambra de la roda del darrere",12.5,false,"recollida","2026-11-24"],
 ["Pau Ferrer","Frens nous davant i darrere",38,true,"acabada","2026-12-04"],
 ["Núria Vidal","Canvi de cadena i pinyons",45,false,"en curs","2026-12-07"],
 ["Jordi Soler","Revisió completa",60,false,"a la cua","2026-12-03"],
 ["Sílvia Roca","Centrar la roda del davant",18,true,"en curs","2026-12-09"],
 ["Arnau Pons","Canvi de cable del canvi",15,false,"recollida","2026-11-12"],
 ["Laia Camps","Ajustar el desviador",10,false,"acabada","2026-12-02"],
 ["Pau Ferrer","Canvi de cobertes",42,true,"a la cua","2026-12-08"],
 ["Elena Martí","Revisió bàsica",35,false,"a la cua","2026-12-11"],
 ["Joan Bosch","Canvi de pedals",22,false,"recollida","2026-12-01"]]);
R("mecanics", ["nom","rol","des_de","hores_setmana"], [
 ["Sílvia Gual","voluntària","2026-11-03",6],["Oriol Ribes","mecànic","2026-10-31",12],["Mercè Alsina","voluntària","2026-11-20",4],
 ["Quim Dalmau","aprenent","2026-12-01",8],["Anna Ventura","voluntària","2026-11-15",5],["Biel Serra","mecànic","2026-11-10",10]]);
tools.push({ name: "Taller de bicis", queries: [
 { name: "feines_taller", description: "Les feines del taller de bicis amb el client, la feina, els euros que costa, si és urgent, l'estat (a la cua, en curs, acabada o recollida) i el dia que va entrar." },
 { name: "mecanics", description: "Les persones que arreglen bicis al taller amb el nom, el rol, el dia que hi van començar i les hores que hi dediquen cada setmana." }] });
const f = "feines_taller", m = "mecanics";
E("Quant val la revisió completa?", {euros:"n"}, [f], O(f, nm("feina","revisió completa"), {euros:"euros"}));
E("En quin punt està la bici d'en Jordi?", {estat:"s"}, [f], O(f, nm("client","jordi"), {estat:"estat"}));
E("Quan va deixar la bici la Laia?", {data:"d"}, [f], O(f, nm("client","laia"), {data:"data_entrada"}));
E("L'Arnau ja se l'ha endut?", {recollida:"b"}, [f], `first(.${f}[]${sel(nm("client","arnau"))}) | {recollida: (.estat == "recollida")}`);
E("La de la Sílvia corre pressa?", {urgent:"b"}, [f], O(f, nm("client","sílvia"), {urgent:"urgent"}));
E("Quant haurà de pagar en Joan?", {euros:"n"}, [f], O(f, nm("client","joan"), {euros:"euros"}));
E("Quantes feines tenim apuntades?", {total:"i"}, [f], `{total: (.${f} | length)}`);
E("Quant puja tot plegat?", {euros:"n"}, [f], S(f,"euros",null,"euros"));
E("Quants n'hi ha d'urgents?", {total:"i"}, [f], C(f,".urgent"));
E("Quant sumen els urgents?", {euros:"n"}, [f], S(f,"euros",".urgent","euros"));
E("Quantes feines no corren pressa?", {total:"i"}, [f], C(f,".urgent | not"));
E("Quins clients encara no s'han endut la bici?", {clients:"a"}, [f], L(f,"client",'.estat != "recollida"',"clients"));
E("Què hi ha a la cua?", {feines:"a"}, [f], L(f,"feina",'.estat == "a la cua"',"feines"));
E("Què em queda per fer?", {feines:"a"}, [f], L(f,"feina",'.estat == "a la cua" or .estat == "en curs"',"feines"));
E("Quina és la feina més cara i quant val?", {feina:"s",euros:"n"}, [f], X(f,"max_by","euros",{feina:"feina",euros:"euros"}));
E("Quina és la més barata i de qui és?", {client:"s",euros:"n"}, [f], X(f,"min_by","euros",{client:"client",euros:"euros"}));
E("Qui va ser l'últim a deixar-hi la bici?", {client:"s",data:"d"}, [f], X(f,"max_by","data_entrada",{client:"client",data:"data_entrada"},`.data_entrada <= "${T}"`));
E("Qui té la cita més endavant i per quin dia?", {client:"s",data:"d"}, [f], X(f,"max_by","data_entrada",{client:"client",data:"data_entrada"}));
E("Quina és la feina més antiga i de qui?", {feina:"s",client:"s"}, [f], X(f,"min_by","data_entrada",{feina:"feina",client:"client"}));
E("Quantes bicis han entrat aquesta setmana?", {total:"i"}, [f], C(f,dr("data_entrada","2026-12-07","2026-12-13")));
E("Quants diners entraran per les feines d'aquesta setmana?", {euros:"n"}, [f], S(f,"euros",dr("data_entrada","2026-12-07","2026-12-13"),"euros"));
E("Quantes bicis van entrar la setmana passada?", {total:"i"}, [f], C(f,dr("data_entrada","2026-11-30","2026-12-06")));
E("Quant van sumar les feines del mes passat?", {euros:"n"}, [f], S(f,"euros",dr("data_entrada","2026-11-01","2026-11-30"),"euros"));
E("Quantes feines han entrat aquest mes?", {total:"i"}, [f], C(f,dr("data_entrada","2026-12-01","2026-12-31")));
E("Quantes feines hi ha en curs i quant sumen?", {total:"i",euros:"n"}, [f], `{total: ([.${f}[]${sel('.estat == "en curs"')}] | length), euros: (([.${f}[]${sel('.estat == "en curs"')} | .euros] | add) // 0)}`);
E("Quantes hores fan els mecànics a la setmana i quantes feines hi ha a la cua?", {hores:"n",cua:"i"}, [f,m], `{hores: ((([.${m}[] | .hores_setmana] | add)) // 0), cua: ([.${f}[]${sel('.estat == "a la cua"')}] | length)}`);
E("Quant fa que la Sílvia s'hi dedica?", {des_de:"d"}, [m], O(m, nm("nom","sílvia"), {des_de:"des_de"}));
E("Quantes hores hi dediquem entre tots cada setmana?", {hores:"n"}, [m], S(m,"hores_setmana",null,"hores"));
U("Quant costa un quadre nou de carboni?", {euros:"n"});
U("Quants quilòmetres ha fet la bici de la Marta?", {quilometres:"n"});

// ---------- 2 peces
tools.push({ name: "Estoc de peces", queries: [
 { name: "peces", description: "Les peces del magatzem amb el nom, la categoria, les unitats que en queden, el preu d'una unitat en euros, el proveïdor i el dia que va entrar l'última tanda." },
 { name: "comandes_pendents", description: "Les comandes de peces amb la peça, les unitats, els euros que costa la comanda, el dia previst d'arribada i si ja s'ha rebut." }] });
R("peces", ["nom","categoria","unitats","preu","proveidor","darrera_entrada"], [
 ["Cambra de 700x25","cambres",14,4.5,"Ciclos Vilà","2026-11-18"],
 ["Coberta de 28 mm","cobertes",6,18,"Ciclos Vilà","2026-12-01"],
 ["Cadena de 9 velocitats","transmissió",5,22,"Bicis Ponent","2026-11-25"],
 ["Pastilles de fre","frens",20,7.5,"Bicis Ponent","2026-12-03"],
 ["Cable de fre","frens",30,2,"Ferreteria Roca","2026-10-30"],
 ["Pinyó 11-32","transmissió",3,35,"Bicis Ponent","2026-12-05"],
 ["Llum del davant","llums",8,12,"Llums Girona","2026-11-10"],
 ["Llum del darrere","llums",0,9,"Llums Girona","2026-11-10"],
 ["Pedals de plataforma","pedals",4,16,"Ciclos Vilà","2026-12-08"],
 ["Cambra de 26 polzades","cambres",9,4,"Ciclos Vilà","2026-11-18"]]);
R("comandes_pendents", ["peca","unitats","euros","data_prevista","rebuda"], [
 ["Llum del darrere",20,150,"2026-12-11",false],["Pinyó 11-32",6,190,"2026-12-09",false],
 ["Coberta de 28 mm",12,200,"2026-12-15",false],["Cambra de 700x25",30,105,"2026-12-02",true],
 ["Pastilles de fre",20,140,"2026-12-07",true],["Cable de fre",50,90,"2026-12-22",false],
 ["Pedals de plataforma",8,120,"2026-12-04",true]]);
{ const p="peces", c="comandes_pendents";
E("Quantes pastilles de fre ens queden?", {unitats:"i"}, [p], O(p, nm("nom","pastilles"), {unitats:"unitats"}));
E("Qui ens porta els llums?", {proveidor:"s"}, [p], O(p, nm("nom","llum del davant"), {proveidor:"proveidor"}));
E("A quant tenim el pinyó?", {preu:"n"}, [p], O(p, nm("nom","pinyó"), {preu:"preu"}));
E("Quan van arribar les cambres de 700?", {data:"d"}, [p], O(p, nm("nom","700"), {data:"darrera_entrada"}));
E("Els pedals ja han arribat?", {rebuda:"b"}, [c], O(c, nm("peca","pedals"), {rebuda:"rebuda"}));
E("Quan s'espera la comanda de cobertes?", {data:"d"}, [c], O(c, nm("peca","coberta"), {data:"data_prevista"}));
E("Quantes peces diferents tenim?", {total:"i"}, [p], `{total: (.${p} | length)}`);
E("Quantes peces hem esgotat?", {total:"i"}, [p], C(p,".unitats == 0"));
E("Quantes comandes encara no han arribat?", {total:"i"}, [c], C(c,".rebuda | not"));
E("Quantes comandes tenim previstes aquesta setmana?", {total:"i"}, [c], C(c,dr("data_prevista","2026-12-07","2026-12-13")));
E("Quantes comandes van arribar la setmana passada?", {total:"i"}, [c], C(c,dr("data_prevista","2026-11-30","2026-12-06")+" and .rebuda"));
E("Quantes peces hi ha al magatzem en total?", {total:"i"}, [p], S(p,"unitats",null,"total"));
E("Quants diners ens falta pagar de les comandes que no han arribat?", {euros:"n"}, [c], S(c,"euros",".rebuda | not","euros"));
E("Quant ens costen les comandes d'aquest mes?", {euros:"n"}, [c], S(c,"euros",dr("data_prevista","2026-12-01","2026-12-31"),"euros"));
E("Quantes unitats de frens tenim?", {unitats:"i"}, [p], S(p,"unitats",eq("categoria","frens"),"unitats"));
E("Quantes referències de frens hi ha?", {total:"i"}, [p], C(p,eq("categoria","frens")));
E("Quantes unitats esperem la setmana que ve?", {unitats:"i"}, [c], S(c,"unitats",dr("data_prevista","2026-12-14","2026-12-20"),"unitats"));
E("Quines peces no ens porta Ciclos Vilà?", {peces:"a"}, [p], L(p,"nom",'(.proveidor | ascii_downcase) != "ciclos vilà"',"peces"));
E("Quines peces estan per sota de 5 unitats?", {peces:"a"}, [p], L(p,"nom",".unitats < 5","peces"));
E("Quines comandes no han arribat encara?", {peces:"a"}, [c], L(c,"peca",".rebuda | not","peces"));
E("Quina és la peça més cara i quant val?", {nom:"s",preu:"n"}, [p], X(p,"max_by","preu",{nom:"nom",preu:"preu"}));
E("De quina peça en tenim més?", {nom:"s",unitats:"i"}, [p], X(p,"max_by","unitats",{nom:"nom",unitats:"unitats"}));
E("Quina és la propera comanda que ha d'arribar?", {peca:"s",data:"d"}, [c], X(c,"min_by","data_prevista",{peca:"peca",data:"data_prevista"},`.data_prevista >= "${T}"`));
E("Què és el darrer que ha entrat al magatzem?", {nom:"s",data:"d"}, [p], X(p,"max_by","darrera_entrada",{nom:"nom",data:"darrera_entrada"},`.darrera_entrada <= "${T}"`));
E("Quant val la cadena i quantes en queden?", {preu:"n",unitats:"i"}, [p], O(p, nm("nom","cadena"), {preu:"preu",unitats:"unitats"}));
E("Quantes comandes falten i quant sumen?", {total:"i",euros:"n"}, [c], `{total: ([.${c}[]${sel(".rebuda | not")}] | length), euros: (([.${c}[]${sel(".rebuda | not")} | .euros] | add) // 0)}`);
E("Quantes cobertes tenim i quantes n'esperem?", {tenim:"i",esperem:"i"}, [p,c], `{tenim: (first(.${p}[]${sel(nm("nom","coberta"))}) | .unitats), esperem: (first(.${c}[]${sel(nm("peca","coberta"))}) | .unitats)}`);
E("Què va entrar ahir?", {peces:"a"}, [p], L(p,"nom",`.darrera_entrada == "2026-12-08"`,"peces"));
E("Quantes peces han entrat els últims 7 dies?", {total:"i"}, [p], C(p,dr("darrera_entrada","2026-12-02",T)));
U("Quant pesa una cadena?", {quilos:"n"});
U("Qui va fer la darrera comanda?", {qui:"s"});
}

// ---------- 3 lloguers
tools.push({ name: "Lloguer de bicis", queries: [
 { name: "lloguers", description: "Els lloguers de bicis amb la persona, la bici, la fiança en euros, el preu del lloguer en euros, el dia de sortida i si ja ha tornat la bici." },
 { name: "flota", description: "Les bicis que es lloguen amb el nom, el tipus, el preu al dia en euros, si és disponible i l'any de compra." }] });
R("lloguers", ["persona","bici","fiansa","preu","data_sortida","ha_tornat"], [
 ["Ona Ribas","Urbana blava",50,15,"2026-11-28",true],
 ["Ferran Mas","Muntanya vermella",100,40,"2026-12-05",true],
 ["Carla Bou","Elèctrica gran",200,60,"2026-12-07",false],
 ["Pol Nadal","Urbana blava",50,15,"2026-12-08",false],
 ["Maria Costa","Carretera blanca",150,45,"2026-12-01",true],
 ["Ferran Mas","Elèctrica petita",200,120,"2026-12-09",false],
 ["Berta Sala","Plegable grisa",80,20,"2026-11-15",true],
 ["Isaac Pujol","Muntanya vermella",100,30,"2026-12-08",false],
 ["Núria Camps","Plegable grisa",80,25,"2026-12-03",true],
 ["Pol Nadal","Carretera blanca",150,90,"2026-11-20",true]]);
R("flota", ["bici","tipus","preu_dia","disponible","any_compra"], [
 ["Urbana blava","urbana",15,false,2018],["Muntanya vermella","muntanya",20,false,2021],
 ["Elèctrica gran","elèctrica",30,false,2024],["Elèctrica petita","elèctrica",28,false,2025],
 ["Carretera blanca","carretera",22,true,2019],["Plegable grisa","plegable",12,true,2020],["Urbana verda","urbana",15,true,2022]]);
{ const l="lloguers", fl="flota";
E("Quanta fiança va deixar la Carla?", {euros:"n"}, [l], O(l,nm("persona","carla"),{euros:"fiansa"}));
E("Quina bici s'ha endut en Ferran avui?", {bici:"s"}, [l], O(l,nm("persona","ferran")+` and .data_sortida == "${T}"`,{bici:"bici"}));
E("Quan va sortir la bici de la Berta?", {data:"d"}, [l], O(l,nm("persona","berta"),{data:"data_sortida"}));
E("De quin any és la plegable?", {any:"i"}, [fl], O(fl,eq("tipus","plegable"),{any:"any_compra"}));
E("La carretera blanca està lliure?", {disponible:"b"}, [fl], O(fl,nm("bici","carretera"),{disponible:"disponible"}));
E("Quant val al dia la bici elèctrica gran?", {euros:"n"}, [fl], O(fl,nm("bici","elèctrica gran"),{euros:"preu_dia"}));
E("Quants lloguers hem fet?", {total:"i"}, [l], `{total: (.${l} | length)}`);
E("Quantes bicis tenim?", {total:"i"}, [fl], `{total: (.${fl} | length)}`);
E("Quantes bicis encara no han tornat?", {total:"i"}, [l], C(l,".ha_tornat | not"));
E("Quants lloguers vam fer la setmana passada?", {total:"i"}, [l], C(l,dr("data_sortida","2026-11-30","2026-12-06")));
E("Quantes bicis no estan disponibles?", {total:"i"}, [fl], C(fl,".disponible | not"));
E("Quanta fiança tenim en joc?", {euros:"n"}, [l], S(l,"fiansa",".ha_tornat | not","euros"));
E("Quant puja el total dels lloguers?", {euros:"n"}, [l], S(l,"preu",null,"euros"));
E("Quant sumen els lloguers d'aquest mes?", {euros:"n"}, [l], S(l,"preu",dr("data_sortida","2026-12-01","2026-12-31"),"euros"));
E("Quants diners van deixar els lloguers del mes passat?", {euros:"n"}, [l], S(l,"preu",dr("data_sortida","2026-11-01","2026-11-30"),"euros"));
E("Quant val de mitjana una bici al dia?", {euros:"n"}, [fl], A(fl,"preu_dia",null,"euros"));
E("Qui encara no ha tornat la bici?", {persones:"a"}, [l], L(l,"persona",".ha_tornat | not","persones"));
E("Quines bicis no són elèctriques?", {bicis:"a"}, [fl], L(fl,"bici",'(.tipus | ascii_downcase) != "elèctrica"',"bicis"));
E("Quines bicis puc llogar ara?", {bicis:"a"}, [fl], L(fl,"bici",".disponible","bicis"));
E("Quina és la bici més antiga i de quin any és?", {bici:"s",any:"i"}, [fl], X(fl,"min_by","any_compra",{bici:"bici",any:"any_compra"}));
E("Quina és la que val més al dia i de quin any és?", {bici:"s",any:"i"}, [fl], X(fl,"max_by","preu_dia",{bici:"bici",any:"any_compra"}));
E("Qui va fer l'últim lloguer?", {persona:"s",data:"d"}, [l], X(l,"max_by","data_sortida",{persona:"persona",data:"data_sortida"},`.data_sortida <= "${T}"`));
E("Quin lloguer ha estat el més car i de qui?", {persona:"s",euros:"n"}, [l], X(l,"max_by","preu",{persona:"persona",euros:"preu"}));
E("Quants lloguers ha fet en Pol i quanta fiança hi ha deixat?", {total:"i",euros:"n"}, [l], `{total: ([.${l}[]${sel(nm("persona","pol"))}] | length), euros: (([.${l}[]${sel(nm("persona","pol"))} | .fiansa] | add) // 0)}`);
E("Quantes bicis elèctriques tenim i quantes estan lliures?", {electriques:"i",lliures:"i"}, [fl], `{electriques: ([.${fl}[]${sel(eq("tipus","elèctrica"))}] | length), lliures: ([.${fl}[]${sel(".disponible")}] | length)}`);
E("Quanta fiança hi ha en joc i quantes bicis estan lliures?", {euros:"n",lliures:"i"}, [l,fl], `{euros: (([.${l}[]${sel(".ha_tornat | not")} | .fiansa] | add) // 0), lliures: ([.${fl}[]${sel(".disponible")}] | length)}`);
E("Quants lloguers han sortit aquesta setmana?", {total:"i"}, [l], C(l,dr("data_sortida","2026-12-07","2026-12-13")));
E("Qui va llogar ahir?", {persones:"a"}, [l], L(l,"persona",`.data_sortida == "2026-12-08"`,"persones"));
U("Quant tarda una bici elèctrica a carregar-se?", {hores:"n"});
U("Qui ha trencat alguna bici?", {persona:"s"});
}

// ---------- 4 sortides
tools.push({ name: "Sortides en grup", queries: [
 { name: "sortides", description: "Les sortides en bici del grup amb el nom, el dia, els quilòmetres, el desnivell en metres, la llista de qui s'hi ha apuntat i si s'ha cancel·lat." }] });
R("sortides", ["nom","data","quilometres","desnivell","apuntats","cancellada"], [
 ["Volta al pantà","2026-11-08",45,400,["Pau","Laia","Jordi"],false],
 ["Camí de Ronda","2026-11-15",32,150,["Marta","Laia","Oriol","Núria"],false],
 ["Pujada al Montseny","2026-11-22",60,1100,["Oriol","Biel"],false],
 ["Ruta del vi","2026-11-29",52,300,["Jordi","Marta","Pau","Anna"],true],
 ["Cafè i bici al port","2026-12-03",20,50,["Jordi","Laia"],false],
 ["Anella verda","2026-12-06",38,120,["Laia","Anna","Núria","Pau","Marta"],false],
 ["Volta a l'estany","2026-12-10",28,80,["Anna","Marta","Núria"],false],
 ["Sortida nocturna","2026-12-12",25,60,["Pau","Oriol","Biel","Jordi"],false],
 ["Ruta dels castells","2026-12-19",70,900,["Oriol","Biel","Anna"],false],
 ["Passeig de Nadal","2026-12-27",30,100,["Laia","Marta","Núria","Pau","Jordi","Anna"],false],
 ["Volta de Cap d'Any","2027-01-03",40,200,["Pau","Jordi"],false]]);
{ const s="sortides"; const done = `.data <= "${T}" and (.cancellada | not)`;
E("Quants quilòmetres fa la ruta dels castells?", {quilometres:"n"}, [s], O(s,nm("nom","castells"),{quilometres:"quilometres"}));
E("Quan és la sortida nocturna?", {data:"d"}, [s], O(s,nm("nom","nocturna"),{data:"data"}));
E("Qui s'ha apuntat a l'estany?", {apuntats:"a"}, [s], O(s,nm("nom","estany"),{apuntats:"apuntats"}));
E("Quin desnivell té la pujada al Montseny?", {metres:"n"}, [s], O(s,nm("nom","montseny"),{metres:"desnivell"}));
E("S'ha desfet la ruta del vi?", {cancellada:"b"}, [s], O(s,nm("nom","vi"),{cancellada:"cancellada"}));
E("Quanta gent va al passeig de Nadal?", {total:"i"}, [s], `first(.${s}[]${sel(nm("nom","nadal"))}) | {total: (.apuntats | length)}`);
E("Quantes sortides tenim apuntades?", {total:"i"}, [s], `{total: (.${s} | length)}`);
E("Quantes sortides no s'han cancel·lat?", {total:"i"}, [s], C(s,".cancellada | not"));
E("Quantes sortides ha fet la Laia?", {total:"i"}, [s], C(s,`any(.apuntats[]; ascii_downcase == "laia") and ${done}`));
E("Quantes sortides hi ha aquesta setmana?", {total:"i"}, [s], C(s,dr("data","2026-12-07","2026-12-13")));
E("Quantes sortides vam fer el mes passat?", {total:"i"}, [s], C(s,dr("data","2026-11-01","2026-11-30")+" and (.cancellada | not)"));
E("Quants quilòmetres hem fet en total?", {quilometres:"n"}, [s], S(s,"quilometres",done,"quilometres"));
E("Quant desnivell hem acumulat aquest mes?", {metres:"n"}, [s], S(s,"desnivell",dr("data","2026-12-01",T)+" and (.cancellada | not)","metres"));
E("Quants quilòmetres farem la setmana que ve?", {quilometres:"n"}, [s], S(s,"quilometres",dr("data","2026-12-14","2026-12-20"),"quilometres"));
E("Quants quilòmetres sumen les sortides d'aquesta setmana?", {quilometres:"n"}, [s], S(s,"quilometres",dr("data","2026-12-07","2026-12-13"),"quilometres"));
E("Quants quilòmetres té de mitjana una sortida?", {quilometres:"n"}, [s], A(s,"quilometres",null,"quilometres"));
E("En quines sortides hi és en Pau?", {sortides:"a"}, [s], L(s,"nom",`any(.apuntats[]; ascii_downcase == "pau")`,"sortides"));
E("Quines sortides no són d'aquest mes?", {sortides:"a"}, [s], L(s,"nom",`.data < "2026-12-01" or .data > "2026-12-31"`,"sortides"));
E("Què ens queda per fer aquest mes?", {sortides:"a"}, [s], L(s,"nom",`.data > "${T}" and .data <= "2026-12-31" and (.cancellada | not)`,"sortides"));
E("Quina és la sortida més llarga i quants quilòmetres té?", {nom:"s",quilometres:"n"}, [s], X(s,"max_by","quilometres",{nom:"nom",quilometres:"quilometres"}));
E("Quina és la propera sortida?", {nom:"s",data:"d"}, [s], X(s,"min_by","data",{nom:"nom",data:"data"},`.data >= "${T}"`));
E("Quina va ser l'última que vam fer?", {nom:"s",data:"d"}, [s], X(s,"max_by","data",{nom:"nom",data:"data"},done));
E("Quina és la més curta i quan va ser?", {nom:"s",data:"d"}, [s], X(s,"min_by","quilometres",{nom:"nom",data:"data"}));
E("Quantes sortides falten i quants quilòmetres sumen?", {total:"i",quilometres:"n"}, [s], `{total: ([.${s}[]${sel(`.data > "${T}"`)}] | length), quilometres: (([.${s}[]${sel(`.data > "${T}"`)} | .quilometres] | add) // 0)}`);
E("Quina té més desnivell i quants quilòmetres fa?", {nom:"s",quilometres:"n"}, [s], X(s,"max_by","desnivell",{nom:"nom",quilometres:"quilometres"}));
E("Quantes bicis de lloguer tenim i quantes sortides hi ha programades?", {bicis:"i",sortides:"i"}, [s,"flota"], `{bicis: (.flota | length), sortides: ([.${s}[]${sel(`.data > "${T}" and (.cancellada | not)`)}] | length)}`);
E("Què fem demà?", {sortides:"a"}, [s], L(s,"nom",`.data == "2026-12-10"`,"sortides"));
E("Quantes sortides hem fet els últims 7 dies?", {total:"i"}, [s], C(s,dr("data","2026-12-02",T)+" and (.cancellada | not)"));
U("Qui porta els entrepans?", {qui:"s"});
U("Quin temps farà dissabte?", {temps:"s"});
}

// ---------- 5 socis
tools.push({ name: "Quotes de socis", queries: [
 { name: "socis", description: "Els socis del club amb el nom, el tipus de quota, les persones que hi compten, la quota en euros, si han pagat i el dia que es van fer socis." },
 { name: "quotes_pagades", description: "Els pagaments de quotes amb el soci, els euros, el dia i la forma de pagament." }] });
R("socis", ["nom","tipus","persones","quota","pagat","data_alta"], [
 ["Família Ribera","familiar",4,60,true,"2026-11-02"],["Joan Marquès","individual",1,30,true,"2026-11-10"],
 ["Eva Torrent","jove",1,15,false,"2026-11-18"],["Família Casals","familiar",3,60,false,"2026-12-01"],
 ["Teresa Olivé","individual",1,30,true,"2026-12-02"],["Pere Bonet","individual",1,30,false,"2026-12-05"],
 ["Guillem Vidal","jove",1,15,true,"2026-12-07"],["Montse Prats","individual",1,30,true,"2026-12-09"],
 ["Família Anglada","familiar",5,60,false,"2026-11-25"],["Aleix Ferrer","jove",1,15,true,"2026-12-11"]]);
R("quotes_pagades", ["soci","euros","data","forma"], [
 ["Família Ribera",60,"2026-11-03","bizum"],["Joan Marquès",30,"2026-11-10","efectiu"],["Teresa Olivé",30,"2026-12-02","transferència"],
 ["Guillem Vidal",15,"2026-12-07","bizum"],["Montse Prats",30,"2026-12-09","efectiu"],["Aleix Ferrer",15,"2026-12-08","bizum"]]);
{ const s="socis", q="quotes_pagades";
E("Quant paga la família Ribera?", {euros:"n"}, [s], O(s,nm("nom","ribera"),{euros:"quota"}));
E("En Pere ja ha pagat?", {pagat:"b"}, [s], O(s,nm("nom","pere"),{pagat:"pagat"}));
E("Quantes persones són a la família Anglada?", {persones:"i"}, [s], O(s,nm("nom","anglada"),{persones:"persones"}));
E("Quan es va fer soci en Joan?", {data:"d"}, [s], O(s,nm("nom","joan"),{data:"data_alta"}));
E("Com va pagar la Teresa?", {forma:"s"}, [q], O(q,nm("soci","teresa"),{forma:"forma"}));
E("Quina quota té l'Eva?", {tipus:"s"}, [s], O(s,nm("nom","eva"),{tipus:"tipus"}));
E("Quants socis tenim?", {total:"i"}, [s], `{total: (.${s} | length)}`);
E("Quants socis són joves?", {total:"i"}, [s], C(s,eq("tipus","jove")));
E("Quants socis encara no han pagat?", {total:"i"}, [s], C(s,".pagat | not"));
E("Quants socis s'han apuntat aquesta setmana?", {total:"i"}, [s], C(s,dr("data_alta","2026-12-07","2026-12-13")));
E("Quants pagaments hem rebut els últims 7 dies?", {total:"i"}, [q], C(q,dr("data","2026-12-02",T)));
E("Quanta gent hi ha entre tots els socis?", {total:"i"}, [s], S(s,"persones",null,"total"));
E("Quants diners ens falta cobrar?", {euros:"n"}, [s], S(s,"quota",".pagat | not","euros"));
E("Quant ha entrat per quotes?", {euros:"n"}, [q], S(q,"euros",null,"euros"));
E("Quant hem cobrat per bizum?", {euros:"n"}, [q], S(q,"euros",eq("forma","bizum"),"euros"));
E("Quant vam cobrar el mes passat?", {euros:"n"}, [q], S(q,"euros",dr("data","2026-11-01","2026-11-30"),"euros"));
E("Quant vam cobrar la setmana passada?", {euros:"n"}, [q], S(q,"euros",dr("data","2026-11-30","2026-12-06"),"euros"));
E("Qui no ha pagat encara?", {socis:"a"}, [s], L(s,"nom",".pagat | not","socis"));
E("Quins socis no són joves?", {socis:"a"}, [s], L(s,"nom",'(.tipus | ascii_downcase) != "jove"',"socis"));
E("Qui ha pagat en efectiu?", {socis:"a"}, [q], L(q,"soci",eq("forma","efectiu"),"socis"));
E("Qui és l'últim que s'ha fet soci?", {nom:"s",data:"d"}, [s], X(s,"max_by","data_alta",{nom:"nom",data:"data_alta"},`.data_alta <= "${T}"`));
E("Qui és el soci més antic i quan es va apuntar?", {nom:"s",data:"d"}, [s], X(s,"min_by","data_alta",{nom:"nom",data:"data_alta"}));
E("Quina és la família més gran i quanta gent hi ha?", {nom:"s",persones:"i"}, [s], X(s,"max_by","persones",{nom:"nom",persones:"persones"}));
E("Quin ha estat el darrer pagament i de quant?", {soci:"s",euros:"n"}, [q], X(q,"max_by","data",{soci:"soci",euros:"euros"}));
E("Quants socis són familiars i quanta gent sumen?", {total:"i",persones:"i"}, [s], `{total: ([.${s}[]${sel(eq("tipus","familiar"))}] | length), persones: (([.${s}[]${sel(eq("tipus","familiar"))} | .persones] | add) // 0)}`);
E("Quant va pagar en Joan i com ho va fer?", {euros:"n",forma:"s"}, [q], O(q,nm("soci","joan"),{euros:"euros",forma:"forma"}));
E("Quants diners ens deuen els socis i quants lloguers no s'han tornat?", {euros:"n",total:"i"}, [s,"lloguers"], `{euros: (([.${s}[]${sel(".pagat | not")} | .quota] | add) // 0), total: ([.lloguers[]${sel(".ha_tornat | not")}] | length)}`);
E("Qui ha pagat ahir?", {socis:"a"}, [q], L(q,"soci",`.data == "2026-12-08"`,"socis"));
E("Quants socis tenim i quants diners hem cobrat?", {total:"i",euros:"n"}, [s,q], `{total: (.${s} | length), euros: (([.${q}[] | .euros] | add) // 0)}`);
U("Quants socis tenim a Girona?", {total:"i"});
U("Qui és el president del club?", {nom:"s"});
}

// ---------- 6 segona mà
tools.push({ name: "Segona mà", queries: [
 { name: "articles", description: "Els articles de segona mà amb el nom, el preu en euros, el pes en quilos, qui el ven, si ja s'ha venut i el dia que es va penjar l'anunci." }] });
R("articles", ["article","preu","pes_quilos","venedor","venut","data_publicat"], [
 ["Quadre de carretera",120,2,"Marc Pujol",false,"2026-12-01"],["Rodes de muntanya",80,3.5,"Laia Camps",true,"2026-11-20"],
 ["Casc per a adult",15,0.5,"Pau Ferrer",true,"2026-12-03"],["Portaequipatges",25,1,"Núria Vidal",false,"2026-12-06"],
 ["Bicicleta infantil",40,8.5,"Marc Pujol",true,"2026-11-05"],["Sella de cuir",30,0.5,"Sílvia Roca",false,"2026-12-08"],
 ["Bomba de peu",10,1,"Pau Ferrer",true,"2026-12-07"],["Cistella del davant",12,1,"Núria Vidal",false,"2026-12-09"],
 ["Bicicleta plegable",150,12,"Oriol Ribes",false,"2026-11-28"],["Cadenat",8,0.5,"Laia Camps",true,"2026-12-02"],
 ["Manillar de carretera",18,0.5,"Sílvia Roca",false,"2026-12-04"]]);
{ const a="articles";
E("Quant demanen pel casc?", {euros:"n"}, [a], O(a,nm("article","casc"),{euros:"preu"}));
E("Qui ven la sella?", {venedor:"s"}, [a], O(a,nm("article","sella"),{venedor:"venedor"}));
E("Quant pesa la bicicleta plegable?", {quilos:"n"}, [a], O(a,nm("article","plegable"),{quilos:"pes_quilos"}));
E("Ja s'ha venut el quadre?", {venut:"b"}, [a], O(a,nm("article","quadre"),{venut:"venut"}));
E("Quan va penjar l'anunci de la bomba?", {data:"d"}, [a], O(a,nm("article","bomba"),{data:"data_publicat"}));
E("Quantes coses tenim anunciades?", {total:"i"}, [a], `{total: (.${a} | length)}`);
E("Quantes coses no s'han venut?", {total:"i"}, [a], C(a,".venut | not"));
E("Quantes coses ven en Pau?", {total:"i"}, [a], C(a,nm("venedor","pau")));
E("Quantes coses ha penjat la Núria?", {total:"i"}, [a], C(a,nm("venedor","núria")));
E("Quant val el que ha penjat la Núria?", {euros:"n"}, [a], S(a,"preu",nm("venedor","núria"),"euros"));
E("Quants anuncis s'han penjat aquesta setmana?", {total:"i"}, [a], C(a,dr("data_publicat","2026-12-07","2026-12-13")));
E("Quants anuncis es van penjar el mes passat?", {total:"i"}, [a], C(a,dr("data_publicat","2026-11-01","2026-11-30")));
E("Quants diners hem fet amb el que s'ha venut?", {euros:"n"}, [a], S(a,"preu",".venut","euros"));
E("Quant val tot el que queda per vendre?", {euros:"n"}, [a], S(a,"preu",".venut | not","euros"));
E("Quants quilos n'hem tret, de tot el que s'ha venut?", {quilos:"n"}, [a], S(a,"pes_quilos",".venut","quilos"));
E("Quant sumen els anuncis penjats aquesta setmana?", {euros:"n"}, [a], S(a,"preu",dr("data_publicat","2026-12-07","2026-12-13"),"euros"));
E("Quant valen els anuncis de la setmana passada?", {euros:"n"}, [a], S(a,"preu",dr("data_publicat","2026-11-30","2026-12-06"),"euros"));
E("Què ven la Sílvia?", {articles:"a"}, [a], L(a,"article",nm("venedor","sílvia"),"articles"));
E("Què no s'ha venut encara?", {articles:"a"}, [a], L(a,"article",".venut | not","articles"));
E("Què costa menys de 15 euros?", {articles:"a"}, [a], L(a,"article",".preu < 15","articles"));
E("Què és el més car i de qui és?", {article:"s",venedor:"s"}, [a], X(a,"max_by","preu",{article:"article",venedor:"venedor"}));
E("Què és el més barat i quant costa?", {article:"s",euros:"n"}, [a], X(a,"min_by","preu",{article:"article",euros:"preu"}));
E("Quina cosa pesa més i quant?", {article:"s",quilos:"n"}, [a], X(a,"max_by","pes_quilos",{article:"article",quilos:"pes_quilos"}));
E("Quin és l'últim anunci i quan es va penjar?", {article:"s",data:"d"}, [a], X(a,"max_by","data_publicat",{article:"article",data:"data_publicat"},`.data_publicat <= "${T}"`));
E("Quin és l'anunci més antic?", {article:"s",data:"d"}, [a], X(a,"min_by","data_publicat",{article:"article",data:"data_publicat"}));
E("Quantes coses hem venut i quants diners n'hem tret?", {total:"i",euros:"n"}, [a], `{total: ([.${a}[]${sel(".venut")}] | length), euros: (([.${a}[]${sel(".venut")} | .preu] | add) // 0)}`);
E("Quant val la bicicleta infantil i qui la venia?", {euros:"n",venedor:"s"}, [a], O(a,nm("article","infantil"),{euros:"preu",venedor:"venedor"}));
E("Quantes coses queden per vendre i quantes feines hi ha a la cua del taller?", {articles:"i",cua:"i"}, [a,"feines_taller"], `{articles: ([.${a}[]${sel(".venut | not")}] | length), cua: ([.feines_taller[]${sel('.estat == "a la cua"')}] | length)}`);
E("Què s'ha penjat ahir?", {articles:"a"}, [a], L(a,"article",`.data_publicat == "2026-12-08"`,"articles"));
U("Quanta gent ha vist l'anunci del quadre?", {total:"i"});
U("On es pot recollir el casc?", {lloc:"s"});
}

// ---------- verify
const recs = Object.assign({}, data);
const out = { date: T, tools, examples: ex };
const keep = [], bad = [];
ex.forEach((e, i) => {
  if (e.filter === null) { keep.push(e); console.log(i, "NULL", e.question); return; }
  const input = {}; e.queries.forEach(q => { if (!recs[q]) throw new Error("no query " + q); input[q] = recs[q]; });
  const r = cp.spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input) });
  const o = r.stdout.toString().trim();
  let ok = r.status === 0;
  if (ok) { try { const j = JSON.parse(o); ok = Object.keys(j).sort().join() === Object.keys(e.schema.properties).sort().join() && !Object.values(j).some(v => v === null); } catch { ok = false; } }
  console.log(i, ok ? "OK" : "BAD", e.question, "=>", o || r.stderr.toString());
  (ok ? keep : bad).push(e);
});
out.examples = keep;
fs.writeFileSync(__dirname + "/t49.json", JSON.stringify(out, null, 1));
console.log("keep", keep.length, "bad", bad.length);
