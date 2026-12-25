const fs = require("fs");
const { execFileSync } = require("child_process");
const DIR = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/";
const T = { s: "string", n: "number", i: "integer", b: "boolean", a: "array", d: "string" };

const data = {
  invitats_bateig: [
    ["Marta Puig", "tia", 1, true, "2026-12-20"],
    ["Jordi Ferrer", "avi", 0, true, "2026-12-28"],
    ["Núria Soler", "amiga", 2, false, "2027-01-05"],
    ["Pere Vidal", "oncle", 3, true, "2027-01-11"],
    ["Anna Roca", "cosina", 1, false, "2027-01-13"],
    ["Quim Bosch", "amic", 0, false, "2027-01-08"],
    ["Montserrat Pons", "àvia", 0, true, "2027-01-19"],
    ["Laia Serra", "veïna", 1, true, "2027-01-12"],
    ["Biel Mas", "cosí", 2, false, "2027-01-15"],
    ["Carla Font", "amiga", 1, true, "2027-02-02"],
  ].map(r => ({ nom: r[0], parentiu: r[1], acompanyants: r[2], confirmat: r[3], data_recordatori: r[4] })),
  activitats_viatge: [
    ["Tren d'anada", "2027-01-09", "Girona", 24, true],
    ["Hotel Ciutat", "2027-01-09", "Girona", 180, true],
    ["Visita al call jueu", "2027-01-11", "Girona", 30, true],
    ["Sopar de l'aniversari", "2027-01-12", "Girona", 96, true],
    ["Excursió a Besalú", "2027-01-13", "Besalú", 28, false],
    ["Dinar a la Garrotxa", "2027-01-14", "Olot", 45, true],
    ["Passeig en bicicleta", "2027-01-14", "Girona", 20, false],
    ["Taller de ceràmica", "2027-01-16", "Salt", 38, false],
    ["Tren de tornada", "2027-01-17", "Girona", 24, true],
  ].map(r => ({ activitat: r[0], dia: r[1], lloc: r[2], euros: r[3], reservat: r[4] })),
  plats_nadal: [
    ["Escudella i carn d'olla", "Rosa", "2026-12-25", 32, true],
    ["Canelons", "Joan", "2026-12-25", 24, true],
    ["Pularda farcida", "Mercè", "2026-12-25", 41, true],
    ["Torró i neules", "Pol", "2026-12-25", 15, true],
    ["Cava i vi", "Joan", "2026-12-24", 38, true],
    ["Pica-pica de Nit de Nadal", "Rosa", "2026-12-24", 22, true],
    ["Canelons de Sant Esteve", "Mercè", "2026-12-26", 20, true],
    ["Postres de Sant Esteve", "Pol", "2026-12-26", 18, true],
    ["Plats i coberts per tornar", "Núria", "2027-01-13", 0, false],
    ["Dinar de sobres", "Núria", "2027-01-17", 12, false],
    ["Compra de pa", "Pol", "2027-01-12", 6, false],
  ].map(r => ({ plat: r[0], qui_ho_porta: r[1], dia: r[2], euros: r[3], fet: r[4] })),
  regals_reis: [
    ["Laia", "Pijama de dinosaures", 24, "Roba Menuda", "2027-01-16"],
    ["Laia", "Conte il·lustrat", 12, "Llibreria La Sínia", "2027-01-20"],
    ["Biel", "Circuit de trens", 65, "Joguines Cal Marc", "2027-01-20"],
    ["Biel", "Bicicleta petita", 120, "Esports Montserrat", "2027-02-05"],
    ["Mireia", "Jersei de llana", 49, "Roba Menuda", "2027-01-12"],
    ["Mireia", "Novel·la", 18, "Llibreria La Sínia", "2027-01-20"],
    ["Pau", "Auriculars", 55, "Electro Vall", "2027-01-13"],
    ["Pau", "Samarreta del Barça", 40, "Esports Montserrat", "2027-02-05"],
    ["Avi Josep", "Bufanda", 22, "Roba Menuda", "2027-01-17"],
    ["Avi Josep", "Llibre de cuina", 26, "Llibreria La Sínia", "2027-01-20"],
  ].map(r => ({ per_a_qui: r[0], regal: r[1], euros: r[2], botiga: r[3], data_limit_canvi: r[4] })),
  inscripcions_colonies: [
    ["Arnau Vila", 8, "juliol", 220, true, "2026-12-10"],
    ["Júlia Mas", 10, "juliol", 220, true, "2026-12-18"],
    ["Mariona Pons", 7, "agost", 180, false, "2027-01-04"],
    ["Oriol Casals", 9, "juny", 150, true, "2027-01-07"],
    ["Clàudia Roca", 11, "juliol", 220, false, "2027-01-11"],
    ["Jan Serra", 8, "agost", 180, true, "2027-01-12"],
    ["Aina Prat", 6, "juny", 150, true, "2027-01-11"],
    ["Pol Ribas", 10, "juliol", 220, false, "2027-01-08"],
    ["Berta Gil", 9, "agost", 180, true, "2027-01-05"],
    ["Martí Soler", 12, "juny", 150, false, "2027-01-10"],
    ["Eva Costa", 7, "juliol", 220, true, "2027-01-09"],
  ].map(r => ({ nen: r[0], edat: r[1], torn: r[2], euros: r[3], pagat: r[4], data_inscripcio: r[5] })),
  habitacions_trobada: [
    ["Hab. 101", ["Pere", "Rosa"], 2, 70, "2027-01-15"],
    ["Hab. 102", ["Joan", "Mercè", "Pol"], 3, 95, "2027-01-15"],
    ["Hab. 103", ["Núria"], 1, 50, "2027-01-16"],
    ["Hab. 201", ["Montserrat", "Jordi"], 2, 70, "2027-01-13"],
    ["Hab. 202", ["Anna", "Quim", "Laia", "Biel"], 4, 120, "2027-01-15"],
    ["Hab. 203", ["Carla", "Marta"], 2, 70, "2027-01-18"],
    ["Suite 301", ["Josep", "Teresa"], 2, 150, "2027-01-14"],
    ["Hab. 105", ["Arnau", "Júlia"], 2, 70, "2027-01-11"],
  ].map(r => ({ habitacio: r[0], qui: r[1], llits: r[2], euros_nit: r[3], arribada: r[4] })),
};

