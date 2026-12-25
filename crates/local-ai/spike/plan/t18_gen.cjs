const fs = require("fs");
const { spawnSync } = require("child_process");
const DATE = "2027-01-19";

const T = {
  partits: [
    ["2026-12-13", "Granollers", "Pavelló del Poblenou", true, 54, 48],
    ["2026-12-16", "Girona", "Pavelló Fontajau", false, 80, 71],
    ["2026-12-20", "Vic", "Pavelló d'Osona", false, 61, 66],
    ["2026-12-27", "Manresa", "Pavelló del Poblenou", true, 70, 52],
    ["2027-01-03", "Mataró", "Pavelló Cirera", false, 58, 60],
    ["2027-01-09", "Sabadell", "Pavelló del Poblenou", true, 66, 59],
    ["2027-01-10", "Vic", "Pavelló del Poblenou", true, 55, 50],
    ["2027-01-13", "Terrassa", "Pavelló Vallparadís", false, 49, 55],
    ["2027-01-17", "Badalona", "Pavelló del Poblenou", true, 72, 64],
    ["2027-01-18", "Reus", "Pavelló Olímpic de Reus", false, 63, 57],
  ].map(([data, rival, lloc, local, punts_nostres, punts_rival]) => ({ data, rival, lloc, local, punts_nostres, punts_rival })),
  calendari: [
    ["2027-01-20", "Lleida", "20:30", "Pavelló del Poblenou"],
    ["2027-01-23", "Tarragona", "18:00", "Pavelló Campclar"],
    ["2027-01-24", "Igualada", "12:00", "Pavelló del Poblenou"],
    ["2027-01-30", "Mollet", "19:00", "Pavelló Plana Lledó"],
    ["2027-02-06", "Granollers", "17:30", "Pavelló del Poblenou"],
    ["2027-02-13", "Vic", "20:00", "Pavelló d'Osona"],
    ["2027-02-20", "Manresa", "19:30", "Pavelló del Poblenou"],
  ].map(([data, rival, hora, lloc]) => ({ data, rival, hora, lloc })),
  sortides: [
    ["2026-12-12", "Cabrera de Mar - Premià", 48, 520, "Jordi", ["Jordi", "Anna", "Pol"]],
    ["2026-12-19", "Pantà de Foix", 62, 710, "Anna", ["Anna", "Marta", "Pol", "Biel"]],
    ["2026-12-26", "Costa del Maresme", 55, 380, "Pol", ["Pol", "Jordi"]],
    ["2027-01-02", "Montseny per Sant Celoni", 74, 1450, "Jordi", ["Jordi", "Anna", "Biel", "Laia"]],
    ["2027-01-09", "Serralada de Marina", 41, 640, "Marta", ["Marta", "Laia", "Pol"]],
    ["2027-01-16", "Vallès Oriental", 66, 820, "Anna", ["Anna", "Jordi", "Marta"]],
    ["2027-01-17", "Sant Llorenç del Munt", 58, 1100, "Biel", ["Biel", "Pol", "Laia", "Anna"]],
    ["2027-01-23", "Delta del Llobregat", 52, 90, "Laia", ["Laia", "Jordi"]],
    ["2027-01-24", "Collserola", 36, 890, "Pol", ["Pol", "Marta", "Biel"]],
    ["2027-01-30", "Berga - Gironella", 70, 1050, "Jordi", ["Jordi", "Anna", "Laia", "Pol"]],
    ["2027-02-06", "Camí Ral del Vallès", 45, 300, "Marta", ["Marta", "Biel"]],
    ["2027-02-13", "Garraf per Sitges", 59, 780, "Anna", ["Anna", "Pol", "Jordi"]],
  ].map(([data, ruta, km, desnivell, guia, apuntats]) => ({ data, ruta, km, desnivell, guia, apuntats })),
  quotes: [
    ["Jordi", 60, true, "quota anual"], ["Anna", 60, true, "quota anual"], ["Pol", 60, false, "quota anual"],
    ["Marta", 60, true, "quota anual"], ["Biel", 60, false, "quota anual"], ["Laia", 60, true, "quota anual"],
    ["Jordi", 45, true, "maillot"], ["Pol", 45, false, "maillot"], ["Anna", 45, true, "maillot"],
    ["Jordi", 25, true, "assegurança"], ["Marta", 25, false, "assegurança"],
  ].map(([soci, euros, pagada, concepte]) => ({ soci, euros, pagada, concepte })),
  sessions: [
    ["2026-12-14", "Núria", 8, "6a", 90, "corda"], ["2026-12-16", "Oriol", 12, "6b", 120, "bloc"],
    ["2026-12-21", "Núria", 10, "6a+", 100, "corda"], ["2026-12-28", "Ferran", 6, "5c", 75, "corda"],
    ["2027-01-05", "Oriol", 14, "6c", 110, "bloc"], ["2027-01-07", "Núria", 9, "6b", 95, "corda"],
    ["2027-01-12", "Ferran", 7, "5c", 80, "bloc"], ["2027-01-14", "Oriol", 15, "6c+", 130, "bloc"],
    ["2027-01-17", "Núria", 11, "6b+", 105, "corda"], ["2027-01-18", "Ferran", 8, "6a", 85, "corda"],
    ["2027-01-19", "Oriol", 13, "6b+", 115, "bloc"],
  ].map(([data, qui, vies, grau_maxim, minuts, zona]) => ({ data, qui, vies, grau_maxim, minuts, zona })),
  abonaments: [
    ["Núria", "mensual", "2027-02-10", 42, true], ["Oriol", "mensual", "2027-01-25", 42, false],
    ["Ferran", "10 entrades", "2027-03-30", 85, true], ["Clàudia", "mensual", "2027-02-20", 42, true],
    ["Joana", "anual", "2027-11-03", 380, true], ["Marc", "10 entrades", "2027-01-31", 85, false],
  ].map(([nom, tipus, caduca, preu, renovat]) => ({ nom, tipus, caduca, preu, renovat })),
  reserves: [
    ["2026-12-15", "18:00", 1, "Eloi", 16, true], ["2026-12-18", "19:30", 2, "Sílvia", 16, true],
    ["2026-12-22", "20:00", 3, "Eloi", 20, true], ["2026-12-29", "10:00", 1, "Gerard", 12, true],
    ["2027-01-04", "18:00", 2, "Sílvia", 16, true], ["2027-01-11", "19:30", 3, "Gerard", 20, true],
    ["2027-01-15", "20:30", 1, "Eloi", 20, false], ["2027-01-19", "19:00", 2, "Carla", 16, false],
    ["2027-01-21", "18:30", 3, "Sílvia", 16, false], ["2027-01-23", "11:00", 1, "Carla", 12, false],
    ["2027-01-26", "20:00", 2, "Gerard", 20, false], ["2027-02-02", "19:00", 1, "Eloi", 16, false],
  ].map(([data, hora, pista, qui, euros, pagat]) => ({ data, hora, pista, qui, euros, pagat })),
  jugadors: [
    ["Eloi", "intermedi", 12, false], ["Sílvia", "avançat", 18, true], ["Gerard", "intermedi", 9, false],
    ["Carla", "iniciació", 4, false], ["Roger", "avançat", 15, false], ["Mireia", "intermedi", 8, true],
  ].map(([nom, nivell, partits_guanyats, esquerra]) => ({ nom, nivell, partits_guanyats, esquerra })),
  despeses: [
    ["2026-12-20", "Reserva de l'apartament", "Marc", 480, "allotjament"],
    ["2026-12-28", "Forfets de 3 dies", "Berta", 396, "forfet"],
    ["2027-01-03", "Lloguer del cotxe", "Joan", 140, "transport"],
    ["2027-01-08", "Lloguer d'esquís", "Irene", 168, "lloguer"],
    ["2027-01-10", "Supermercat pel cap de setmana", "Marc", 92, "menjar"],
    ["2027-01-12", "Cadenes de neu", "Joan", 65, "transport"],
    ["2027-01-15", "Cascos i guants", "Irene", 54, "lloguer"],
    ["2027-01-18", "Sopar a la pista", "Berta", 78, "menjar"],
    ["2027-01-19", "Assegurança de neu", "Marc", 36, "altres"],
    ["2027-01-25", "Lloguer de raquetes", "Irene", 40, "lloguer"],
    ["2027-01-30", "Fondue de comiat", "Joan", 85, "menjar"],
    ["2027-02-04", "Peatge i benzina", "Berta", 90, "transport"],
  ].map(([data, concepte, qui_ho_ha_pagat, euros, categoria]) => ({ data, concepte, qui_ho_ha_pagat, euros, categoria })),
  participants: [
    ["Marc", "Habitació 1", "mitjà", true], ["Berta", "Habitació 1", "expert", true],
    ["Joan", "Habitació 2", "principiant", true], ["Irene", "Habitació 2", "mitjà", false],
    ["Pere", "Habitació 3", "expert", true], ["Mariona", "Habitació 3", "principiant", false],
  ].map(([nom, habitacio, nivell, deposit_pagat]) => ({ nom, habitacio, nivell, deposit_pagat })),
  classes: [
    ["2026-12-14", "hatha", 60, "Neus", ["Roser", "Aina"]], ["2026-12-17", "yin", 75, "Pilar", ["Roser", "Aina", "Teresa"]],
    ["2026-12-21", "vinyasa", 60, "Neus", ["Teresa"]], ["2026-12-28", "hatha", 60, "Pilar", ["Roser"]],
    ["2027-01-02", "hatha", 60, "Pilar", ["Aina"]], ["2027-01-04", "restauratiu", 90, "Pilar", ["Roser", "Teresa"]],
    ["2027-01-07", "vinyasa", 60, "Neus", ["Aina", "Roser", "Teresa"]], ["2027-01-11", "yin", 75, "Pilar", ["Aina"]],
    ["2027-01-14", "hatha", 60, "Neus", ["Roser", "Aina"]], ["2027-01-16", "vinyasa", 45, "Neus", ["Teresa", "Aina"]],
    ["2027-01-18", "yin", 75, "Pilar", ["Roser", "Teresa"]], ["2027-01-19", "hatha", 60, "Neus", ["Roser"]],
  ].map(([data, estil, minuts, professora, assistents]) => ({ data, estil, minuts, professora, assistents })),
  objectius: [
    ["Roser", 3, "menys estrès"], ["Aina", 2, "flexibilitat"], ["Teresa", 2, "dormir millor"], ["Lluc", 1, "espatlla"], ["Mercè", 3, "menys estrès"], ["Jordina", 2, "flexibilitat"],
  ].map(([persona, classes_per_setmana, motivacio]) => ({ persona, classes_per_setmana, motivacio })),
};

