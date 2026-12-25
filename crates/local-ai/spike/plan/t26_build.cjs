const fs = require("fs");
const { spawnSync } = require("child_process");
const DATE = "2027-06-22";
const OUT = __dirname + "/t26.json";

const G = ".sortides_gegants", P = ".parades_festa", V = ".votacions_assemblea",
  T = ".tasques_castanyada", L = ".vendes_llibres", C = ".concerts_gira";
const NAMES = { "@G": G, "@P": P, "@V": V, "@T": T, "@L": L, "@C": C };

const sortides = [
  ["2027-05-16", "Vilafranca", ["Marta", "Jordi"], 120, true],
  ["2027-05-23", "Sitges", ["Pau", "Núria"], 90, true],
  ["2027-05-30", "Berga", ["Pau", "Jordi", "Laia"], 200, true],
  ["2027-06-06", "Valls", ["Marta", "Laia"], 110, true],
  ["2027-06-13", "Manresa", ["Núria", "Jordi"], 95, true],
  ["2027-06-20", "Igualada", ["Jordi", "Pau"], 80, true],
  ["2027-06-24", "Vic", ["Pau", "Marta"], 130, true],
  ["2027-06-27", "Tarragona", ["Núria", "Laia"], 150, false],
  ["2027-07-04", "Reus", ["Marta", "Jordi"], 140, true],
  ["2027-07-11", "Olot", ["Laia", "Pau"], 210, false],
].map(([data, lloc, portadors, euros_autocar, confirmada]) => ({ data, lloc, portadors, euros_autocar, confirmada }));

const parades = [
  ["Coques i pastissos", "Roser", "menjar", 240, "2027-05-22"],
  ["Cervesa artesana", "Biel", "beguda", 310, "2027-05-22"],
  ["Joc de l'oca gegant", "Anna", "joc", 60, "2027-06-05"],
  ["Ceràmica del poble", "Quim", "artesania", 150, "2027-06-05"],
  ["Botifarrada", "Biel", "menjar", 420, "2027-06-19"],
  ["Orxata i granissats", "Roser", "beguda", 130, "2027-06-19"],
  ["Tómbola", "Anna", "joc", 95, "2027-06-21"],
  ["Espelmes i sabons", "Quim", "artesania", 0, "2027-06-26"],
  ["Entrepans de truita", "Roser", "menjar", 0, "2027-06-27"],
  ["Mojitos sense alcohol", "Anna", "beguda", 0, "2027-07-03"],
].map(([parada, responsable, categoria, euros_cobrats, dia]) => ({ parada, responsable, categoria, euros_cobrats, dia }));

const votacions = [
  ["Arranjar la font", "2027-05-18", 42, 11, "aprovada", "Mercè"],
  ["Prohibir cotxes a la plaça", "2027-05-25", 20, 35, "rebutjada", "Ramon"],
  ["Nou horari de la biblioteca", "2027-06-01", 38, 9, "aprovada", "Mercè"],
  ["Comprar un escenari", "2027-06-08", 29, 30, "rebutjada", "Jaume"],
  ["Pla de reciclatge", "2027-06-11", 27, 26, "aprovada", "Carla"],
  ["Pressupost de la festa major", "2027-06-15", 51, 4, "aprovada", "Jaume"],
  ["Més papereres al carrer", "2027-06-22", 33, 6, "aprovada", "Carla"],
  ["Tancar el parc a la nit", "2027-06-29", 0, 0, "pendent", "Ramon"],
  ["Horts comunitaris", "2027-07-06", 0, 0, "pendent", "Carla"],
  ["Camí escolar segur", "2027-07-13", 0, 0, "pendent", "Mercè"],
].map(([tema, data, a_favor, en_contra, estat, proposa]) => ({ tema, data, a_favor, en_contra, estat, proposa }));

const tasques = [
  ["Reservar el local", "Laia", "2027-05-20", true, 150],
  ["Demanar pressupost de castanyes", "Oriol", "2027-05-28", true, 320],
  ["Comprar panellets", "Oriol", "2027-06-03", true, 280],
  ["Imprimir els cartells", "Sílvia", "2027-06-10", true, 45],
  ["Buscar voluntaris", "Laia", "2027-06-18", true, 0],
  ["Llogar la torradora", "Dídac", "2027-06-24", false, 90],
  ["Comprar moniatos", "Sílvia", "2027-06-30", false, 60],
  ["Preparar la música", "Dídac", "2027-07-08", false, 120],
  ["Fer el sorteig", "Laia", "2027-07-15", false, 25],
  ["Avisar els veïns", "Oriol", "2027-07-22", false, 10],
].map(([tasca, qui_ho_fa, data_limit, feta, euros_previstos]) => ({ tasca, qui_ho_fa, data_limit, feta, euros_previstos }));

const vendes = [
  ["La plaça del Diamant", "Alba", 2, 36, "2027-05-20"],
  ["Mirall trencat", "Eloi", 1, 18, "2027-05-20"],
  ["Solitud", "Alba", 1, 14, "2027-05-29"],
  ["Tirant lo Blanc", "Berta", 1, 20, "2027-06-02"],
  ["El quadern gris", "Eloi", 3, 63, "2027-06-05"],
  ["Canigó", "Berta", 2, 24, "2027-06-05"],
  ["La plaça del Diamant", "Berta", 1, 18, "2027-06-12"],
  ["Tirant lo Blanc", "Alba", 1, 20, "2027-06-19"],
  ["El quadern gris", "Berta", 2, 42, "2027-06-20"],
  ["Solitud", "Eloi", 2, 28, "2027-06-21"],
  ["Mirall trencat", "Alba", 1, 18, "2027-06-22"],
].map(([titol, venedor, copies, euros, data]) => ({ titol, venedor, copies, euros, data }));