const desc = {
  invitats_bateig: "Torna els convidats al bateig: nom, parentiu amb la família, acompanyants que porta, si ha confirmat i la data en què cal recordar-li-ho.",
  activitats_viatge: "Torna les activitats del viatge d'aniversari: nom de l'activitat, dia, lloc, preu en euros i si ja està reservada.",
  plats_nadal: "Torna què porta cada persona als àpats de Nadal: plat, qui el porta, dia, euros que costa i si ja està fet.",
  regals_reis: "Torna els regals dels Reis: per a qui és, quin regal, preu en euros, botiga i data límit per canviar-lo.",
  inscripcions_colonies: "Torna els nens apuntats a les colònies d'estiu: nom, edat, torn, euros de la inscripció, si han pagat i la data d'inscripció.",
  habitacions_trobada: "Torna les habitacions de la trobada familiar: nom de l'habitació, qui hi dorm, llits, euros per nit i dia d'arribada.",
};
const tools = [
  ["Bateig de la Laia", "invitats_bateig"], ["Viatge d'aniversari", "activitats_viatge"],
  ["Sopars de Nadal", "plats_nadal"], ["Regals dels Reis", "regals_reis"],
  ["Colònies d'estiu", "inscripcions_colonies"], ["Trobada familiar", "habitacions_trobada"],
].map(([name, q]) => ({ name, queries: [{ name: q, description: desc[q], records: data[q] }] }));

const examples = [];
function tool(Q, list) {
  for (const [question, props, filter, extra] of list) {
    const queries = extra || [Q];
    examples.push({ question, props, queries, filter: filter === null ? null : filter.replaceAll("@", Q) });
  }
}
const nm = (f, v) => `select(.${f} | ascii_downcase | contains("${v}"))`;