const DESC = {
  partits: "Els partits de bàsquet ja jugats: data, rival, lloc, si era a casa, punts nostres i punts del rival.",
  calendari: "Els partits que queden per jugar: data, rival, hora i lloc.",
  sortides: "Les sortides en bicicleta del club: data, ruta, quilòmetres, desnivell, qui guia i la llista de socis apuntats.",
  quotes: "Les quotes dels socis del club: nom del soci, euros, si està pagada i de què és.",
  sessions: "Les sessions d'escalada al gimnàs: data, qui ha escalat, quantes vies, grau màxim, minuts i si era de bloc o de corda.",
  abonaments: "Els abonaments del gimnàs: nom, tipus, data de caducitat, preu en euros i si s'ha renovat.",
  reserves: "Les reserves de pistes de pàdel: data, hora, número de pista, qui l'ha reservada, preu en euros i si està pagada.",
  jugadors: "Els jugadors de pàdel: nom, nivell, partits guanyats i si juguen amb l'esquerra.",
  despeses: "Les despeses del viatge d'esquí: data, concepte, qui l'ha pagada, euros i categoria.",
  participants: "Els participants del viatge d'esquí: nom, habitació, nivell d'esquí i si han pagat el dipòsit.",
  classes: "Les classes de ioga fetes: data, estil, minuts, qui les fa i la llista de persones que hi van anar.",
  objectius: "Els objectius de cada persona de ioga: nom, classes per setmana que vol fer i motivació.",
};

const TOOLS = [
  ["Lliga de bàsquet", ["partits", "calendari"]],
  ["Sortides del club ciclista", ["sortides", "quotes"]],
  ["Gimnàs d'escalada", ["sessions", "abonaments"]],
  ["Pistes de pàdel", ["reserves", "jugadors"]],
  ["Viatge d'esquí", ["despeses", "participants"]],
  ["Registre de ioga", ["classes", "objectius"]],
];

const TY = {
  s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" },
  a: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" },
};
const ex = [];
function E(question, props, queries, filter) {
  const properties = {};
  for (const k of Object.keys(props)) properties[k] = TY[props[k]];
  ex.push({ question, schema: { type: "object", properties, required: Object.keys(props) }, queries, filter });
}
const U = (question, props) => E(question, props, [], null);