const concerts = [
  ["Banyoles", "2027-05-15", "19:00", 28, 400, ["Clara", "Martí"]],
  ["Girona", "2027-05-29", "20:30", 30, 600, ["Clara"]],
  ["Figueres", "2027-06-05", "18:00", 26, 350, ["Martí", "Neus"]],
  ["Lleida", "2027-06-12", "21:00", 29, 500, ["Neus"]],
  ["Tortosa", "2027-06-19", "19:30", 27, 450, ["Clara", "Neus"]],
  ["Cervera", "2027-06-23", "12:00", 25, 300, ["Martí"]],
  ["Tarragona", "2027-06-27", "11:00", 25, 280, ["Neus"]],
  ["Palma", "2027-07-03", "20:00", 30, 800, ["Clara", "Martí"]],
  ["Maó", "2027-07-04", "19:00", 22, 650, ["Neus"]],
  ["Perpinyà", "2027-07-10", "21:30", 28, 700, ["Clara", "Neus"]],
  ["Andorra la Vella", "2027-07-17", "18:30", 24, 550, ["Martí", "Neus"]],
].map(([lloc, data, hora, cantants, euros_cache, solistes]) => ({ lloc, data, hora, cantants, euros_cache, solistes }));

const tools = [
  { name: "Sortides dels gegants", queries: [{ name: "sortides_gegants",
    description: "Torna les sortides dels gegants amb la data, el lloc, els portadors (una llista de persones), l'import de l'autocar en euros i si la sortida està confirmada.",
    records: sortides }] },
  { name: "Parades de la festa", queries: [{ name: "parades_festa",
    description: "Torna les parades de la festa major amb el nom de la parada, qui se n'encarrega, la categoria (menjar, beguda, joc o artesania), els euros cobrats i el dia.",
    records: parades }] },
  { name: "Votacions del poble", queries: [{ name: "votacions_assemblea",
    description: "Torna les votacions de l'assemblea del poble amb el tema, la data, els vots a favor, els vots en contra, l'estat (aprovada, rebutjada o pendent) i qui ho proposa.",
    records: votacions }] },
  { name: "Preparatius de la castanyada", queries: [{ name: "tasques_castanyada",
    description: "Torna les tasques per preparar la castanyada amb el nom de la tasca, qui l'ha de fer, la data límit, si ja està feta i els euros previstos.",
    records: tasques }] },
  { name: "Parada de llibres", queries: [{ name: "vendes_llibres",
    description: "Torna les vendes de la parada de llibres de Sant Jordi amb el títol, qui l'ha venut, els exemplars, els euros cobrats i la data.",
    records: vendes }] },
  { name: "Gira del cor", queries: [{ name: "concerts_gira",
    description: "Torna els concerts de la gira del cor amb el lloc, la data, l'hora, el nombre de cantants, els euros del cachet i els solistes (una llista de persones).",
    records: concerts }] },
];