// ---------- T1 bateig
tool("invitats_bateig", [
  ["Ve la Marta al bateig?", { confirmat: "b" }, `first(.@[] | ${nm("nom","marta")}) | {confirmat: .confirmat}`],
  ["quanta gent porta el Pere?", { acompanyants: "i" }, `first(.@[] | ${nm("nom","pere")}) | {acompanyants: .acompanyants}`],
  ["Què és la Núria per a nosaltres?", { parentiu: "s" }, `first(.@[] | ${nm("nom","núria")}) | {parentiu: .parentiu}`],
  ["quan hem de recordar-ho a l'Anna?", { data: "d" }, `first(.@[] | ${nm("nom","anna")}) | {data: .data_recordatori}`],
  ["Nom complet de la persona que és veïna", { nom: "s" }, `first(.@[] | select((.parentiu | ascii_downcase) == "veïna")) | {nom: .nom}`],
  ["El Biel ja ha confirmat?", { confirmat: "b" }, `first(.@[] | ${nm("nom","biel")}) | {confirmat: .confirmat}`],
  ["Parentiu de Carla Font", { parentiu: "s" }, `first(.@[] | select((.nom | ascii_downcase) == "carla font")) | {parentiu: .parentiu}`],
  ["Quanta gent hem convidat?", { total: "i" }, `{total: (.@ | length)}`],
  ["quants han confirmat ja?", { total: "i" }, `{total: ([.@[] | select(.confirmat)] | length)}`],
  ["Nombre de convidats que són amics o amigues", { total: "i" }, `{total: ([.@[] | select(.parentiu | ascii_downcase | contains("ami"))] | length)}`],
  ["Quants falten per confirmar?", { total: "i" }, `{total: ([.@[] | select(.confirmat | not)] | length)}`],
  ["Quants acompanyants hi ha en total?", { acompanyants: "i" }, `{acompanyants: (([.@[] | .acompanyants] | add) // 0)}`],
  ["Total de places comptant els confirmats i els seus acompanyants", { places: "i" }, `{places: (([.@[] | select(.confirmat) | 1 + .acompanyants] | add) // 0)}`],
  ["De mitjana, quants acompanyants porta cada convidat?", { mitjana: "n" }, `{mitjana: ([.@[] | .acompanyants] | add / length)}`],
  ["digues-me els que ja han confirmat", { noms: "a" }, `{noms: [.@[] | select(.confirmat) | .nom]}`],
  ["Noms dels convidats que porten dos acompanyants o més", { noms: "a" }, `{noms: [.@[] | select(.acompanyants >= 2) | .nom]}`],
  ["Quins cosins encara no han dit que vindran?", { noms: "a" }, `{noms: [.@[] | select((.parentiu | ascii_downcase | contains("cos")) and (.confirmat | not)) | .nom]}`],
  ["Qui ve sense ningú més?", { noms: "a" }, `{noms: [.@[] | select(.acompanyants == 0) | .nom]}`],
  ["Qui s'enduu més gent?", { nom: "s", acompanyants: "i" }, `.@ | max_by(.acompanyants) | {nom: .nom, acompanyants: .acompanyants}`],
  ["Quin és el proper recordatori que toca fer?", { nom: "s", data: "d" }, `[.@[] | select(.data_recordatori >= "2027-01-12")] | min_by(.data_recordatori) | {nom: .nom, data: .data_recordatori}`],
  ["Quin és el recordatori més llunyà?", { nom: "s", data: "d" }, `.@ | max_by(.data_recordatori) | {nom: .nom, data: .data_recordatori}`],
  ["A qui hem d'avisar demà?", { noms: "a" }, `{noms: [.@[] | select(.data_recordatori == "2027-01-13") | .nom]}`],
  ["Convidats amb recordatori aquesta setmana", { noms: "a" }, `{noms: [.@[] | select(.data_recordatori >= "2027-01-11" and .data_recordatori <= "2027-01-17") | .nom]}`],
  ["Quants recordatoris tocaven la setmana passada?", { total: "i" }, `{total: ([.@[] | select(.data_recordatori >= "2027-01-04" and .data_recordatori <= "2027-01-10")] | length)}`],
  ["qui s'ha d'avisar la setmana que ve?", { noms: "a" }, `{noms: [.@[] | select(.data_recordatori >= "2027-01-18" and .data_recordatori <= "2027-01-24") | .nom]}`],
  ["Quants han confirmat i quanta gent serem en total?", { confirmats: "i", persones: "i" }, `{confirmats: ([.@[] | select(.confirmat)] | length), persones: (([.@[] | select(.confirmat) | 1 + .acompanyants] | add) // 0)}`],
  ["Nombre de convidats i total d'acompanyants", { convidats: "i", acompanyants: "i" }, `{convidats: (.@ | length), acompanyants: (([.@[] | .acompanyants] | add) // 0)}`],
  ["Quants han confirmat el bateig i quants nens han pagat les colònies?", { confirmats: "i", pagats: "i" },
    `{confirmats: ([.invitats_bateig[] | select(.confirmat)] | length), pagats: ([.inscripcions_colonies[] | select(.pagat)] | length)}`, ["invitats_bateig","inscripcions_colonies"]],
  ["On es fa el bateig?", { lloc: "s" }, null, []],
  ["Quin regal li farem al nadó?", { regal: "s" }, null, []],
]);