// ---------- BASQUET ----------
const A = (r) => `first(.partits[] | select((.rival | ascii_downcase) == "${r}"))`;
E("Quants punts vam fer contra el Reus?", { punts: "i" }, ["partits"], `${A("reus")} | {punts: .punts_nostres}`);
E("On vam jugar contra el Terrassa?", { lloc: "s" }, ["partits"], `${A("terrassa")} | {lloc: .lloc}`);
E("Vam guanyar a Vic el 20 de desembre?", { guanyat: "b" }, ["partits"], `first(.partits[] | select((.rival | ascii_downcase) == "vic" and .data == "2026-12-20")) | {guanyat: (.punts_nostres > .punts_rival)}`);
E("A quina hora juguem amb el Tarragona?", { hora: "s" }, ["calendari"], `first(.calendari[] | select((.rival | ascii_downcase) == "tarragona")) | {hora: .hora}`);
E("Quan toca jugar contra el Mollet?", { data: "d" }, ["calendari"], `first(.calendari[] | select((.rival | ascii_downcase) == "mollet")) | {data: .data}`);
E("Quants punts ens va fer el Badalona?", { punts_rival: "i" }, ["partits"], `${A("badalona")} | {punts_rival: .punts_rival}`);
E("On és el partit amb l'Igualada?", { lloc: "s" }, ["calendari"], `first(.calendari[] | select((.rival | ascii_downcase) == "igualada")) | {lloc: .lloc}`);
E("Quants partits hem jugat fora de casa?", { total: "i" }, ["partits"], `{total: ([.partits[] | select(.local | not)] | length)}`);
E("Nombre total de partits jugats", { total: "i" }, ["partits"], `{total: (.partits | length)}`);
E("Quants partits ens queden?", { total: "i" }, ["calendari"], `{total: (.calendari | length)}`);
E("Quants partits hem guanyat?", { guanyats: "i" }, ["partits"], `{guanyats: ([.partits[] | select(.punts_nostres > .punts_rival)] | length)}`);
E("Total de punts anotats pel nostre equip", { punts: "i" }, ["partits"], `{punts: (([.partits[] | .punts_nostres] | add) // 0)}`);
E("De mitjana, quants punts fem per partit?", { punts: "n" }, ["partits"], `{punts: ([.partits[] | .punts_nostres] | add / length)}`);
E("Quants punts hem fet jugant a casa?", { punts: "i" }, ["partits"], `{punts: (([.partits[] | select(.local) | .punts_nostres] | add) // 0)}`);
E("Punts de mitjana que ens fan quan juguem fora", { punts: "n" }, ["partits"], `{punts: ([.partits[] | select(.local | not) | .punts_rival] | add / length)}`);
E("Llista dels equips que ens han guanyat", { rivals: "a" }, ["partits"], `{rivals: [.partits[] | select(.punts_nostres < .punts_rival) | .rival]}`);
E("Quins rivals vindran al nostre pavelló?", { rivals: "a" }, ["calendari"], `{rivals: [.calendari[] | select(.lloc | ascii_downcase | contains("poblenou")) | .rival]}`);
E("Quins equips hem guanyat jugant a casa?", { rivals: "a" }, ["partits"], `{rivals: [.partits[] | select(.local and .punts_nostres > .punts_rival) | .rival]}`);
E("Quin partit vam fer més punts?", { rival: "s", punts: "i" }, ["partits"], `.partits | max_by(.punts_nostres) | {rival: .rival, punts: .punts_nostres}`);
E("Quin és el proper partit?", { rival: "s", data: "d" }, ["calendari"], `[.calendari[] | select(.data >= "2027-01-19")] | min_by(.data) | {rival: .rival, data: .data}`);
E("Contra qui vam jugar l'últim partit i com va acabar?", { rival: "s", punts_nostres: "i", punts_rival: "i" }, ["partits"], `[.partits[] | select(.data <= "2027-01-19")] | max_by(.data) | {rival: .rival, punts_nostres: .punts_nostres, punts_rival: .punts_rival}`);
E("Qui juguem demà?", { rival: "s" }, ["calendari"], `first(.calendari[] | select(.data == "2027-01-20")) | {rival: .rival}`);
E("Contra qui vam jugar ahir?", { rival: "s" }, ["partits"], `first(.partits[] | select(.data == "2027-01-18")) | {rival: .rival}`);
E("Quins partits tenim la setmana que ve?", { rivals: "a" }, ["calendari"], `{rivals: [.calendari[] | select(.data >= "2027-01-25" and .data <= "2027-01-31") | .rival]}`);
E("Punts anotats aquesta setmana", { punts: "i" }, ["partits"], `{punts: (([.partits[] | select(.data >= "2027-01-18" and .data <= "2027-01-24") | .punts_nostres] | add) // 0)}`);
E("Quants partits hem guanyat els últims 7 dies?", { total: "i" }, ["partits"], `{total: ([.partits[] | select(.data >= "2027-01-13" and .data <= "2027-01-19" and .punts_nostres > .punts_rival)] | length)}`);
E("Contra qui juguem demà i a quina hora?", { rival: "s", hora: "s" }, ["calendari"], `first(.calendari[] | select(.data == "2027-01-20")) | {rival: .rival, hora: .hora}`);
E("Quants partits hem guanyat i quants n'hem perdut?", { guanyats: "i", perduts: "i" }, ["partits"], `{guanyats: ([.partits[] | select(.punts_nostres > .punts_rival)] | length), perduts: ([.partits[] | select(.punts_nostres < .punts_rival)] | length)}`);
U("Quants triples ha fet el Pau aquesta temporada?", { triples: "i" });
E("Quants partits de bàsquet i quantes sortides en bici ens queden?", { partits: "i", sortides: "i" }, ["calendari", "sortides"], `{partits: (.calendari | length), sortides: ([.sortides[] | select(.data >= "2027-01-19")] | length)}`);

