const A = {
  P: "estades_mascotes", D: "donacions", V: "vendes_botiga", T: "torns_banc", I: "entrades_aliments",
  N: "neteges_platja", C: "classes_catala", L: "alumnes_catala", R: "reunions_mentoria", M: "mentors",
};
const r = (keys, rows) => rows.map((row) => Object.fromEntries(keys.map((k, i) => [k, row[i]])));

const tools = [
  { name: "Cangurs de mascotes", queries: [
    { name: A.P, description: "Torna les estades de mascotes a casa d'un veí: nom de la mascota, espècie, propietari, cuidador, data d'inici i nombre de dies.",
      records: r(["mascota","especie","propietari","cuidador","data_inici","dies"], [
        ["Lluna","gat","Marta Puig","Jordi Roca","2027-04-20",3],
        ["Toby","gos","Pere Vidal","Anna Soler","2027-04-28",5],
        ["Nina","gat","Laia Ferrer","Jordi Roca","2027-05-08",2],
        ["Rocky","gos","Marta Puig","Clàudia Mas","2027-05-17",4],
        ["Piu","ocell","Joan Serra","Anna Soler","2027-05-24",7],
        ["Mel","conill","Laia Ferrer","Pau Costa","2027-05-28",3],
        ["Toby","gos","Pere Vidal","Jordi Roca","2027-06-03",6],
        ["Lluna","gat","Marta Puig","Anna Soler","2027-06-12",4],
        ["Bruna","gos","Núria Camps","Pau Costa","2027-06-20",10],
        ["Nina","gat","Laia Ferrer","Clàudia Mas","2027-07-02",3]]) }] },
  { name: "Botiga solidària", queries: [
    { name: A.D, description: "Torna les coses donades a la botiga: article, categoria, qui ho dona, data de recollida, preu de l'etiqueta en euros i si ja és exposat.",
      records: r(["article","categoria","donant","data_recollida","preu_etiqueta","exposat"], [
        ["Abric de llana","roba","Montserrat Pons","2027-04-19",12,true],
        ["Lot de plats","vaixella","Ramon Gil","2027-04-30",8,true],
        ["Bicicleta infantil","joguines","Eva Torres","2027-05-05",25,true],
        ["Novel·les en català","llibres","Montserrat Pons","2027-05-12",6,true],
        ["Cafetera italiana","cuina","Ramon Gil","2027-05-20",5,true],
        ["Vestit de festa","roba","Laura Bosch","2027-05-24",18,false],
        ["Puzle 1000 peces","joguines","Eva Torres","2027-05-26",4,false],
        ["Rellotge de paret","decoració","Sergi Mir","2027-05-27",15,false],
        ["Samarretes de cotó","roba","Laura Bosch","2027-05-28",9,false],
        ["Còmics d'Astèrix","llibres","Sergi Mir","2027-06-02",7,false],
        ["Llum de peu","decoració","Montserrat Pons","2027-06-08",20,false]]) },
    { name: A.V, description: "Torna la caixa de cada dia d'obertura: data, euros ingressats i nombre de tiquets.",
      records: r(["data","euros","tiquets"], [
        ["2027-05-14",112,18],["2027-05-15",164,26],["2027-05-17",58,9],["2027-05-19",73,12],["2027-05-21",96,15],
        ["2027-05-22",181,29],["2027-05-24",64,10],["2027-05-25",79,13],["2027-05-26",88,14]]) }] },
  { name: "Torns del banc d'aliments", queries: [
    { name: A.T, description: "Torna els torns de voluntariat: data, franja del dia, voluntari, tasca i hores.",
      records: r(["data","franja","voluntari","tasca","hores"], [
        ["2027-04-22","matí","Carme Ribas","descàrrega",3],
        ["2027-04-29","tarda","Oriol Camps","repartiment",4],
        ["2027-05-06","matí","Carme Ribas","classificació",3],
        ["2027-05-13","tarda","Biel Serra","repartiment",4],
        ["2027-05-20","matí","Oriol Camps","descàrrega",3],
        ["2027-05-24","tarda","Sílvia Dalmau","classificació",2],
        ["2027-05-25","matí","Carme Ribas","repartiment",4],
        ["2027-05-27","tarda","Biel Serra","classificació",3],
        ["2027-05-29","matí","Oriol Camps","descàrrega",3],
        ["2027-06-03","tarda","Sílvia Dalmau","repartiment",4],
        ["2027-06-05","matí","Carme Ribas","descàrrega",3],
        ["2027-06-10","tarda","Biel Serra","repartiment",4]]) },
    { name: A.I, description: "Torna les entrades de menjar al magatzem: data, proveïdor, producte i quilos.",
      records: r(["data","proveidor","producte","kilos"], [
        ["2027-05-06","Mercabarna","fruita",420],["2027-05-13","Súper del Raval","llet",180],["2027-05-14","Forn Casals","pa",60],
        ["2027-05-20","Mercabarna","verdura",380],["2027-05-21","Escola Mirasol","llegums",95],["2027-05-25","Súper del Raval","arròs",240],
        ["2027-05-26","Forn Casals","pa",55],["2027-06-01","Mercabarna","fruita",400]]) }] },
  { name: "Neteges de platja", queries: [
    { name: A.N, description: "Torna les neteges de platja: data, platja, qui l'organitza, llista de gent apuntada i places disponibles.",
      records: r(["data","platja","organitza","apuntats","places"], [
        ["2027-04-24","Platja d'Aro","Mireia Pujol",["Mireia Pujol","Ferran Vila","Joana Roig"],20],
        ["2027-05-01","Cala Montgó","Ferran Vila",["Ferran Vila","Lluís Prat"],15],
        ["2027-05-08","Platja de Pals","Mireia Pujol",["Mireia Pujol","Joana Roig","Marc Sala","Lluís Prat"],25],
        ["2027-05-15","Cala Montgó","Joana Roig",["Joana Roig","Marc Sala"],15],
        ["2027-05-22","Platja d'Aro","Mireia Pujol",["Mireia Pujol","Ferran Vila","Marc Sala","Anna Pons"],20],
        ["2027-05-29","Platja de Pals","Ferran Vila",["Ferran Vila","Joana Roig","Anna Pons"],25],
        ["2027-06-05","Cala Montgó","Mireia Pujol",["Mireia Pujol","Lluís Prat"],15],
        ["2027-06-12","Platja d'Aro","Joana Roig",["Joana Roig"],20],
        ["2027-06-19","Platja de Pals","Marc Sala",["Marc Sala","Anna Pons","Ferran Vila","Lluís Prat","Joana Roig"],25]]) }] },
  { name: "Català per a persones refugiades", queries: [
    { name: A.C, description: "Torna les classes de català: data, nivell, professora, aula i nombre d'inscrits.",
      records: r(["data","nivell","professora","aula","inscrits"], [
        ["2027-04-21","inicial","Rosa Vidal","aula 1",9],
        ["2027-04-28","mitjà","Teresa Cunill","aula 2",7],
        ["2027-05-05","inicial","Rosa Vidal","aula 1",11],
        ["2027-05-12","mitjà","Teresa Cunill","aula 2",8],
        ["2027-05-19","inicial","Rosa Vidal","aula 3",10],
        ["2027-05-25","avançat","Helena Mas","aula 2",6],
        ["2027-05-26","inicial","Rosa Vidal","aula 1",12],
        ["2027-05-28","mitjà","Teresa Cunill","aula 2",9],
        ["2027-06-02","avançat","Helena Mas","aula 2",7],
        ["2027-06-04","inicial","Rosa Vidal","aula 1",11],
        ["2027-06-09","mitjà","Teresa Cunill","aula 3",8]]) },
    { name: A.L, description: "Torna l'alumnat de les classes: nom, país d'origen, nivell i data d'inici.",
      records: r(["nom","pais","nivell","data_inici"], [
        ["Olena","Ucraïna","inicial","2027-04-19"],["Ahmed","Síria","mitjà","2027-04-20"],["Mariam","Síria","inicial","2027-04-26"],
        ["Yaroslav","Ucraïna","avançat","2027-05-03"],["Fatou","Senegal","inicial","2027-05-10"],["Kateryna","Ucraïna","mitjà","2027-05-17"],
        ["Omar","Marroc","inicial","2027-05-24"],["Salma","Marroc","mitjà","2027-06-01"]]) }] },
  { name: "Mentoria de joves", queries: [
    { name: A.R, description: "Torna les reunions de mentoria: data, mentor, jove, tema, minuts i si ja s'ha fet.",
      records: r(["data","mentor","jove","tema","minuts","feta"], [
        ["2027-04-20","Josep Alsina","Paula","currículum",45,true],
        ["2027-04-27","Neus Ferrer","Arnau","entrevistes",65,true],
        ["2027-05-04","Josep Alsina","Paula","estudis",30,true],
        ["2027-05-11","Neus Ferrer","Arnau","entrevistes",50,true],
        ["2027-05-18","Josep Alsina","Hugo","currículum",40,true],
        ["2027-05-25","Neus Ferrer","Sara","estudis",60,true],
        ["2027-05-26","Josep Alsina","Paula","pràctiques",45,true],
        ["2027-05-28","Neus Ferrer","Arnau","pràctiques",60,false],
        ["2027-06-01","Josep Alsina","Hugo","entrevistes",45,false],
        ["2027-06-08","Neus Ferrer","Sara","pràctiques",50,false],
        ["2027-06-15","Josep Alsina","Paula","estudis",35,false]]) },
    { name: A.M, description: "Torna els mentors: nom, especialitat, ciutat i llista de joves que acompanyen.",
      records: r(["nom","especialitat","ciutat","joves"], [
        ["Josep Alsina","informàtica","Granollers",["Paula","Hugo"]],
        ["Neus Ferrer","disseny","Vic",["Arnau","Sara"]],
        ["Pol Casas","comerç","Manresa",["Dani"]],
        ["Montse Riera","infermeria","Girona",["Aina","Marta"]],
        ["Quim Soler","enginyeria","Terrassa",["Jan"]],
        ["Rita Vendrell","dret","Reus",["Ona"]]]) }] },
];

const TY = { s: "string", n: "number", i: "integer", b: "boolean" };
function schema(props) {
  const p = {};
  for (const [k, v] of Object.entries(props)) {
    if (v === "d") p[k] = { type: "string", description: "AAAA-MM-DD" };
    else if (v === "l") p[k] = { type: "array", items: { type: "string" } };
    else p[k] = { type: TY[v] };
  }
  return { type: "object", properties: p, required: Object.keys(props) };
}
const examples = [];
function X(question, props, filter) {
  let queries = [], f = null;
  if (filter !== null) {
    f = filter;
    for (const [t, n] of Object.entries(A)) {
      if (filter.includes("@" + t)) { queries.push(n); f = f.split("@" + t).join("." + n); }
    }
  }
  examples.push({ question, schema: schema(props), queries, filter: f });
}
module.exports = { tools, X, examples, A };