const TY = { s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" },
  as: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
const examples = [];
function E(question, props, queries, filter) {
  const properties = {};
  for (const k of Object.keys(props)) properties[k] = TY[props[k]];
  if (filter !== null) for (const [k, v] of Object.entries(NAMES)) filter = filter.split(k).join(v);
  examples.push({ question, schema: { type: "object", properties, required: Object.keys(props) }, queries, filter });
}
const g = ["sortides_gegants"], p = ["parades_festa"], v = ["votacions_assemblea"], t = ["tasques_castanyada"],
  l = ["vendes_llibres"], c = ["concerts_gira"];
const W = `.data >= "2027-06-21" and .data <= "2027-06-27"`;
const LW = `.data >= "2027-06-14" and .data <= "2027-06-20"`;
const NW = `.data >= "2027-06-28" and .data <= "2027-07-04"`;
const MO = `.data >= "2027-06-01" and .data <= "2027-06-30"`;

// ---------- gegants
E("On van els gegants el 24 de juny?", { lloc: "s" }, g, `first(@G[] | select(.data == "2027-06-24")) | {lloc: .lloc}`);
E("Quant va costar l'autocar de Berga?", { euros: "n" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("berga"))) | {euros: .euros_autocar}`);
E("Està confirmada la sortida de Tarragona?", { confirmada: "b" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("tarragona"))) | {confirmada: .confirmada}`);
E("Quin dia vam anar a Sitges?", { data: "d" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("sitges"))) | {data: .data}`);
E("Qui porta els gegants a Olot?", { portadors: "as" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("olot"))) | {portadors: .portadors}`);
E("Preu de l'autocar cap a Manresa", { euros: "n" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("manresa"))) | {euros: .euros_autocar}`);
E("Data de la sortida a Reus", { data: "d" }, g, `first(@G[] | select(.lloc | ascii_downcase | contains("reus"))) | {data: .data}`);
E("Nombre total de sortides registrades", { total: "i" }, g, `{total: (@G | length)}`);
E("Quantes vegades hi va la Marta?", { total: "i" }, g, `{total: ([@G[] | select(any(.portadors[]; ascii_downcase == "marta"))] | length)}`);
E("Nombre de sortides sense confirmar", { total: "i" }, g, `{total: ([@G[] | select(.confirmada | not)] | length)}`);
E("Quantes sortides tenim a partir del juliol?", { total: "i" }, g, `{total: ([@G[] | select(.data >= "2027-07-01")] | length)}`);
E("Total d'euros d'autocar de les sortides confirmades", { euros: "n" }, g, `{euros: (([@G[] | select(.confirmada) | .euros_autocar] | add) // 0)}`);
E("Quant ens ha costat l'autocar en total?", { euros: "n" }, g, `{euros: (([@G[] | .euros_autocar] | add) // 0)}`);
E("Quin preu mitjà tenen els autocars?", { euros: "n" }, g, `{euros: ([@G[] | .euros_autocar] | add / length)}`);
E("Quant val de mitjana l'autocar quan ve en Pau?", { euros: "n" }, g, `{euros: ([@G[] | select(any(.portadors[]; ascii_downcase == "pau")) | .euros_autocar] | add / length)}`);
E("Quins llocs visita en Jordi?", { llocs: "as" }, g, `{llocs: [@G[] | select(any(.portadors[]; ascii_downcase == "jordi")) | .lloc]}`);
E("Llista de llocs de les sortides sense confirmar", { llocs: "as" }, g, `{llocs: [@G[] | select(.confirmada | not) | .lloc]}`);
E("Dates de les sortides de més de 130 euros", { dates: "as" }, g, `{dates: [@G[] | select(.euros_autocar > 130) | .data]}`);
E("On anem el juliol?", { llocs: "as" }, g, `{llocs: [@G[] | select(.data >= "2027-07-01" and .data <= "2027-07-31") | .lloc]}`);
E("Quina és la sortida més cara?", { lloc: "s", euros: "n" }, g, `@G | max_by(.euros_autocar) | {lloc: .lloc, euros: .euros_autocar}`);
E("Data i lloc de la propera sortida programada", { data: "d", lloc: "s" }, g, `[@G[] | select(.data >= "${DATE}")] | min_by(.data) | {data: .data, lloc: .lloc}`);
E("Sortida amb l'autocar més barat", { lloc: "s", euros: "n" }, g, `@G | min_by(.euros_autocar) | {lloc: .lloc, euros: .euros_autocar}`);
E("Quines sortides tenim aquesta setmana?", { llocs: "as" }, g, `{llocs: [@G[] | select(${W}) | .lloc]}`);
E("Quantes sortides vam fer la setmana passada?", { total: "i" }, g, `{total: ([@G[] | select(${LW})] | length)}`);
E("Import d'autocar de la setmana següent", { euros: "n" }, g, `{euros: (([@G[] | select(${NW}) | .euros_autocar] | add) // 0)}`);
E("Hi ha sortida demà?", { hi_ha: "b" }, g, `{hi_ha: any(@G[]; .data == "2027-06-23")}`);
E("Quin és el proper lloc i quant costa l'autocar?", { lloc: "s", euros: "n" }, g, `[@G[] | select(.data >= "${DATE}")] | min_by(.data) | {lloc: .lloc, euros: .euros_autocar}`);
E("Quantes sortides porta la Núria i què sumen els autocars?", { total: "i", euros: "n" }, g, `{total: ([@G[] | select(any(.portadors[]; ascii_downcase == "núria"))] | length), euros: (([@G[] | select(any(.portadors[]; ascii_downcase == "núria")) | .euros_autocar] | add) // 0)}`);
E("On van els gegants el 24 de juny i qui té la tómbola?", { lloc: "s", responsable: "s" }, [...g, ...p], `{lloc: (first(@G[] | select(.data == "2027-06-24")) | .lloc), responsable: (first(@P[] | select(.parada | ascii_downcase | contains("tómbola"))) | .responsable)}`);
E("Quin gegant és el més alt?", { gegant: "s" }, [], null);

// ---------- parades
E("Qui porta la tómbola?", { responsable: "s" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("tómbola"))) | {responsable: .responsable}`);
E("Quant va cobrar la botifarrada?", { euros: "n" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("botifarrada"))) | {euros: .euros_cobrats}`);
E("Quin dia és la parada d'orxata?", { dia: "d" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("orxata"))) | {dia: .dia}`);
E("De quin tipus és la parada de ceràmica?", { categoria: "s" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("ceràmica"))) | {categoria: .categoria}`);
E("Responsable de la parada de cervesa", { responsable: "s" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("cervesa"))) | {responsable: .responsable}`);
E("Quan fan els mojitos?", { dia: "d" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("mojitos"))) | {dia: .dia}`);
E("Euros cobrats per la parada de coques", { euros: "n" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("coques"))) | {euros: .euros_cobrats}`);
E("Nombre total de parades registrades", { total: "i" }, p, `{total: (@P | length)}`);
E("Quantes parades porta la Roser?", { total: "i" }, p, `{total: ([@P[] | select((.responsable | ascii_downcase) == "roser")] | length)}`);
E("Nombre de parades de beguda", { total: "i" }, p, `{total: ([@P[] | select(.categoria == "beguda")] | length)}`);
E("Quantes parades encara no han cobrat res?", { total: "i" }, p, `{total: ([@P[] | select(.euros_cobrats == 0)] | length)}`);
E("Total d'euros cobrats per les parades d'en Biel", { euros: "n" }, p, `{euros: (([@P[] | select((.responsable | ascii_downcase) == "biel") | .euros_cobrats] | add) // 0)}`);
E("Quant hem cobrat entre totes les parades?", { euros: "n" }, p, `{euros: (([@P[] | .euros_cobrats] | add) // 0)}`);
E("Mitjana d'euros cobrats per les parades de menjar", { euros: "n" }, p, `{euros: ([@P[] | select(.categoria == "menjar") | .euros_cobrats] | add / length)}`);
E("Suma d'euros de les parades de joc", { euros: "n" }, p, `{euros: (([@P[] | select(.categoria == "joc") | .euros_cobrats] | add) // 0)}`);
E("Quines parades porta l'Anna?", { parades: "as" }, p, `{parades: [@P[] | select((.responsable | ascii_downcase) == "anna") | .parada]}`);
E("Responsables de les parades de beguda", { responsables: "as" }, p, `{responsables: [@P[] | select(.categoria == "beguda") | .responsable]}`);
E("Quines parades han cobrat més de 200 euros?", { parades: "as" }, p, `{parades: [@P[] | select(.euros_cobrats > 200) | .parada]}`);
E("Dates de les parades d'artesania", { dies: "as" }, p, `{dies: [@P[] | select(.categoria == "artesania") | .dia]}`);
E("Quina parada ha cobrat més?", { parada: "s", euros: "n" }, p, `@P | max_by(.euros_cobrats) | {parada: .parada, euros: .euros_cobrats}`);
E("Quina és la propera parada?", { parada: "s", dia: "d" }, p, `[@P[] | select(.dia >= "${DATE}")] | min_by(.dia) | {parada: .parada, dia: .dia}`);
E("Última parada celebrada fins avui", { parada: "s", dia: "d" }, p, `[@P[] | select(.dia <= "${DATE}")] | max_by(.dia) | {parada: .parada, dia: .dia}`);
E("Quines parades hi ha aquesta setmana?", { parades: "as" }, p, `{parades: [@P[] | select(.dia >= "2027-06-21" and .dia <= "2027-06-27") | .parada]}`);
E("Quants euros es van cobrar la setmana passada?", { euros: "n" }, p, `{euros: (([@P[] | select(.dia >= "2027-06-14" and .dia <= "2027-06-20") | .euros_cobrats] | add) // 0)}`);
E("Qui tenia parada ahir?", { responsable: "s" }, p, `first(@P[] | select(.dia == "2027-06-21")) | {responsable: .responsable}`);
E("Nombre de parades de la setmana vinent", { total: "i" }, p, `{total: ([@P[] | select(.dia >= "2027-06-28" and .dia <= "2027-07-04")] | length)}`);
E("Qui porta la botifarrada i quant ha cobrat?", { responsable: "s", euros: "n" }, p, `first(@P[] | select(.parada | ascii_downcase | contains("botifarrada"))) | {responsable: .responsable, euros: .euros_cobrats}`);
E("Quantes parades de joc hi ha i quant han cobrat?", { total: "i", euros: "n" }, p, `{total: ([@P[] | select(.categoria == "joc")] | length), euros: (([@P[] | select(.categoria == "joc") | .euros_cobrats] | add) // 0)}`);
E("Quant va cobrar la botifarrada i quants vots a favor va tenir el pressupost de la festa major?", { euros: "n", vots_a_favor: "i" }, [...p, ...v], `{euros: (first(@P[] | select(.parada | ascii_downcase | contains("botifarrada"))) | .euros_cobrats), vots_a_favor: (first(@V[] | select(.tema | ascii_downcase | contains("festa major"))) | .a_favor)}`);
E("Quanta gent va venir a la botifarrada?", { assistents: "i" }, [], null);

// ---------- votacions
E("Quants vots a favor va tenir la font?", { vots: "i" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("font"))) | {vots: .a_favor}`);
E("Va sortir endavant l'escenari?", { aprovada: "b" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("escenari"))) | {aprovada: (.estat == "aprovada")}`);
E("Qui va proposar el camí escolar?", { proposa: "s" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("camí escolar"))) | {proposa: .proposa}`);
E("Quin dia es vota el tema dels horts?", { data: "d" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("horts"))) | {data: .data}`);
E("Vots en contra de la proposta sobre els cotxes", { vots: "i" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("cotxes"))) | {vots: .en_contra}`);
E("En quin punt està el tema del parc?", { estat: "s" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("parc"))) | {estat: .estat}`);
E("Proponent de les papereres", { proposa: "s" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("papereres"))) | {proposa: .proposa}`);
E("Nombre total de votacions registrades", { total: "i" }, v, `{total: (@V | length)}`);
E("Quantes votacions ha proposat la Mercè?", { total: "i" }, v, `{total: ([@V[] | select((.proposa | ascii_downcase) == "mercè")] | length)}`);
E("Quantes propostes s'han rebutjat?", { total: "i" }, v, `{total: ([@V[] | select(.estat == "rebutjada")] | length)}`);
E("Quantes votacions falten encara?", { total: "i" }, v, `{total: ([@V[] | select(.estat == "pendent")] | length)}`);
E("Total de vots a favor de les propostes aprovades", { vots: "i" }, v, `{vots: (([@V[] | select(.estat == "aprovada") | .a_favor] | add) // 0)}`);
E("Quants vots en contra han sumat les propostes d'en Jaume?", { vots: "i" }, v, `{vots: (([@V[] | select((.proposa | ascii_downcase) == "jaume") | .en_contra] | add) // 0)}`);
E("Quants vots a favor tenen de mitjana les propostes aprovades?", { vots: "n" }, v, `{vots: ([@V[] | select(.estat == "aprovada") | .a_favor] | add / length)}`);
E("Quants vots en contra hi ha hagut entre totes?", { vots: "i" }, v, `{vots: (([@V[] | .en_contra] | add) // 0)}`);
E("Quins temes ha portat en Ramon?", { temes: "as" }, v, `{temes: [@V[] | select((.proposa | ascii_downcase) == "ramon") | .tema]}`);
E("Llista de temes rebutjats", { temes: "as" }, v, `{temes: [@V[] | select(.estat == "rebutjada") | .tema]}`);
E("Quines coses queden per votar?", { temes: "as" }, v, `{temes: [@V[] | select(.estat == "pendent") | .tema]}`);
E("Quines propostes han tingut més de 35 vots a favor?", { temes: "as" }, v, `{temes: [@V[] | select(.a_favor > 35) | .tema]}`);
E("Quina proposta ha tingut més vots a favor?", { tema: "s", vots: "i" }, v, `@V | max_by(.a_favor) | {tema: .tema, vots: .a_favor}`);
E("Votació propera programada", { tema: "s", data: "d" }, v, `[@V[] | select(.data >= "${DATE}")] | min_by(.data) | {tema: .tema, data: .data}`);
E("Quina proposta va rebre més vots en contra?", { tema: "s", vots: "i" }, v, `@V | max_by(.en_contra) | {tema: .tema, vots: .en_contra}`);
E("Quines votacions hi ha aquesta setmana?", { temes: "as" }, v, `{temes: [@V[] | select(${W}) | .tema]}`);
E("Quantes votacions es van fer la setmana passada?", { total: "i" }, v, `{total: ([@V[] | select(${LW})] | length)}`);
E("Què es vota la setmana que ve?", { tema: "s" }, v, `first(@V[] | select(${NW})) | {tema: .tema}`);
E("Vots a favor sumats de les votacions d'aquest mes", { vots: "i" }, v, `{vots: (([@V[] | select(${MO}) | .a_favor] | add) // 0)}`);
E("Qui va proposar la font i quin dia es va votar?", { proposa: "s", data: "d" }, v, `first(@V[] | select(.tema | ascii_downcase | contains("font"))) | {proposa: .proposa, data: .data}`);
E("Quantes propostes s'han aprovat i quantes rebutjat?", { aprovades: "i", rebutjades: "i" }, v, `{aprovades: ([@V[] | select(.estat == "aprovada")] | length), rebutjades: ([@V[] | select(.estat == "rebutjada")] | length)}`);
E("Quan es vota el tancament del parc i fins quan s'ha de llogar la torradora?", { data_votacio: "d", data_limit: "d" }, [...v, ...t], `{data_votacio: (first(@V[] | select(.tema | ascii_downcase | contains("parc"))) | .data), data_limit: (first(@T[] | select(.tasca | ascii_downcase | contains("torradora"))) | .data_limit)}`);
E("Qui ha parlat més estona a l'assemblea?", { qui: "s" }, [], null);

// ---------- castanyada
E("Qui s'encarrega dels panellets?", { qui: "s" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("panellets"))) | {qui: .qui_ho_fa}`);
E("Quan s'ha d'avisar els veïns?", { data: "d" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("veïns"))) | {data: .data_limit}`);
E("Ja hem llogat la torradora?", { feta: "b" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("torradora"))) | {feta: .feta}`);
E("Quant costa el local?", { euros: "n" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("local"))) | {euros: .euros_previstos}`);
E("Responsable d'imprimir els cartells", { qui: "s" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("cartells"))) | {qui: .qui_ho_fa}`);
E("Quants diners hem de posar als moniatos?", { euros: "n" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("moniatos"))) | {euros: .euros_previstos}`);
E("Data límit del sorteig", { data: "d" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("sorteig"))) | {data: .data_limit}`);
E("Quantes tasques hi ha?", { total: "i" }, t, `{total: (@T | length)}`);
E("Quantes en queden per fer?", { total: "i" }, t, `{total: ([@T[] | select(.feta | not)] | length)}`);
E("Nombre de tasques de la Laia", { total: "i" }, t, `{total: ([@T[] | select((.qui_ho_fa | ascii_downcase) == "laia")] | length)}`);
E("Quantes tasques s'han d'acabar abans de juliol?", { total: "i" }, t, `{total: ([@T[] | select(.data_limit <= "2027-06-30")] | length)}`);
E("Total d'euros previstos de les tasques pendents", { euros: "n" }, t, `{euros: (([@T[] | select(.feta | not) | .euros_previstos] | add) // 0)}`);
E("Quant ens gastarem en total?", { euros: "n" }, t, `{euros: (([@T[] | .euros_previstos] | add) // 0)}`);
E("Quant costen de mitjana les tasques d'en Dídac?", { euros: "n" }, t, `{euros: ([@T[] | select((.qui_ho_fa | ascii_downcase) == "dídac") | .euros_previstos] | add / length)}`);
E("Quant gasta la Sílvia entre totes les seves feines?", { euros: "n" }, t, `{euros: (([@T[] | select((.qui_ho_fa | ascii_downcase) == "sílvia") | .euros_previstos] | add) // 0)}`);
E("Què ha de fer en Dídac?", { tasques: "as" }, t, `{tasques: [@T[] | select((.qui_ho_fa | ascii_downcase) == "dídac") | .tasca]}`);
E("Llista de tasques acabades", { tasques: "as" }, t, `{tasques: [@T[] | select(.feta) | .tasca]}`);
E("Qui encara té feina per fer?", { persones: "as" }, t, `{persones: ([@T[] | select(.feta | not) | .qui_ho_fa] | unique)}`);
E("Quines tasques passen dels 100 euros?", { tasques: "as" }, t, `{tasques: [@T[] | select(.euros_previstos > 100) | .tasca]}`);
E("Quina és la tasca més cara?", { tasca: "s", euros: "n" }, t, `@T | max_by(.euros_previstos) | {tasca: .tasca, euros: .euros_previstos}`);
E("Pròxima tasca per data límit", { tasca: "s", data: "d" }, t, `[@T[] | select(.data_limit >= "${DATE}")] | min_by(.data_limit) | {tasca: .tasca, data: .data_limit}`);
E("Quina va ser l'última tasca que s'havia d'acabar abans d'avui?", { tasca: "s", data: "d" }, t, `[@T[] | select(.data_limit <= "${DATE}")] | max_by(.data_limit) | {tasca: .tasca, data: .data_limit}`);
E("Què s'ha d'acabar aquesta setmana?", { tasques: "as" }, t, `{tasques: [@T[] | select(.data_limit >= "2027-06-21" and .data_limit <= "2027-06-27") | .tasca]}`);
E("Quantes tasques tenien data límit la setmana passada?", { total: "i" }, t, `{total: ([@T[] | select(.data_limit >= "2027-06-14" and .data_limit <= "2027-06-20")] | length)}`);
E("Euros previstos per a la setmana que ve", { euros: "n" }, t, `{euros: (([@T[] | select(.data_limit >= "2027-06-28" and .data_limit <= "2027-07-04") | .euros_previstos] | add) // 0)}`);
E("Quants euros hi ha previstos per a les tasques d'aquest mes?", { euros: "n" }, t, `{euros: (([@T[] | select(.data_limit >= "2027-06-01" and .data_limit <= "2027-06-30") | .euros_previstos] | add) // 0)}`);
E("Qui s'encarrega de la torradora i quant costa?", { qui: "s", euros: "n" }, t, `first(@T[] | select(.tasca | ascii_downcase | contains("torradora"))) | {qui: .qui_ho_fa, euros: .euros_previstos}`);
E("Quantes tasques queden i quants euros falten per gastar?", { total: "i", euros: "n" }, t, `{total: ([@T[] | select(.feta | not)] | length), euros: (([@T[] | select(.feta | not) | .euros_previstos] | add) // 0)}`);
E("Quant costa el local de la castanyada i quant va fer el Canigó?", { euros_local: "n", euros_canigo: "n" }, [...t, ...l], `{euros_local: (first(@T[] | select(.tasca | ascii_downcase | contains("local"))) | .euros_previstos), euros_canigo: (first(@L[] | select(.titol | ascii_downcase | contains("canigó"))) | .euros)}`);
E("Quanta gent vindrà a la castanyada?", { assistents: "i" }, [], null);

// ---------- llibres
E("Quant va fer el Canigó?", { euros: "n" }, l, `first(@L[] | select(.titol | ascii_downcase | contains("canigó"))) | {euros: .euros}`);
E("Qui va vendre el Tirant el 19 de juny?", { venedor: "s" }, l, `first(@L[] | select((.titol | ascii_downcase | contains("tirant")) and .data == "2027-06-19")) | {venedor: .venedor}`);
E("Quants exemplars d'El quadern gris es van vendre el 5 de juny?", { copies: "i" }, l, `first(@L[] | select((.titol | ascii_downcase | contains("quadern gris")) and .data == "2027-06-05")) | {copies: .copies}`);
E("Quin dia es va vendre el Canigó?", { data: "d" }, l, `first(@L[] | select(.titol | ascii_downcase | contains("canigó"))) | {data: .data}`);
E("Import cobrat pel quadern gris el 20 de juny", { euros: "n" }, l, `first(@L[] | select((.titol | ascii_downcase | contains("quadern gris")) and .data == "2027-06-20")) | {euros: .euros}`);
E("Qui va vendre el Mirall trencat el 20 de maig?", { venedor: "s" }, l, `first(@L[] | select((.titol | ascii_downcase | contains("mirall trencat")) and .data == "2027-05-20")) | {venedor: .venedor}`);
E("Euros de La plaça del Diamant el 20 de maig", { euros: "n" }, l, `first(@L[] | select((.titol | ascii_downcase | contains("diamant")) and .data == "2027-05-20")) | {euros: .euros}`);
E("Quantes vendes hi ha apuntades?", { total: "i" }, l, `{total: (@L | length)}`);
E("Quantes vendes ha fet l'Alba?", { total: "i" }, l, `{total: ([@L[] | select((.venedor | ascii_downcase) == "alba")] | length)}`);
E("Nombre de vendes d'El quadern gris", { total: "i" }, l, `{total: ([@L[] | select(.titol | ascii_downcase | contains("quadern gris"))] | length)}`);
E("Quantes vegades s'ha venut més d'un llibre de cop?", { total: "i" }, l, `{total: ([@L[] | select(.copies > 1)] | length)}`);
E("Total d'euros de les vendes d'en Eloi", { euros: "n" }, l, `{euros: (([@L[] | select((.venedor | ascii_downcase) == "eloi") | .euros] | add) // 0)}`);
E("Quants llibres hem venut en total?", { exemplars: "i" }, l, `{exemplars: (([@L[] | .copies] | add) // 0)}`);
E("Quant fem de mitjana per venda?", { euros: "n" }, l, `{euros: ([@L[] | .euros] | add / length)}`);
E("Quants euros ha fet la Berta?", { euros: "n" }, l, `{euros: (([@L[] | select((.venedor | ascii_downcase) == "berta") | .euros] | add) // 0)}`);
E("Quins llibres ha venut la Berta?", { titols: "as" }, l, `{titols: [@L[] | select((.venedor | ascii_downcase) == "berta") | .titol]}`);
E("Títols de les vendes de més de 30 euros", { titols: "as" }, l, `{titols: ([@L[] | select(.euros > 30) | .titol] | unique)}`);
E("Quins dies ha venut l'Eloi?", { dies: "as" }, l, `{dies: [@L[] | select((.venedor | ascii_downcase) == "eloi") | .data]}`);
E("Qui ha venut Solitud?", { venedors: "as" }, l, `{venedors: [@L[] | select(.titol | ascii_downcase | contains("solitud")) | .venedor]}`);
E("Quina ha estat la venda més grossa?", { titol: "s", euros: "n" }, l, `@L | max_by(.euros) | {titol: .titol, euros: .euros}`);
E("Quina va ser l'última venda?", { titol: "s", venedor: "s" }, l, `[@L[] | select(.data <= "${DATE}")] | max_by(.data) | {titol: .titol, venedor: .venedor}`);
E("Venda amb menys import", { titol: "s", euros: "n" }, l, `@L | min_by(.euros) | {titol: .titol, euros: .euros}`);
E("Quants llibres s'han venut aquesta setmana?", { exemplars: "i" }, l, `{exemplars: (([@L[] | select(${W}) | .copies] | add) // 0)}`);
E("Quants euros vam fer ahir?", { euros: "n" }, l, `{euros: (([@L[] | select(.data == "2027-06-21") | .euros] | add) // 0)}`);
E("Quantes vendes hi va haver la setmana passada?", { total: "i" }, l, `{total: ([@L[] | select(${LW})] | length)}`);
E("Títols venuts aquest mes", { titols: "as" }, l, `{titols: ([@L[] | select(${MO}) | .titol] | unique)}`);
E("Quants llibres i quants euros ha fet l'Alba?", { exemplars: "i", euros: "n" }, l, `{exemplars: (([@L[] | select((.venedor | ascii_downcase) == "alba") | .copies] | add) // 0), euros: (([@L[] | select((.venedor | ascii_downcase) == "alba") | .euros] | add) // 0)}`);
E("Quantes vendes hi ha i quants euros sumen?", { total: "i", euros: "n" }, l, `{total: (@L | length), euros: (([@L[] | .euros] | add) // 0)}`);
E("Qui va vendre Solitud el 21 de juny i a quina hora cantem a Lleida?", { venedor: "s", hora: "s" }, [...l, ...c], `{venedor: (first(@L[] | select((.titol | ascii_downcase | contains("solitud")) and .data == "2027-06-21")) | .venedor), hora: (first(@C[] | select(.lloc | ascii_downcase | contains("lleida"))) | .hora)}`);
E("Quants llibres queden al magatzem?", { exemplars: "i" }, [], null);

// ---------- concerts
E("A quina hora cantem a Lleida?", { hora: "s" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("lleida"))) | {hora: .hora}`);
E("Quants cantants venen a Girona?", { cantants: "i" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("girona"))) | {cantants: .cantants}`);
E("Quin dia és el concert de Palma?", { data: "d" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("palma"))) | {data: .data}`);
E("Qui fa de solista a Figueres?", { solistes: "as" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("figueres"))) | {solistes: .solistes}`);
E("Quant cobrem a Maó?", { euros: "n" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("maó"))) | {euros: .euros_cache}`);
E("Hora del concert d'Andorra la Vella", { hora: "s" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("andorra"))) | {hora: .hora}`);
E("On cantem el 5 de juny?", { lloc: "s" }, c, `first(@C[] | select(.data == "2027-06-05")) | {lloc: .lloc}`);
E("Nombre de concerts de la gira", { total: "i" }, c, `{total: (@C | length)}`);
E("Quants concerts canta la Clara de solista?", { total: "i" }, c, `{total: ([@C[] | select(any(.solistes[]; ascii_downcase == "clara"))] | length)}`);
E("Quants concerts tenim del juliol cap endavant?", { total: "i" }, c, `{total: ([@C[] | select(.data >= "2027-07-01")] | length)}`);
E("En quants concerts hi ha més de 28 cantants?", { total: "i" }, c, `{total: ([@C[] | select(.cantants > 28)] | length)}`);
E("Total d'euros dels concerts de juliol", { euros: "n" }, c, `{euros: (([@C[] | select(.data >= "2027-07-01" and .data <= "2027-07-31") | .euros_cache] | add) // 0)}`);
E("Quants diners hem cobrat fins avui?", { euros: "n" }, c, `{euros: (([@C[] | select(.data <= "${DATE}") | .euros_cache] | add) // 0)}`);
E("Quants cantants hi ha de mitjana per concert?", { cantants: "n" }, c, `{cantants: ([@C[] | .cantants] | add / length)}`);
E("Quant sumen els concerts on canta la Neus?", { euros: "n" }, c, `{euros: (([@C[] | select(any(.solistes[]; ascii_downcase == "neus")) | .euros_cache] | add) // 0)}`);
E("On canta la Clara de solista?", { llocs: "as" }, c, `{llocs: [@C[] | select(any(.solistes[]; ascii_downcase == "clara")) | .lloc]}`);
E("Llocs dels concerts amb un cobrament superior a 600 euros", { llocs: "as" }, c, `{llocs: [@C[] | select(.euros_cache > 600) | .lloc]}`);
E("Quins dies canta en Martí?", { dies: "as" }, c, `{dies: [@C[] | select(any(.solistes[]; ascii_downcase == "martí")) | .data]}`);
E("On som menys de 26 cantants?", { llocs: "as" }, c, `{llocs: [@C[] | select(.cantants < 26) | .lloc]}`);
E("Quin concert paga més?", { lloc: "s", euros: "n" }, c, `@C | max_by(.euros_cache) | {lloc: .lloc, euros: .euros_cache}`);
E("On és el proper concert?", { lloc: "s", data: "d" }, c, `[@C[] | select(.data >= "${DATE}")] | min_by(.data) | {lloc: .lloc, data: .data}`);
E("Últim concert celebrat fins avui", { lloc: "s", data: "d" }, c, `[@C[] | select(.data <= "${DATE}")] | max_by(.data) | {lloc: .lloc, data: .data}`);
E("Quins concerts tenim aquesta setmana?", { llocs: "as" }, c, `{llocs: [@C[] | select(${W}) | .lloc]}`);
E("Hi ha concert demà?", { hi_ha: "b" }, c, `{hi_ha: any(@C[]; .data == "2027-06-23")}`);
E("Euros a cobrar la setmana vinent", { euros: "n" }, c, `{euros: (([@C[] | select(${NW}) | .euros_cache] | add) // 0)}`);
E("Quants concerts vam fer els últims 7 dies?", { total: "i" }, c, `{total: ([@C[] | select(.data >= "2027-06-16" and .data <= "2027-06-22")] | length)}`);
E("A quina hora cantem a Perpinyà i quants som?", { hora: "s", cantants: "i" }, c, `first(@C[] | select(.lloc | ascii_downcase | contains("perpinyà"))) | {hora: .hora, cantants: .cantants}`);
E("Quants concerts hi ha i quants euros sumen?", { total: "i", euros: "n" }, c, `{total: (@C | length), euros: (([@C[] | .euros_cache] | add) // 0)}`);
E("Quin dia cantem a Girona i quin dia van els gegants a Berga?", { dia_concert: "d", dia_gegants: "d" }, [...c, ...g], `{dia_concert: (first(@C[] | select(.lloc | ascii_downcase | contains("girona"))) | .data), dia_gegants: (first(@G[] | select(.lloc | ascii_downcase | contains("berga"))) | .data)}`);
E("Quin concert ha agradat més al públic?", { lloc: "s" }, [], null);