// ---------- CICLISME ----------
const S = (t) => `first(.sortides[] | select(.ruta | ascii_downcase | contains("${t}")))`;
E("Quants quilòmetres té la ruta del Montseny?", { km: "n" }, ["sortides"], `${S("montseny")} | {km: .km}`);
E("Qui guia la sortida de Collserola?", { guia: "s" }, ["sortides"], `${S("collserola")} | {guia: .guia}`);
E("Quin desnivell té la de Sant Llorenç?", { desnivell: "i" }, ["sortides"], `${S("sant llorenç")} | {desnivell: .desnivell}`);
E("Quan és la sortida del Garraf?", { data: "d" }, ["sortides"], `${S("garraf")} | {data: .data}`);
E("Qui s'ha apuntat a la del Delta?", { apuntats: "a" }, ["sortides"], `${S("delta")} | {apuntats: .apuntats}`);
E("Quant ha de pagar el Pol pel maillot?", { euros: "n" }, ["quotes"], `first(.quotes[] | select((.soci | ascii_downcase) == "pol" and (.concepte | ascii_downcase | contains("maillot")))) | {euros: .euros}`);
E("L'Anna ha pagat la quota anual?", { pagada: "b" }, ["quotes"], `first(.quotes[] | select((.soci | ascii_downcase) == "anna" and (.concepte | ascii_downcase | contains("quota anual")))) | {pagada: .pagada}`);
E("Quantes sortides hi ha al calendari?", { total: "i" }, ["sortides"], `{total: (.sortides | length)}`);
E("Nombre de sortides guiades per l'Anna", { total: "i" }, ["sortides"], `{total: ([.sortides[] | select((.guia | ascii_downcase) == "anna")] | length)}`);
E("Quantes quotes falten per pagar?", { total: "i" }, ["quotes"], `{total: ([.quotes[] | select(.pagada | not)] | length)}`);
E("A quantes sortides ha anat el Pol?", { total: "i" }, ["sortides"], `{total: ([.sortides[] | select(any(.apuntats[]; ascii_downcase == "pol"))] | length)}`);
E("Quants quilòmetres sumen les sortides que ja hem fet?", { km: "n" }, ["sortides"], `{km: (([.sortides[] | select(.data <= "2027-01-19") | .km] | add) // 0)}`);
E("Quants euros falten per cobrar?", { euros: "n" }, ["quotes"], `{euros: (([.quotes[] | select(.pagada | not) | .euros] | add) // 0)}`);
E("Desnivell mitjà de les sortides que guia el Jordi", { desnivell: "n" }, ["sortides"], `{desnivell: ([.sortides[] | select((.guia | ascii_downcase) == "jordi") | .desnivell] | add / length)}`);
E("Total d'euros pagats per la Laia", { euros: "n" }, ["quotes"], `{euros: (([.quotes[] | select((.soci | ascii_downcase) == "laia" and .pagada) | .euros] | add) // 0)}`);
E("Quines sortides passen dels 60 km?", { rutes: "a" }, ["sortides"], `{rutes: [.sortides[] | select(.km > 60) | .ruta]}`);
E("Qui ha de pagar encara alguna cosa?", { socis: "a" }, ["quotes"], `{socis: ([.quotes[] | select(.pagada | not) | .soci] | unique)}`);
E("Quines rutes ha guiat el Pol?", { rutes: "a" }, ["sortides"], `{rutes: [.sortides[] | select((.guia | ascii_downcase) == "pol") | .ruta]}`);
E("Llista de rutes amb més de 1000 metres de desnivell", { rutes: "a" }, ["sortides"], `{rutes: [.sortides[] | select(.desnivell > 1000) | .ruta]}`);
E("Quina és la ruta més llarga?", { ruta: "s", km: "n" }, ["sortides"], `.sortides | max_by(.km) | {ruta: .ruta, km: .km}`);
E("Quina és la propera sortida?", { ruta: "s", data: "d" }, ["sortides"], `[.sortides[] | select(.data >= "2027-01-19")] | min_by(.data) | {ruta: .ruta, data: .data}`);
E("Quina va ser l'última sortida que vam fer?", { ruta: "s", data: "d" }, ["sortides"], `[.sortides[] | select(.data <= "2027-01-19")] | max_by(.data) | {ruta: .ruta, data: .data}`);
E("Quines sortides tenim aquesta setmana?", { rutes: "a" }, ["sortides"], `{rutes: [.sortides[] | select(.data >= "2027-01-18" and .data <= "2027-01-24") | .ruta]}`);
E("Quantes sortides hi ha la setmana que ve?", { total: "i" }, ["sortides"], `{total: ([.sortides[] | select(.data >= "2027-01-25" and .data <= "2027-01-31")] | length)}`);
E("Quants quilòmetres vam fer la setmana passada?", { km: "n" }, ["sortides"], `{km: (([.sortides[] | select(.data >= "2027-01-11" and .data <= "2027-01-17") | .km] | add) // 0)}`);
E("Hi ha sortida demà?", { hi_ha_sortida: "b" }, ["sortides"], `{hi_ha_sortida: any(.sortides[]; .data == "2027-01-20")}`);
E("Qui guia la propera sortida i quants quilòmetres són?", { guia: "s", km: "n" }, ["sortides"], `[.sortides[] | select(.data >= "2027-01-19")] | min_by(.data) | {guia: .guia, km: .km}`);
E("Quantes quotes hi ha pagades i quants euros s'han cobrat?", { pagades: "i", euros: "n" }, ["quotes"], `{pagades: ([.quotes[] | select(.pagada)] | length), euros: (([.quotes[] | select(.pagada) | .euros] | add) // 0)}`);
U("Quina és la velocitat mitjana de la Laia?", { velocitat: "n" });
E("Quin dia és la propera sortida en bici i qui va escalar ahir?", { data: "d", qui: "s" }, ["sortides", "sessions"], `{data: ([.sortides[] | select(.data >= "2027-01-19")] | min_by(.data) | .data), qui: (first(.sessions[] | select(.data == "2027-01-18")) | .qui)}`);