// ---------- T2 viatge
tool("activitats_viatge", [
  ["Quant val el sopar de l'aniversari?", { euros: "n" }, `first(.@[] | ${nm("activitat","sopar")}) | {euros: .euros}`],
  ["quin dia anem a Besalú?", { dia: "d" }, `first(.@[] | select((.lloc | ascii_downcase) == "besalú")) | {dia: .dia}`],
  ["Ja tenim l'hotel reservat?", { reservat: "b" }, `first(.@[] | ${nm("activitat","hotel")}) | {reservat: .reservat}`],
  ["Preu del taller de ceràmica", { euros: "n" }, `first(.@[] | ${nm("activitat","ceràmica")}) | {euros: .euros}`],
  ["on és el taller de ceràmica?", { lloc: "s" }, `first(.@[] | ${nm("activitat","ceràmica")}) | {lloc: .lloc}`],
  ["A quina població fem el dinar?", { lloc: "s" }, `first(.@[] | ${nm("activitat","dinar")}) | {lloc: .lloc}`],
  ["Dia de l'activitat Passeig en bicicleta", { dia: "d" }, `first(.@[] | ${nm("activitat","bicicleta")}) | {dia: .dia}`],
  ["Quantes coses hem planejat?", { total: "i" }, `{total: (.@ | length)}`],
  ["quantes activitats falten per reservar?", { total: "i" }, `{total: ([.@[] | select(.reservat | not)] | length)}`],
  ["Nombre d'activitats que es fan a Girona", { total: "i" }, `{total: ([.@[] | select((.lloc | ascii_downcase) == "girona")] | length)}`],
  ["En quants dies diferents tenim alguna cosa?", { dies: "i" }, `{dies: ([.@[] | .dia] | unique | length)}`],
  ["Quant ens costarà tot plegat?", { euros: "n" }, `{euros: (([.@[] | .euros] | add) // 0)}`],
  ["Total d'euros de les activitats ja reservades", { euros: "n" }, `{euros: (([.@[] | select(.reservat) | .euros] | add) // 0)}`],
  ["quant val de mitjana cada cosa del viatge?", { mitjana: "n" }, `{mitjana: ([.@[] | .euros] | add / length)}`],
  ["Què ens queda per reservar?", { activitats: "a" }, `{activitats: [.@[] | select(.reservat | not) | .activitat]}`],
  ["Activitats que costen més de 40 euros", { activitats: "a" }, `{activitats: [.@[] | select(.euros > 40) | .activitat]}`],
  ["quines coses són a Besalú o a Olot?", { activitats: "a" }, `{activitats: [.@[] | select((.lloc | ascii_downcase) == "besalú" or (.lloc | ascii_downcase) == "olot") | .activitat]}`],
  ["Què val 25 euros o menys?", { activitats: "a" }, `{activitats: [.@[] | select(.euros <= 25) | .activitat]}`],
  ["Què és el més car del viatge?", { activitat: "s", euros: "n" }, `.@ | max_by(.euros) | {activitat: .activitat, euros: .euros}`],
  ["Quina és la propera activitat?", { activitat: "s", dia: "d" }, `[.@[] | select(.dia >= "2027-01-12")] | min_by(.dia) | {activitat: .activitat, dia: .dia}`],
  ["Què és el més barat?", { activitat: "s", euros: "n" }, `.@ | min_by(.euros) | {activitat: .activitat, euros: .euros}`],
  ["Què fem demà?", { activitats: "a" }, `{activitats: [.@[] | select(.dia == "2027-01-13") | .activitat]}`],
  ["Activitats d'ahir", { activitats: "a" }, `{activitats: [.@[] | select(.dia == "2027-01-11") | .activitat]}`],
  ["quant gastarem aquesta setmana?", { euros: "n" }, `{euros: (([.@[] | select(.dia >= "2027-01-11" and .dia <= "2027-01-17") | .euros] | add) // 0)}`],
  ["Què hem fet els últims 7 dies?", { activitats: "a" }, `{activitats: [.@[] | select(.dia >= "2027-01-06" and .dia <= "2027-01-12") | .activitat]}`],
  ["Quant costa tot i quantes coses hi ha?", { euros: "n", total: "i" }, `{euros: (([.@[] | .euros] | add) // 0), total: (.@ | length)}`],
  ["Quina activitat és la més cara i quin dia és?", { activitat: "s", dia: "d" }, `.@ | max_by(.euros) | {activitat: .activitat, dia: .dia}`],
  ["Quant hem gastat entre el viatge i el sopar de Nadal?", { euros: "n" }, `{euros: ([.activitats_viatge[].euros, .plats_nadal[].euros] | add)}`, ["activitats_viatge","plats_nadal"]],
  ["Quin temps farà a Girona aquest cap de setmana?", { temps: "s" }, null, []],
  ["quanta gent ve al sopar de l'aniversari?", { persones: "i" }, null, []],
]);