// ---------- verify
const all = {};
for (const tl of tools) for (const q of tl.queries) all[q.name] = q.records;
let kept = [], dropped = 0;
examples.forEach((ex, idx) => {
  if (ex.filter === null) { kept.push(ex); console.log(`#${idx + 1} NULL ${ex.question}`); return; }
  const input = {};
  for (const q of ex.queries) input[q] = all[q];
  const r = spawnSync("jq", ["-c", ex.filter], { input: JSON.stringify(input), encoding: "utf8" });
  let ok = r.status === 0, out;
  if (ok) {
    try { out = JSON.parse(r.stdout); } catch (e) { ok = false; }
  }
  if (ok) {
    const keys = Object.keys(ex.schema.properties);
    ok = out && typeof out === "object" && !Array.isArray(out) && Object.keys(out).sort().join() === keys.slice().sort().join();
    if (ok) for (const k of keys) {
      const val = out[k], ty = ex.schema.properties[k].type;
      const good = val !== null && val !== undefined && (ty === "string" ? typeof val === "string" : ty === "number" ? typeof val === "number" : ty === "integer" ? Number.isInteger(val) : ty === "boolean" ? typeof val === "boolean" : Array.isArray(val) && val.every(x => typeof x === "string"));
      if (!good) ok = false;
    }
  }
  console.log(`#${idx + 1} ${ok ? "ok " : "BAD"} ${ex.question}\n      -> ${ok ? JSON.stringify(out) : r.stderr + r.stdout}`);
  if (ok) kept.push(ex); else dropped++;
});
fs.writeFileSync(OUT, JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log(`done ${kept.length} dropped ${dropped}`);