// ---------- ESCALADA ----------
E("Quin grau va fer l'Oriol el 14 de gener?", { grau: "s" }, ["sessions"], `first(.sessions[] | select((.qui | ascii_downcase) == "oriol" and .data == "2027-01-14")) | {grau: .grau_maxim}`);
E("Quants minuts va escalar la Núria el 17?", { minuts: "i" }, ["sessions"], `first(.sessions[] | select((.qui | ascii_downcase) == "núria" and .data == "2027-01-17")) | {minuts: .minuts}`);
E("Quantes vies va fer el Ferran ahir?", { vies: "i" }, ["sessions"], `first(.sessions[] | select((.qui | ascii_downcase) == "ferran" and .data == "2027-01-18")) | {vies: .vies}`);
E("Quan caduca l'abonament de l'Oriol?", { caduca: "d" }, ["abonaments"], `first(.abonaments[] | select((.nom | ascii_downcase) == "oriol")) | {caduca: .caduca}`);
E("Quant val l'abonament anual?", { euros: "n" }, ["abonaments"], `first(.abonaments[] | select((.tipus | ascii_downcase) == "anual")) | {euros: .preu}`);
E("De quin tipus és l'abonament de la Clàudia?", { tipus: "s" }, ["abonaments"], `first(.abonaments[] | select((.nom | ascii_downcase) == "clàudia")) | {tipus: .tipus}`);
E("El Marc ha renovat l'abonament?", { renovat: "b" }, ["abonaments"], `first(.abonaments[] | select((.nom | ascii_downcase) == "marc")) | {renovat: .renovat}`);
E("La Núria va escalar a bloc o a corda el 21 de desembre?", { zona: "s" }, ["sessions"], `first(.sessions[] | select((.qui | ascii_downcase) == "núria" and .data == "2026-12-21")) | {zona: .zona}`);
E("Quantes sessions hi ha apuntades?", { total: "i" }, ["sessions"], `{total: (.sessions | length)}`);
E("Quantes sessions de bloc s'han fet?", { total: "i" }, ["sessions"], `{total: ([.sessions[] | select(.zona | ascii_downcase | contains("bloc"))] | length)}`);
E("Nombre de vegades que ha vingut l'Oriol", { total: "i" }, ["sessions"], `{total: ([.sessions[] | select((.qui | ascii_downcase) == "oriol")] | length)}`);
E("Quants abonaments no s'han renovat?", { total: "i" }, ["abonaments"], `{total: ([.abonaments[] | select(.renovat | not)] | length)}`);
E("Total de vies que ha fet la Núria", { vies: "i" }, ["sessions"], `{vies: (([.sessions[] | select((.qui | ascii_downcase) == "núria") | .vies] | add) // 0)}`);
E("Quants minuts de mitjana dura una sessió?", { minuts: "n" }, ["sessions"], `{minuts: ([.sessions[] | .minuts] | add / length)}`);
E("Quant hem cobrat entre tots els abonaments?", { euros: "n" }, ["abonaments"], `{euros: (([.abonaments[] | .preu] | add) // 0)}`);
E("Quantes vies de mitjana fa l'Oriol per sessió?", { vies: "n" }, ["sessions"], `{vies: ([.sessions[] | select((.qui | ascii_downcase) == "oriol") | .vies] | add / length)}`);
E("Quins dies ha vingut el Ferran?", { dies: "a" }, ["sessions"], `{dies: [.sessions[] | select((.qui | ascii_downcase) == "ferran") | .data]}`);
E("Quins abonaments caduquen abans de febrer?", { noms: "a" }, ["abonaments"], `{noms: [.abonaments[] | select(.caduca < "2027-02-01") | .nom]}`);
E("Qui ha fet vies de 6c?", { noms: "a" }, ["sessions"], `{noms: ([.sessions[] | select(.grau_maxim | ascii_downcase | contains("6c")) | .qui] | unique)}`);
E("Llista de dies amb sessions de més de 100 minuts", { dies: "a" }, ["sessions"], `{dies: [.sessions[] | select(.minuts > 100) | .data]}`);
E("Qui ha fet més vies en una sola sessió?", { qui: "s", vies: "i" }, ["sessions"], `.sessions | max_by(.vies) | {qui: .qui, vies: .vies}`);
E("Quina va ser la sessió més curta?", { qui: "s", minuts: "i" }, ["sessions"], `.sessions | min_by(.minuts) | {qui: .qui, minuts: .minuts}`);
E("Quin abonament caduca primer?", { nom: "s", caduca: "d" }, ["abonaments"], `.abonaments | min_by(.caduca) | {nom: .nom, caduca: .caduca}`);
E("Qui ha escalat avui?", { qui: "s" }, ["sessions"], `first(.sessions[] | select(.data == "2027-01-19")) | {qui: .qui}`);
E("Quantes sessions hi ha hagut aquesta setmana?", { total: "i" }, ["sessions"], `{total: ([.sessions[] | select(.data >= "2027-01-18" and .data <= "2027-01-24")] | length)}`);
E("Quants minuts va escalar el Ferran la setmana passada?", { minuts: "i" }, ["sessions"], `{minuts: (([.sessions[] | select((.qui | ascii_downcase) == "ferran" and .data >= "2027-01-11" and .data <= "2027-01-17") | .minuts] | add) // 0)}`);
E("Qui ha escalat els últims 7 dies?", { noms: "a" }, ["sessions"], `{noms: ([.sessions[] | select(.data >= "2027-01-13" and .data <= "2027-01-19") | .qui] | unique)}`);
E("Total de vies fetes aquest mes", { vies: "i" }, ["sessions"], `{vies: (([.sessions[] | select(.data >= "2027-01-01" and .data <= "2027-01-31") | .vies] | add) // 0)}`);
E("Quantes sessions ha fet la Núria i quantes vies en total?", { sessions: "i", vies: "i" }, ["sessions"], `{sessions: ([.sessions[] | select((.qui | ascii_downcase) == "núria")] | length), vies: (([.sessions[] | select((.qui | ascii_downcase) == "núria") | .vies] | add) // 0)}`);
E("Quan caduca l'abonament del Ferran i quant va costar?", { caduca: "d", euros: "n" }, ["abonaments"], `first(.abonaments[] | select((.nom | ascii_downcase) == "ferran")) | {caduca: .caduca, euros: .preu}`);
U("Quantes calories ha cremat la Núria?", { calories: "i" });
E("Qui ha escalat avui i a quina hora és la pista de pàdel d'avui?", { qui: "s", hora: "s" }, ["sessions", "reserves"], `{qui: (first(.sessions[] | select(.data == "2027-01-19")) | .qui), hora: (first(.reserves[] | select(.data == "2027-01-19")) | .hora)}`);