// ---------- T3 nadal
tool("plats_nadal", [
  ["Qui porta el cava?", { qui: "s" }, `first(.@[] | ${nm("plat","cava")}) | {qui: .qui_ho_porta}`],
  ["quant val la pularda?", { euros: "n" }, `first(.@[] | ${nm("plat","pularda")}) | {euros: .euros}`],
  ["Quin dia es porta el torró?", { dia: "d" }, `first(.@[] | ${nm("plat","torró")}) | {dia: .dia}`],
  ["Qui s'encarrega dels postres de Sant Esteve?", { qui: "s" }, `first(.@[] | ${nm("plat","postres")}) | {qui: .qui_ho_porta}`],
  ["Ja s'han tornat els plats?", { fet: "b" }, `first(.@[] | ${nm("plat","plats")}) | {fet: .fet}`],
  ["Responsable de l'escudella", { qui: "s" }, `first(.@[] | ${nm("plat","escudella")}) | {qui: .qui_ho_porta}`],
  ["quant costen els canelons de Sant Esteve?", { euros: "n" }, `first(.@[] | ${nm("plat","canelons de sant esteve")}) | {euros: .euros}`],
  ["Quants plats hi ha apuntats?", { total: "i" }, `{total: (.@ | length)}`],
  ["quantes coses ha de portar el Joan?", { total: "i" }, `{total: ([.@[] | select((.qui_ho_porta | ascii_downcase) == "joan")] | length)}`],
  ["Nombre de tasques pendents", { total: "i" }, `{total: ([.@[] | select(.fet | not)] | length)}`],
  ["Quantes coses es porten el dia de Nadal?", { total: "i" }, `{total: ([.@[] | select(.dia == "2026-12-25")] | length)}`],
  ["Quant s'ha gastat en total?", { euros: "n" }, `{euros: (([.@[] | .euros] | add) // 0)}`],
  ["Total d'euros pagats per la Rosa", { euros: "n" }, `{euros: (([.@[] | select((.qui_ho_porta | ascii_downcase) == "rosa") | .euros] | add) // 0)}`],
  ["quant ha costat de mitjana cada cosa de la Mercè?", { mitjana: "n" }, `{mitjana: ([.@[] | select((.qui_ho_porta | ascii_downcase) == "mercè") | .euros] | add / length)}`],
  ["Què porta el Pol?", { plats: "a" }, `{plats: [.@[] | select((.qui_ho_porta | ascii_downcase) == "pol") | .plat]}`],
  ["Plats que encara no s'han fet", { plats: "a" }, `{plats: [.@[] | select(.fet | not) | .plat]}`],
  ["qui ha posat alguna cosa de més de 30 euros?", { noms: "a" }, `{noms: ([.@[] | select(.euros > 30) | .qui_ho_porta] | unique)}`],
  ["Què es va portar la Nit de Nadal?", { plats: "a" }, `{plats: [.@[] | select(.dia == "2026-12-24") | .plat]}`],
  ["Quin plat va costar més?", { plat: "s", euros: "n" }, `.@ | max_by(.euros) | {plat: .plat, euros: .euros}`],
  ["Quina és la propera tasca?", { plat: "s", dia: "d" }, `[.@[] | select(.dia >= "2027-01-12")] | min_by(.dia) | {plat: .plat, dia: .dia}`],
  ["Quin és l'últim dia que hi ha alguna cosa apuntada?", { dia: "d" }, `.@ | max_by(.dia) | {dia: .dia}`],
  ["Què toca portar avui?", { plats: "a" }, `{plats: [.@[] | select(.dia == "2027-01-12") | .plat]}`],
  ["Quina feina queda per demà?", { plats: "a" }, `{plats: [.@[] | select(.dia == "2027-01-13") | .plat]}`],
  ["Total d'euros gastats aquest mes", { euros: "n" }, `{euros: (([.@[] | select(.dia >= "2027-01-01" and .dia <= "2027-01-31") | .euros] | add) // 0)}`],
  ["quantes coses toquen aquesta setmana?", { total: "i" }, `{total: ([.@[] | select(.dia >= "2027-01-11" and .dia <= "2027-01-17")] | length)}`],
  ["Quant s'ha gastat i quantes coses falten per fer?", { euros: "n", pendents: "i" }, `{euros: (([.@[] | .euros] | add) // 0), pendents: ([.@[] | select(.fet | not)] | length)}`],
  ["Quant ha pagat el Joan i quantes coses porta?", { euros: "n", plats: "i" }, `{euros: (([.@[] | select((.qui_ho_porta | ascii_downcase) == "joan") | .euros] | add) // 0), plats: ([.@[] | select((.qui_ho_porta | ascii_downcase) == "joan")] | length)}`],
  ["Quant ens va costar el cava de Nadal i la bicicleta dels Reis?", { cava: "n", bicicleta: "n" },
    `{cava: (first(.plats_nadal[] | ${nm("plat","cava")}) | .euros), bicicleta: (first(.regals_reis[] | ${nm("regal","bicicleta")}) | .euros)}`, ["plats_nadal","regals_reis"]],
  ["Quants convidats hi havia al dinar de Nadal?", { convidats: "i" }, null, []],
  ["què van regalar a l'àvia per Nadal?", { regal: "s" }, null, []],
]);