// ---------- PADEL ----------
E("A quina hora té pista la Carla dissabte?", { hora: "s" }, ["reserves"], `first(.reserves[] | select((.qui | ascii_downcase) == "carla" and .data == "2027-01-23")) | {hora: .hora}`);
E("Quina pista té el Gerard el 26 de gener?", { pista: "i" }, ["reserves"], `first(.reserves[] | select((.qui | ascii_downcase) == "gerard" and .data == "2027-01-26")) | {pista: .pista}`);
E("Quant val la reserva de la Sílvia de dijous?", { euros: "n" }, ["reserves"], `first(.reserves[] | select((.qui | ascii_downcase) == "sílvia" and .data == "2027-01-21")) | {euros: .euros}`);
E("Qui té la pista 3 el 21 de gener?", { qui: "s" }, ["reserves"], `first(.reserves[] | select(.pista == 3 and .data == "2027-01-21")) | {qui: .qui}`);
E("L'Eloi ha pagat la pista del 15 de gener?", { pagada: "b" }, ["reserves"], `first(.reserves[] | select((.qui | ascii_downcase) == "eloi" and .data == "2027-01-15")) | {pagada: .pagat}`);
E("Quin nivell té la Carla?", { nivell: "s" }, ["jugadors"], `first(.jugadors[] | select((.nom | ascii_downcase) == "carla")) | {nivell: .nivell}`);
E("El Roger juga amb l'esquerra?", { esquerra: "b" }, ["jugadors"], `first(.jugadors[] | select((.nom | ascii_downcase) == "roger")) | {esquerra: .esquerra}`);
E("Quants partits ha guanyat la Mireia?", { partits: "i" }, ["jugadors"], `first(.jugadors[] | select((.nom | ascii_downcase) == "mireia")) | {partits: .partits_guanyats}`);
E("Quantes reserves hi ha en total?", { total: "i" }, ["reserves"], `{total: (.reserves | length)}`);
E("Quantes reserves ha fet l'Eloi?", { total: "i" }, ["reserves"], `{total: ([.reserves[] | select((.qui | ascii_downcase) == "eloi")] | length)}`);
E("Nombre de jugadors apuntats", { total: "i" }, ["jugadors"], `{total: (.jugadors | length)}`);
E("Quantes reserves estan sense pagar?", { total: "i" }, ["reserves"], `{total: ([.reserves[] | select(.pagat | not)] | length)}`);
E("Total d'euros pagats pel Gerard", { euros: "n" }, ["reserves"], `{euros: (([.reserves[] | select((.qui | ascii_downcase) == "gerard" and .pagat) | .euros] | add) // 0)}`);
E("Quants euros queden per pagar de pistes?", { euros: "n" }, ["reserves"], `{euros: (([.reserves[] | select(.pagat | not) | .euros] | add) // 0)}`);
E("Quin és el preu mitjà d'una reserva?", { euros: "n" }, ["reserves"], `{euros: ([.reserves[] | .euros] | add / length)}`);
E("Quant porta gastat la Sílvia en pistes?", { euros: "n" }, ["reserves"], `{euros: (([.reserves[] | select((.qui | ascii_downcase) == "sílvia") | .euros] | add) // 0)}`);
E("Quins jugadors juguen amb l'esquerra?", { noms: "a" }, ["jugadors"], `{noms: [.jugadors[] | select(.esquerra) | .nom]}`);
E("Dies de les reserves a partir de les 20:00", { dies: "a" }, ["reserves"], `{dies: [.reserves[] | select(.hora >= "20:00") | .data]}`);
E("Qui ha reservat la pista 1?", { noms: "a" }, ["reserves"], `{noms: ([.reserves[] | select(.pista == 1) | .qui] | unique)}`);
E("Quins jugadors són de nivell avançat?", { noms: "a" }, ["jugadors"], `{noms: [.jugadors[] | select((.nivell | ascii_downcase) == "avançat") | .nom]}`);
E("Qui ha guanyat més partits?", { nom: "s", partits: "i" }, ["jugadors"], `.jugadors | max_by(.partits_guanyats) | {nom: .nom, partits: .partits_guanyats}`);
E("Quina és la propera reserva?", { qui: "s", data: "d", hora: "s" }, ["reserves"], `[.reserves[] | select(.data >= "2027-01-19")] | min_by(.data) | {qui: .qui, data: .data, hora: .hora}`);
E("Quina va ser l'última pista que es va pagar?", { qui: "s", data: "d" }, ["reserves"], `[.reserves[] | select(.pagat and .data <= "2027-01-19")] | max_by(.data) | {qui: .qui, data: .data}`);
E("Qui juga avui?", { qui: "s" }, ["reserves"], `first(.reserves[] | select(.data == "2027-01-19")) | {qui: .qui}`);
E("Quantes reserves hi ha aquesta setmana?", { total: "i" }, ["reserves"], `{total: ([.reserves[] | select(.data >= "2027-01-18" and .data <= "2027-01-24")] | length)}`);
E("Quants euros costen les reserves de la setmana que ve?", { euros: "n" }, ["reserves"], `{euros: (([.reserves[] | select(.data >= "2027-01-25" and .data <= "2027-01-31") | .euros] | add) // 0)}`);
E("Quantes pistes vam reservar la setmana passada?", { total: "i" }, ["reserves"], `{total: ([.reserves[] | select(.data >= "2027-01-11" and .data <= "2027-01-17")] | length)}`);
E("Hi ha alguna reserva demà?", { hi_ha_reserva: "b" }, ["reserves"], `{hi_ha_reserva: any(.reserves[]; .data == "2027-01-20")}`);
E("Quantes reserves hi ha aquest mes?", { total: "i" }, ["reserves"], `{total: ([.reserves[] | select(.data >= "2027-01-01" and .data <= "2027-01-31")] | length)}`);
E("A quina pista i a quina hora juga la Sílvia dijous?", { pista: "i", hora: "s" }, ["reserves"], `first(.reserves[] | select((.qui | ascii_downcase) == "sílvia" and .data == "2027-01-21")) | {pista: .pista, hora: .hora}`);
E("Quantes reserves ha fet el Gerard i quant ha gastat?", { reserves: "i", euros: "n" }, ["reserves"], `{reserves: ([.reserves[] | select((.qui | ascii_downcase) == "gerard")] | length), euros: (([.reserves[] | select((.qui | ascii_downcase) == "gerard") | .euros] | add) // 0)}`);
U("Qui ha guanyat la final del torneig?", { guanyador: "s" });
E("Quant val la pista de dijous i qui ha pagat l'apartament de l'esquí?", { euros: "n", qui: "s" }, ["reserves", "despeses"], `{euros: (first(.reserves[] | select(.data == "2027-01-21")) | .euros), qui: (first(.despeses[] | select(.concepte | ascii_downcase | contains("apartament"))) | .qui_ho_ha_pagat)}`);

// ---------- ESQUI ----------
const X = (t) => `first(.despeses[] | select(.concepte | ascii_downcase | contains("${t}")))`;
E("Quant va costar l'apartament?", { euros: "n" }, ["despeses"], `${X("apartament")} | {euros: .euros}`);
E("Qui va pagar els forfets?", { qui: "s" }, ["despeses"], `${X("forfets")} | {qui: .qui_ho_ha_pagat}`);
E("Quan es va pagar el lloguer d'esquís?", { data: "d" }, ["despeses"], `${X("esquís")} | {data: .data}`);
E("A quina habitació dorm la Mariona?", { habitacio: "s" }, ["participants"], `first(.participants[] | select((.nom | ascii_downcase) == "mariona")) | {habitacio: .habitacio}`);
E("Quin nivell d'esquí té el Joan?", { nivell: "s" }, ["participants"], `first(.participants[] | select((.nom | ascii_downcase) == "joan")) | {nivell: .nivell}`);
E("La Irene ha pagat el dipòsit?", { pagat: "b" }, ["participants"], `first(.participants[] | select((.nom | ascii_downcase) == "irene")) | {pagat: .deposit_pagat}`);
E("En quina categoria entra el sopar a la pista?", { categoria: "s" }, ["despeses"], `${X("sopar")} | {categoria: .categoria}`);
E("Qui paga les cadenes?", { qui: "s" }, ["despeses"], `${X("cadenes")} | {qui: .qui_ho_ha_pagat}`);
E("Quantes despeses hi ha apuntades?", { total: "i" }, ["despeses"], `{total: (.despeses | length)}`);
E("Nombre de despeses pagades per la Irene", { total: "i" }, ["despeses"], `{total: ([.despeses[] | select((.qui_ho_ha_pagat | ascii_downcase) == "irene")] | length)}`);
E("Quants som a l'excursió?", { total: "i" }, ["participants"], `{total: (.participants | length)}`);
E("Quanta gent encara no ha pagat el dipòsit?", { total: "i" }, ["participants"], `{total: ([.participants[] | select(.deposit_pagat | not)] | length)}`);
E("Quant s'ha gastat en total?", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | .euros] | add) // 0)}`);
E("Total d'euros pagats per la Berta", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | select((.qui_ho_ha_pagat | ascii_downcase) == "berta") | .euros] | add) // 0)}`);
E("Quant ens ha costat el menjar?", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | select((.categoria | ascii_downcase) == "menjar") | .euros] | add) // 0)}`);
E("Despesa mitjana dels lloguers", { euros: "n" }, ["despeses"], `{euros: ([.despeses[] | select((.categoria | ascii_downcase) == "lloguer") | .euros] | add / length)}`);
E("Qui dorm a l'habitació 2?", { noms: "a" }, ["participants"], `{noms: [.participants[] | select(.habitacio | ascii_downcase | contains("2")) | .nom]}`);
E("Quines despeses passen dels 100 euros?", { conceptes: "a" }, ["despeses"], `{conceptes: [.despeses[] | select(.euros > 100) | .concepte]}`);
E("Llista de participants amb nivell expert", { noms: "a" }, ["participants"], `{noms: [.participants[] | select((.nivell | ascii_downcase) == "expert") | .nom]}`);
E("Què s'ha pagat de transport?", { conceptes: "a" }, ["despeses"], `{conceptes: [.despeses[] | select((.categoria | ascii_downcase) == "transport") | .concepte]}`);
E("Quina ha estat la despesa més cara?", { concepte: "s", euros: "n" }, ["despeses"], `.despeses | max_by(.euros) | {concepte: .concepte, euros: .euros}`);
E("Quina és la despesa més barata?", { concepte: "s", euros: "n" }, ["despeses"], `.despeses | min_by(.euros) | {concepte: .concepte, euros: .euros}`);
E("Quina va ser l'última despesa i qui la va pagar?", { concepte: "s", qui: "s" }, ["despeses"], `[.despeses[] | select(.data <= "2027-01-19")] | max_by(.data) | {concepte: .concepte, qui: .qui_ho_ha_pagat}`);
E("Què es va pagar ahir?", { concepte: "s" }, ["despeses"], `first(.despeses[] | select(.data == "2027-01-18")) | {concepte: .concepte}`);
E("Quant s'ha gastat aquesta setmana?", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | select(.data >= "2027-01-18" and .data <= "2027-01-24") | .euros] | add) // 0)}`);
E("Quant va gastar la Irene la setmana passada?", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | select((.qui_ho_ha_pagat | ascii_downcase) == "irene" and .data >= "2027-01-11" and .data <= "2027-01-17") | .euros] | add) // 0)}`);
E("Quantes despeses hi ha els últims 7 dies?", { total: "i" }, ["despeses"], `{total: ([.despeses[] | select(.data >= "2027-01-13" and .data <= "2027-01-19")] | length)}`);
E("Total d'euros gastats aquest mes", { euros: "n" }, ["despeses"], `{euros: (([.despeses[] | select(.data >= "2027-01-01" and .data <= "2027-01-31") | .euros] | add) // 0)}`);
E("Quant va costar el cotxe i qui el va pagar?", { euros: "n", qui: "s" }, ["despeses"], `${X("cotxe")} | {euros: .euros, qui: .qui_ho_ha_pagat}`);
E("Quantes persones som i quantes han pagat el dipòsit?", { total: "i", pagats: "i" }, ["participants"], `{total: (.participants | length), pagats: ([.participants[] | select(.deposit_pagat)] | length)}`);
U("Quanta neu hi haurà aquell cap de setmana?", { centimetres: "i" });
E("Quant hem gastat ahir a l'esquí i quin estil de ioga vam fer?", { euros: "n", estil: "s" }, ["despeses", "classes"], `{euros: (([.despeses[] | select(.data == "2027-01-18") | .euros] | add) // 0), estil: (first(.classes[] | select(.data == "2027-01-18")) | .estil)}`);