// ---------- T4 reis
tool("regals_reis", [
  ["Quin regal és el de Cal Marc?", { regal: "s" }, `first(.@[] | ${nm("botiga","cal marc")}) | {regal: .regal}`],
  ["quant val la bicicleta?", { euros: "n" }, `first(.@[] | ${nm("regal","bicicleta")}) | {euros: .euros}`],
  ["On vam comprar els auriculars?", { botiga: "s" }, `first(.@[] | ${nm("regal","auriculars")}) | {botiga: .botiga}`],
  ["Termini per canviar la bufanda", { data: "d" }, `first(.@[] | ${nm("regal","bufanda")}) | {data: .data_limit_canvi}`],
  ["per a qui és el circuit de trens?", { per_a_qui: "s" }, `first(.@[] | ${nm("regal","circuit")}) | {per_a_qui: .per_a_qui}`],
  ["Preu del conte il·lustrat", { euros: "n" }, `first(.@[] | ${nm("regal","conte")}) | {euros: .euros}`],
  ["A quina botiga hem comprat el jersei?", { botiga: "s" }, `first(.@[] | ${nm("regal","jersei")}) | {botiga: .botiga}`],
  ["Quants regals hem comprat?", { total: "i" }, `{total: (.@ | length)}`],
  ["quants regals són de la llibreria?", { total: "i" }, `{total: ([.@[] | ${nm("botiga","llibreria")}] | length)}`],
  ["Nombre de regals per al Pau", { total: "i" }, `{total: ([.@[] | select((.per_a_qui | ascii_downcase) == "pau")] | length)}`],
  ["Quants regals tenen de termini el 5 de febrer?", { total: "i" }, `{total: ([.@[] | select(.data_limit_canvi == "2027-02-05")] | length)}`],
  ["Quant ens hem gastat en regals?", { euros: "n" }, `{euros: (([.@[] | .euros] | add) // 0)}`],
  ["Total d'euros gastats en regals per al Biel", { euros: "n" }, `{euros: (([.@[] | select((.per_a_qui | ascii_downcase) == "biel") | .euros] | add) // 0)}`],
  ["quant han costat de mitjana els regals del Pau?", { mitjana: "n" }, `{mitjana: ([.@[] | select((.per_a_qui | ascii_downcase) == "pau") | .euros] | add / length)}`],
  ["Què li hem comprat a la Laia?", { regals: "a" }, `{regals: [.@[] | select((.per_a_qui | ascii_downcase) == "laia") | .regal]}`],
  ["Regals de més de 50 euros", { regals: "a" }, `{regals: [.@[] | select(.euros > 50) | .regal]}`],
  ["a quines botigues hem comprat?", { botigues: "a" }, `{botigues: ([.@[] | .botiga] | unique)}`],
  ["Per a qui són els regals de Roba Menuda?", { noms: "a" }, `{noms: [.@[] | select((.botiga | ascii_downcase) == "roba menuda") | .per_a_qui]}`],
  ["Quin és el regal més car?", { regal: "s", euros: "n" }, `.@ | max_by(.euros) | {regal: .regal, euros: .euros}`],
  ["quin és el proper termini per canviar alguna cosa?", { regal: "s", data: "d" }, `[.@[] | select(.data_limit_canvi >= "2027-01-12")] | min_by(.data_limit_canvi) | {regal: .regal, data: .data_limit_canvi}`],
  ["Quin és el regal més barat?", { regal: "s", euros: "n" }, `.@ | min_by(.euros) | {regal: .regal, euros: .euros}`],
  ["Quin regal té el termini demà?", { regals: "a" }, `{regals: [.@[] | select(.data_limit_canvi == "2027-01-13") | .regal]}`],
  ["Regals amb termini de canvi aquesta setmana", { regals: "a" }, `{regals: [.@[] | select(.data_limit_canvi >= "2027-01-11" and .data_limit_canvi <= "2027-01-17") | .regal]}`],
  ["Euros dels regals que caduquen la setmana que ve", { euros: "n" }, `{euros: (([.@[] | select(.data_limit_canvi >= "2027-01-18" and .data_limit_canvi <= "2027-01-24") | .euros] | add) // 0)}`],
  ["hi ha algun regal que caduqui avui? quants?", { total: "i" }, `{total: ([.@[] | select(.data_limit_canvi == "2027-01-12")] | length)}`],
  ["Quant hem gastat i quants regals són?", { euros: "n", total: "i" }, `{euros: (([.@[] | .euros] | add) // 0), total: (.@ | length)}`],
  ["Quin és el regal més car i per a qui és?", { regal: "s", per_a_qui: "s" }, `.@ | max_by(.euros) | {regal: .regal, per_a_qui: .per_a_qui}`],
  ["Quants regals dels Reis hi ha i quants nens s'han apuntat a les colònies?", { regals: "i", nens: "i" },
    `{regals: (.regals_reis | length), nens: (.inscripcions_colonies | length)}`, ["regals_reis","inscripcions_colonies"]],
  ["Què demanarà la Laia els Reis de l'any que ve?", { regal: "s" }, null, []],
  ["qui ha pagat els regals?", { qui: "s" }, null, []],
]);

// ---------- T5 colonies
tool("inscripcions_colonies", [
  ["Quin torn fa l'Oriol?", { torn: "s" }, `first(.@[] | ${nm("nen","oriol")}) | {torn: .torn}`],
  ["quants anys té la Berta?", { edat: "i" }, `first(.@[] | ${nm("nen","berta")}) | {edat: .edat}`],
  ["La Clàudia ja ha pagat?", { pagat: "b" }, `first(.@[] | ${nm("nen","clàudia")}) | {pagat: .pagat}`],
  ["Preu de la inscripció de Mariona Pons", { euros: "n" }, `first(.@[] | ${nm("nen","mariona pons")}) | {euros: .euros}`],
  ["quan es va apuntar el Pol?", { data: "d" }, `first(.@[] | ${nm("nen","pol ribas")}) | {data: .data_inscripcio}`],
  ["Edat de Jan Serra", { edat: "i" }, `first(.@[] | ${nm("nen","jan")}) | {edat: .edat}`],
  ["En quin mes va l'Eva?", { torn: "s" }, `first(.@[] | ${nm("nen","eva")}) | {torn: .torn}`],
  ["Quants nens estan apuntats?", { total: "i" }, `{total: (.@ | length)}`],
  ["quants no han pagat?", { total: "i" }, `{total: ([.@[] | select(.pagat | not)] | length)}`],
  ["Nombre d'inscrits al torn d'agost", { total: "i" }, `{total: ([.@[] | select((.torn | ascii_downcase) == "agost")] | length)}`],
  ["Quants nens tenen menys de 9 anys?", { total: "i" }, `{total: ([.@[] | select(.edat < 9)] | length)}`],
  ["Quant hem cobrat fins ara?", { euros: "n" }, `{euros: (([.@[] | select(.pagat) | .euros] | add) // 0)}`],
  ["Total d'euros pendents de cobrar", { euros: "n" }, `{euros: (([.@[] | select(.pagat | not) | .euros] | add) // 0)}`],
  ["quina edat mitjana tenen els de juliol?", { mitjana: "n" }, `{mitjana: ([.@[] | select((.torn | ascii_downcase) == "juliol") | .edat] | add / length)}`],
  ["Qui va al torn de juny?", { noms: "a" }, `{noms: [.@[] | select((.torn | ascii_downcase) == "juny") | .nen]}`],
  ["Noms dels nens que no han pagat", { noms: "a" }, `{noms: [.@[] | select(.pagat | not) | .nen]}`],
  ["quins nens tenen 10 anys o més?", { noms: "a" }, `{noms: [.@[] | select(.edat >= 10) | .nen]}`],
  ["Qui va a juliol i ja ha pagat?", { noms: "a" }, `{noms: [.@[] | select((.torn | ascii_downcase) == "juliol" and .pagat) | .nen]}`],
  ["Qui és el més gran?", { nen: "s", edat: "i" }, `.@ | max_by(.edat) | {nen: .nen, edat: .edat}`],
  ["Qui s'ha apuntat l'últim?", { nen: "s", data: "d" }, `[.@[] | select(.data_inscripcio <= "2027-01-12")] | max_by(.data_inscripcio) | {nen: .nen, data: .data_inscripcio}`],
  ["qui és el més petit?", { nen: "s", edat: "i" }, `.@ | min_by(.edat) | {nen: .nen, edat: .edat}`],
  ["Qui s'ha apuntat avui?", { noms: "a" }, `{noms: [.@[] | select(.data_inscripcio == "2027-01-12") | .nen]}`],
  ["qui es va apuntar ahir?", { noms: "a" }, `{noms: [.@[] | select(.data_inscripcio == "2027-01-11") | .nen]}`],
  ["Nombre d'inscripcions la setmana passada", { total: "i" }, `{total: ([.@[] | select(.data_inscripcio >= "2027-01-04" and .data_inscripcio <= "2027-01-10")] | length)}`],
  ["Quants s'han apuntat aquest mes?", { total: "i" }, `{total: ([.@[] | select(.data_inscripcio >= "2027-01-01" and .data_inscripcio <= "2027-01-31")] | length)}`],
  ["Quants nens hi ha i quants han pagat?", { inscrits: "i", pagats: "i" }, `{inscrits: (.@ | length), pagats: ([.@[] | select(.pagat)] | length)}`],
  ["Quant hem cobrat i quant falta cobrar?", { cobrat: "n", pendent: "n" }, `{cobrat: (([.@[] | select(.pagat) | .euros] | add) // 0), pendent: (([.@[] | select(.pagat | not) | .euros] | add) // 0)}`],
  ["Quant falta cobrar de les colònies i quantes activitats falten per reservar del viatge?", { euros: "n", activitats: "i" },
    `{euros: (([.inscripcions_colonies[] | select(.pagat | not) | .euros] | add) // 0), activitats: ([.activitats_viatge[] | select(.reservat | not)] | length)}`, ["inscripcions_colonies","activitats_viatge"]],
  ["on és la casa de colònies?", { lloc: "s" }, null, []],
  ["Qui és la monitora del torn de juliol?", { monitora: "s" }, null, []],
]);