// ---------- IOGA ----------
E("Qui feia la classe del 18 de gener?", { professora: "s" }, ["classes"], `first(.classes[] | select(.data == "2027-01-18")) | {professora: .professora}`);
E("Quants minuts va durar la classe de restauratiu?", { minuts: "i" }, ["classes"], `first(.classes[] | select((.estil | ascii_downcase) == "restauratiu")) | {minuts: .minuts}`);
E("Qui va venir a la classe del 14 de gener?", { persones: "a" }, ["classes"], `first(.classes[] | select(.data == "2027-01-14")) | {persones: .assistents}`);
E("Quin estil es va fer el 7 de gener?", { estil: "s" }, ["classes"], `first(.classes[] | select(.data == "2027-01-07")) | {estil: .estil}`);
E("Quin objectiu té la Teresa?", { motivacio: "s" }, ["objectius"], `first(.objectius[] | select((.persona | ascii_downcase) == "teresa")) | {motivacio: .motivacio}`);
E("Quantes classes a la setmana vol fer l'Aina?", { classes: "i" }, ["objectius"], `first(.objectius[] | select((.persona | ascii_downcase) == "aina")) | {classes: .classes_per_setmana}`);
E("Quin dia va ser la classe de 45 minuts?", { data: "d" }, ["classes"], `first(.classes[] | select(.minuts == 45)) | {data: .data}`);
E("Qui portava la classe del 28 de desembre?", { professora: "s" }, ["classes"], `first(.classes[] | select(.data == "2026-12-28")) | {professora: .professora}`);
E("Quantes classes hem registrat?", { total: "i" }, ["classes"], `{total: (.classes | length)}`);
E("Nombre de classes de hatha", { total: "i" }, ["classes"], `{total: ([.classes[] | select((.estil | ascii_downcase) == "hatha")] | length)}`);
E("Quantes classes ha fet la Neus?", { total: "i" }, ["classes"], `{total: ([.classes[] | select((.professora | ascii_downcase) == "neus")] | length)}`);
E("Quantes vegades ha anat la Roser a classe?", { total: "i" }, ["classes"], `{total: ([.classes[] | select(any(.assistents[]; ascii_downcase == "roser"))] | length)}`);
E("Quants minuts de ioga s'han fet en total?", { minuts: "i" }, ["classes"], `{minuts: (([.classes[] | .minuts] | add) // 0)}`);
E("Durada mitjana d'una classe", { minuts: "n" }, ["classes"], `{minuts: ([.classes[] | .minuts] | add / length)}`);
E("Quant temps de ioga ha fet la Teresa?", { minuts: "i" }, ["classes"], `{minuts: (([.classes[] | select(any(.assistents[]; ascii_downcase == "teresa")) | .minuts] | add) // 0)}`);
E("Quants minuts de yin hem fet?", { minuts: "i" }, ["classes"], `{minuts: (([.classes[] | select((.estil | ascii_downcase) == "yin") | .minuts] | add) // 0)}`);
E("Quins estils hem practicat?", { estils: "a" }, ["classes"], `{estils: ([.classes[] | .estil] | unique)}`);
E("Quines classes han durat més d'una hora?", { dies: "a" }, ["classes"], `{dies: [.classes[] | select(.minuts > 60) | .data]}`);
E("Qui té com a objectiu fer 2 classes per setmana?", { noms: "a" }, ["objectius"], `{noms: [.objectius[] | select(.classes_per_setmana == 2) | .persona]}`);
E("Quins dies ha fet classe la Pilar?", { dies: "a" }, ["classes"], `{dies: [.classes[] | select((.professora | ascii_downcase) == "pilar") | .data]}`);
E("Quina va ser la classe més llarga?", { estil: "s", minuts: "i", data: "d" }, ["classes"], `.classes | max_by(.minuts) | {estil: .estil, minuts: .minuts, data: .data}`);
E("Quina va ser la classe més curta?", { estil: "s", minuts: "i" }, ["classes"], `.classes | min_by(.minuts) | {estil: .estil, minuts: .minuts}`);
E("Quina és l'última classe que hem fet?", { data: "d", estil: "s" }, ["classes"], `[.classes[] | select(.data <= "2027-01-19")] | max_by(.data) | {data: .data, estil: .estil}`);
E("Hem fet ioga avui?", { ha_fet_ioga: "b" }, ["classes"], `{ha_fet_ioga: any(.classes[]; .data == "2027-01-19")}`);
E("Qui va anar a classe ahir?", { persones: "a" }, ["classes"], `first(.classes[] | select(.data == "2027-01-18")) | {persones: .assistents}`);
E("Quantes classes hi ha hagut aquesta setmana?", { total: "i" }, ["classes"], `{total: ([.classes[] | select(.data >= "2027-01-18" and .data <= "2027-01-24")] | length)}`);
E("Quants minuts de ioga vam fer la setmana passada?", { minuts: "i" }, ["classes"], `{minuts: (([.classes[] | select(.data >= "2027-01-11" and .data <= "2027-01-17") | .minuts] | add) // 0)}`);
E("Total de classes d'aquest mes", { total: "i" }, ["classes"], `{total: ([.classes[] | select(.data >= "2027-01-01" and .data <= "2027-01-31")] | length)}`);
E("Quantes classes hi ha hagut els últims 7 dies?", { total: "i" }, ["classes"], `{total: ([.classes[] | select(.data >= "2027-01-13" and .data <= "2027-01-19")] | length)}`);
E("Quina va ser l'última classe i qui la feia?", { estil: "s", professora: "s" }, ["classes"], `[.classes[] | select(.data <= "2027-01-19")] | max_by(.data) | {estil: .estil, professora: .professora}`);
E("Quantes classes ha fet la Pilar i quants minuts?", { classes: "i", minuts: "i" }, ["classes"], `{classes: ([.classes[] | select((.professora | ascii_downcase) == "pilar")] | length), minuts: (([.classes[] | select((.professora | ascii_downcase) == "pilar") | .minuts] | add) // 0)}`);
U("Quants quilos ha perdut la Roser?", { quilos: "n" });
E("Quin estil de ioga vam fer avui i contra qui juguem demà?", { estil: "s", rival: "s" }, ["classes", "calendari"], `{estil: (first(.classes[] | select(.data == "2027-01-19")) | .estil), rival: (first(.calendari[] | select(.data == "2027-01-20")) | .rival)}`);

// ---------- verify ----------
let kept = [], dropped = [];
for (const e of ex) {
  if (e.filter === null) { kept.push(e); continue; }
  const input = {};
  for (const q of e.queries) input[q] = T[q];
  const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
  let ok = r.status === 0;
  let out = null;
  if (ok) {
    try { out = JSON.parse(r.stdout); } catch { ok = false; }
  }
  if (ok) {
    const want = Object.keys(e.schema.properties).sort().join();
    ok = out && typeof out === "object" && Object.keys(out).sort().join() === want && Object.values(out).every((v) => v !== null);
  }
  console.log((ok ? "OK  " : "BAD ") + e.question + "  =>  " + (ok ? JSON.stringify(out) : r.stderr + r.stdout));
  (ok ? kept : dropped).push(e);
}
const tools = TOOLS.map(([name, qs]) => ({
  name,
  queries: qs.map((q) => ({ name: q, description: DESC[q], records: T[q] })),
}));
fs.writeFileSync(__dirname + "/t18.json", JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log("kept", kept.length, "dropped", dropped.length);