// ---------- T6 trobada
tool("habitacions_trobada", [
  ["Quanta gent hi ha a l'habitació 202?", { persones: "i" }, `first(.@[] | ${nm("habitacio","202")}) | {persones: (.qui | length)}`],
  ["quant val la suite per nit?", { euros: "n" }, `first(.@[] | ${nm("habitacio","suite")}) | {euros: .euros_nit}`],
  ["Quan arriba la Núria?", { data: "d" }, `first(.@[] | select(any(.qui[]; ascii_downcase == "núria"))) | {data: .arribada}`],
  ["Habitació de Montserrat", { habitacio: "s" }, `first(.@[] | select(any(.qui[]; ascii_downcase == "montserrat"))) | {habitacio: .habitacio}`],
  ["amb qui comparteix habitació en Joan?", { companys: "a" }, `first(.@[] | select(any(.qui[]; ascii_downcase == "joan"))) | {companys: (.qui | map(select(ascii_downcase != "joan")))}`],
  ["Llits de l'habitació de la Carla", { llits: "i" }, `first(.@[] | select(any(.qui[]; ascii_downcase == "carla"))) | {llits: .llits}`],
  ["On dorm el Biel?", { habitacio: "s" }, `first(.@[] | select(any(.qui[]; ascii_downcase == "biel"))) | {habitacio: .habitacio}`],
  ["Quantes habitacions hem reservat?", { total: "i" }, `{total: (.@ | length)}`],
  ["quantes habitacions arriben el 15 de gener?", { total: "i" }, `{total: ([.@[] | select(.arribada == "2027-01-15")] | length)}`],
  ["Nombre d'habitacions amb més de 2 llits", { total: "i" }, `{total: ([.@[] | select(.llits > 2)] | length)}`],
  ["Quanta gent vindrà en total?", { total: "i" }, `{total: ([.@[] | .qui[]] | length)}`],
  ["Quant costa una nit de totes les habitacions?", { euros: "n" }, `{euros: (([.@[] | .euros_nit] | add) // 0)}`],
  ["Total de llits reservats", { llits: "i" }, `{llits: (([.@[] | .llits] | add) // 0)}`],
  ["quant val una habitació de mitjana per nit?", { mitjana: "n" }, `{mitjana: ([.@[] | .euros_nit] | add / length)}`],
  ["Qui dorm a l'habitació 102?", { persones: "a" }, `first(.@[] | ${nm("habitacio","102")}) | {persones: .qui}`],
  ["Habitacions amb preu inferior a 80 euros per nit", { habitacions: "a" }, `{habitacions: [.@[] | select(.euros_nit < 80) | .habitacio]}`],
  ["qui arriba el dia 14?", { persones: "a" }, `{persones: [.@[] | select(.arribada == "2027-01-14") | .qui[]]}`],
  ["Quines habitacions no són dobles?", { habitacions: "a" }, `{habitacions: [.@[] | select(.llits != 2) | .habitacio]}`],
  ["Quina és l'habitació més cara?", { habitacio: "s", euros: "n" }, `.@ | max_by(.euros_nit) | {habitacio: .habitacio, euros: .euros_nit}`],
  ["quina habitació arriba la propera?", { habitacio: "s", data: "d" }, `[.@[] | select(.arribada >= "2027-01-12")] | min_by(.arribada) | {habitacio: .habitacio, data: .arribada}`],
  ["Quina habitació té més llits?", { habitacio: "s", llits: "i" }, `.@ | max_by(.llits) | {habitacio: .habitacio, llits: .llits}`],
  ["Qui ha arribat ahir?", { persones: "a" }, `{persones: [.@[] | select(.arribada == "2027-01-11") | .qui[]]}`],
  ["qui arriba demà?", { persones: "a" }, `{persones: [.@[] | select(.arribada == "2027-01-13") | .qui[]]}`],
  ["Euros per nit de les habitacions que arriben aquesta setmana", { euros: "n" }, `{euros: (([.@[] | select(.arribada >= "2027-01-11" and .arribada <= "2027-01-17") | .euros_nit] | add) // 0)}`],
  ["Quantes habitacions arriben la setmana que ve?", { total: "i" }, `{total: ([.@[] | select(.arribada >= "2027-01-18" and .arribada <= "2027-01-24")] | length)}`],
  ["Quantes habitacions i quanta gent hi ha?", { habitacions: "i", persones: "i" }, `{habitacions: (.@ | length), persones: ([.@[] | .qui[]] | length)}`],
  ["Quina és l'habitació més gran i quanta gent hi dorm?", { habitacio: "s", persones: "i" }, `.@ | max_by(.llits) | {habitacio: .habitacio, persones: (.qui | length)}`],
  ["Quant val una nit de totes les habitacions de la trobada i quant val l'hotel del viatge?", { habitacions: "n", hotel: "n" },
    `{habitacions: (([.habitacions_trobada[] | .euros_nit] | add) // 0), hotel: (first(.activitats_viatge[] | ${nm("activitat","hotel")}) | .euros)}`, ["habitacions_trobada","activitats_viatge"]],
  ["Quin esmorzar hi ha a l'hotel?", { esmorzar: "s" }, null, []],
  ["quant ha pagat ja la Rosa?", { euros: "n" }, null, []],
]);

// ---------- verify
function schemaOf(props) {
  const p = {};
  for (const [k, c] of Object.entries(props)) {
    p[k] = c === "a" ? { type: "array", items: { type: "string" } } : { type: T[c] };
    if (c === "d") p[k].description = "AAAA-MM-DD";
  }
  return { type: "object", properties: p, required: Object.keys(props) };
}
const out = []; let dropped = 0;
examples.forEach((e, idx) => {
  const ex = { question: e.question, schema: schemaOf(e.props), queries: e.queries, filter: e.filter };
  let res = "";
  if (e.filter !== null) {
    const input = {}; e.queries.forEach(q => input[q] = data[q]);
    try {
      res = execFileSync("jq", ["-c", e.filter], { input: JSON.stringify(input) }).toString().trim();
      const o = JSON.parse(res);
      const keys = Object.keys(e.props).sort().join(), got = Object.keys(o).sort().join();
      if (keys !== got) throw new Error("keys " + got);
      for (const [k, c] of Object.entries(e.props)) {
        const v = o[k]; if (v === null || v === undefined) throw new Error("null " + k);
        const ok = c === "a" ? Array.isArray(v) && v.every(x => typeof x === "string") : c === "i" ? Number.isInteger(v) : c === "n" ? typeof v === "number" : c === "b" ? typeof v === "boolean" : typeof v === "string";
        if (!ok) throw new Error("type " + k);
        if (c === "a" && v.length === 0) throw new Error("empty list " + k);
      }
    } catch (err) { dropped++; console.log("DROP", idx, e.question, String(err).slice(0, 150)); return; }
  }
  out.push(ex);
  console.log(String(idx % 30 + 1).padStart(2), e.question, "=>", res || "(unanswerable)");
});
fs.writeFileSync(DIR + "t30.json", JSON.stringify({ date: "2027-01-12", tools, examples: out }, null, 1));
console.log("done", out.length, "dropped", dropped);
