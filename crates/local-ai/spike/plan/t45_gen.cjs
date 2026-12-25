const fs = require("fs");
const { spawnSync } = require("child_process");
const DATE = "2026-10-07";

const TYPES = {
  i: { type: "integer" }, n: { type: "number" }, s: { type: "string" }, b: { type: "boolean" },
  l: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" },
};
function schema(spec) {
  const properties = {}; const required = [];
  for (const p of spec.split(",")) { const [k, t] = p.split(":"); properties[k] = TYPES[t]; required.push(k); }
  return { type: "object", properties, required };
}

// ---------- tools ----------
const tools = [
  { name: "Tallers d'artesania", queries: [
    { name: "classes_taller", description: "Les classes del calendari de tallers: títol, qui la fa (monitora), data, durada en minuts, preu en euros i si està plena.", records: [
      { titol: "Ceràmica bàsica", monitora: "Núria Soler", data: "2026-09-14", minuts: 120, preu: 35, plena: true },
      { titol: "Teixit amb teler", monitora: "Sílvia Ferrer", data: "2026-09-22", minuts: 90, preu: 28, plena: false },
      { titol: "Enquadernació", monitora: "Jordi Puig", data: "2026-09-30", minuts: 150, preu: 40, plena: true },
      { titol: "Brodat japonès", monitora: "Sílvia Ferrer", data: "2026-10-03", minuts: 90, preu: 25, plena: false },
      { titol: "Ceràmica bàsica", monitora: "Núria Soler", data: "2026-10-07", minuts: 120, preu: 35, plena: false },
      { titol: "Marqueteria", monitora: "Eloi Vidal", data: "2026-10-09", minuts: 180, preu: 55, plena: false },
      { titol: "Cistelleria", monitora: "Montserrat Roca", data: "2026-10-10", minuts: 150, preu: 45, plena: true },
      { titol: "Tintes naturals", monitora: "Núria Soler", data: "2026-10-14", minuts: 120, preu: 38, plena: false },
      { titol: "Teixit amb teler", monitora: "Sílvia Ferrer", data: "2026-10-21", minuts: 90, preu: 28, plena: false },
      { titol: "Marqueteria", monitora: "Eloi Vidal", data: "2026-11-04", minuts: 180, preu: 55, plena: true },
    ] },
    { name: "inscripcions_taller", description: "Les inscripcions als tallers: la persona, la classe, si ha pagat i quants euros ha pagat.", records: [
      { persona: "Laia Martí", classe: "Ceràmica bàsica", ha_pagat: true, euros: 35 },
      { persona: "Pau Gual", classe: "Marqueteria", ha_pagat: false, euros: 0 },
      { persona: "Mercè Costa", classe: "Cistelleria", ha_pagat: true, euros: 45 },
      { persona: "Pau Gual", classe: "Tintes naturals", ha_pagat: true, euros: 38 },
      { persona: "Marta Illa", classe: "Brodat japonès", ha_pagat: false, euros: 0 },
      { persona: "Laia Martí", classe: "Teixit amb teler", ha_pagat: true, euros: 28 },
      { persona: "Oriol Bosch", classe: "Marqueteria", ha_pagat: true, euros: 55 },
      { persona: "Marta Illa", classe: "Enquadernació", ha_pagat: true, euros: 40 },
    ] } ] },
  { name: "Estoc de teles", queries: [
    { name: "estoc_materials", description: "Els materials de l'estoc: nom, categoria (tela o fil), metres que en queden, preu del metre en euros, data de l'última compra i si en queda poc.", records: [
      { nom: "Lli blanc", categoria: "tela", metres: 24, preu_metre: 12, ultima_compra: "2026-09-02", queda_poc: false },
      { nom: "Cotó orgànic", categoria: "tela", metres: 40, preu_metre: 9, ultima_compra: "2026-09-18", queda_poc: false },
      { nom: "Llana merina", categoria: "fil", metres: 6, preu_metre: 18, ultima_compra: "2026-08-30", queda_poc: true },
      { nom: "Seda salvatge", categoria: "tela", metres: 4, preu_metre: 34, ultima_compra: "2026-09-25", queda_poc: true },
      { nom: "Cotó estampat", categoria: "tela", metres: 15, preu_metre: 11, ultima_compra: "2026-10-01", queda_poc: false },
      { nom: "Fil de brodar", categoria: "fil", metres: 120, preu_metre: 1, ultima_compra: "2026-09-10", queda_poc: false },
      { nom: "Pana negra", categoria: "tela", metres: 3, preu_metre: 16, ultima_compra: "2026-09-05", queda_poc: true },
      { nom: "Cordill de iuta", categoria: "fil", metres: 50, preu_metre: 2, ultima_compra: "2026-10-05", queda_poc: false },
      { nom: "Vellut vermell", categoria: "tela", metres: 9, preu_metre: 22, ultima_compra: "2026-09-28", queda_poc: false },
      { nom: "Llana de xai", categoria: "fil", metres: 14, preu_metre: 15, ultima_compra: "2026-10-06", queda_poc: false },
    ] },
    { name: "comandes_proveidor", description: "Les comandes als proveïdors: proveïdor, material, euros que costa, data d'arribada prevista i si ja s'ha rebut.", records: [
      { proveidor: "Teixits Rius", material: "Lli blanc", euros: 288, arribada: "2026-10-12", rebuda: false },
      { proveidor: "Filats Canudas", material: "Llana merina", euros: 108, arribada: "2026-10-09", rebuda: false },
      { proveidor: "Teixits Rius", material: "Seda salvatge", euros: 136, arribada: "2026-10-20", rebuda: false },
      { proveidor: "Merceria Pons", material: "Fil de brodar", euros: 60, arribada: "2026-09-12", rebuda: true },
      { proveidor: "Filats Canudas", material: "Llana de xai", euros: 210, arribada: "2026-10-06", rebuda: true },
      { proveidor: "Teixits Rius", material: "Pana negra", euros: 48, arribada: "2026-10-14", rebuda: false },
      { proveidor: "Merceria Pons", material: "Cordill de iuta", euros: 100, arribada: "2026-10-05", rebuda: true },
      { proveidor: "Teixits Vilà", material: "Vellut vermell", euros: 198, arribada: "2026-09-28", rebuda: true },
    ] } ] },
  { name: "Cua de reparacions", queries: [
    { name: "cua_reparacions", description: "Les peces que han portat a la botiga de arregls: client, peça, estat (pendent, en curs o llesta), si és urgent, preu en euros i data d'entrega.", records: [
      { client: "Anna Vilaró", peca: "Jaqueta de pell", estat: "en curs", urgent: true, euros: 45, entrega: "2026-10-08" },
      { client: "Joan Casals", peca: "Pantalons texans", estat: "pendent", urgent: false, euros: 12, entrega: "2026-10-15" },
      { client: "Mercè Tort", peca: "Abric de llana", estat: "llesta", urgent: false, euros: 30, entrega: "2026-10-02" },
      { client: "Pere Aldomà", peca: "Cremallera de motxilla", estat: "pendent", urgent: true, euros: 15, entrega: "2026-10-09" },
      { client: "Anna Vilaró", peca: "Faldilla", estat: "llesta", urgent: false, euros: 18, entrega: "2026-09-29" },
      { client: "Cristina Ribes", peca: "Vestit de núvia", estat: "en curs", urgent: true, euros: 120, entrega: "2026-10-24" },
      { client: "Joan Casals", peca: "Camisa", estat: "pendent", urgent: false, euros: 10, entrega: "2026-10-12" },
      { client: "Neus Pujol", peca: "Jersei", estat: "en curs", urgent: false, euros: 22, entrega: "2026-10-10" },
      { client: "Mercè Tort", peca: "Botons d'abric", estat: "llesta", urgent: false, euros: 8, entrega: "2026-10-05" },
      { client: "Alba Serra", peca: "Sac de dormir", estat: "pendent", urgent: true, euros: 35, entrega: "2026-11-02" },
    ] },
    { name: "hores_taller", description: "Les sessions de feina a la botiga: qui ha treballat, en quina peça, quantes hores i quin dia.", records: [
      { qui: "Rosa Bover", peca: "Jaqueta de pell", hores: 3, dia: "2026-10-05" },
      { qui: "Marc Pla", peca: "Abric de llana", hores: 2, dia: "2026-09-30" },
      { qui: "Rosa Bover", peca: "Vestit de núvia", hores: 5, dia: "2026-10-06" },
      { qui: "Marc Pla", peca: "Cremallera de motxilla", hores: 1, dia: "2026-10-07" },
      { qui: "Rosa Bover", peca: "Vestit de núvia", hores: 4, dia: "2026-10-02" },
      { qui: "Marc Pla", peca: "Jersei", hores: 2, dia: "2026-10-06" },
      { qui: "Rosa Bover", peca: "Faldilla", hores: 2, dia: "2026-09-28" },
      { qui: "Marc Pla", peca: "Jaqueta de pell", hores: 1, dia: "2026-10-07" },
    ] } ] },
  { name: "Préstec d'eines", queries: [
    { name: "prestecs_eines", description: "Els préstecs d'eines: eina, qui se l'ha endut, dia de sortida, dia previst de tornada, fiança en euros i si ja l'ha tornada.", records: [
      { eina: "Trepant", qui_la_te: "Ramon Fabra", sortida: "2026-09-20", retorn: "2026-09-27", fianca: 20, tornada: true },
      { eina: "Serra de calar", qui_la_te: "Eva Camps", sortida: "2026-09-30", retorn: "2026-10-07", fianca: 15, tornada: false },
      { eina: "Escala de tisora", qui_la_te: "Ramon Fabra", sortida: "2026-10-02", retorn: "2026-10-09", fianca: 25, tornada: false },
      { eina: "Hidronetejadora", qui_la_te: "Gemma Roig", sortida: "2026-10-03", retorn: "2026-10-06", fianca: 40, tornada: false },
      { eina: "Trepant", qui_la_te: "Ivan Soler", sortida: "2026-10-05", retorn: "2026-10-12", fianca: 20, tornada: false },
      { eina: "Cisalla", qui_la_te: "Eva Camps", sortida: "2026-09-15", retorn: "2026-09-22", fianca: 10, tornada: true },
      { eina: "Soldador", qui_la_te: "Pol Marsal", sortida: "2026-09-25", retorn: "2026-10-02", fianca: 15, tornada: true },
      { eina: "Lijadora", qui_la_te: "Gemma Roig", sortida: "2026-10-06", retorn: "2026-10-13", fianca: 20, tornada: false },
      { eina: "Serra de calar", qui_la_te: "Pol Marsal", sortida: "2026-09-10", retorn: "2026-09-17", fianca: 15, tornada: true },
      { eina: "Hidronetejadora", qui_la_te: "Ramon Fabra", sortida: "2026-10-07", retorn: "2026-10-14", fianca: 40, tornada: false },
    ] },
    { name: "cataleg_eines", description: "El catàleg d'eines de l'associació: nom, categoria (elèctrica o manual), valor en euros i any de compra.", records: [
      { eina: "Trepant", categoria: "elèctrica", valor: 85, any_compra: 2019 },
      { eina: "Serra de calar", categoria: "elèctrica", valor: 60, any_compra: 2021 },
      { eina: "Escala de tisora", categoria: "manual", valor: 120, any_compra: 2017 },
      { eina: "Hidronetejadora", categoria: "elèctrica", valor: 210, any_compra: 2023 },
      { eina: "Cisalla", categoria: "manual", valor: 25, any_compra: 2015 },
      { eina: "Soldador", categoria: "elèctrica", valor: 45, any_compra: 2020 },
      { eina: "Lijadora", categoria: "elèctrica", valor: 70, any_compra: 2022 },
      { eina: "Martell de goma", categoria: "manual", valor: 12, any_compra: 2018 },
    ] } ] },
  { name: "Parades de la fira", queries: [
    { name: "parades_fira", description: "Les parades de la fira d'artesania: nom de la parada, responsable, lloguer en euros, dia de la fira, si ha pagat el lloguer i anys que fa que participa.", records: [
      { parada: "Mel de Berga", responsable: "Teresa Camprubí", lloguer: 30, dia: "2026-10-10", pagat: true, anys: 6 },
      { parada: "Ceràmica La Roca", responsable: "Sílvia Anglada", lloguer: 45, dia: "2026-10-10", pagat: false, anys: 2 },
      { parada: "Formatges Pirineu", responsable: "Jaume Sala", lloguer: 50, dia: "2026-10-17", pagat: true, anys: 9 },
      { parada: "Joies de vidre", responsable: "Núria Casas", lloguer: 35, dia: "2026-10-17", pagat: false, anys: 1 },
      { parada: "Pa de pagès", responsable: "Quim Verdaguer", lloguer: 40, dia: "2026-10-24", pagat: true, anys: 12 },
      { parada: "Cistells Vallès", responsable: "Sílvia Anglada", lloguer: 25, dia: "2026-10-24", pagat: true, anys: 2 },
      { parada: "Sabons artesans", responsable: "Mireia Font", lloguer: 30, dia: "2026-09-26", pagat: true, anys: 4 },
      { parada: "Mel de Berga", responsable: "Teresa Camprubí", lloguer: 30, dia: "2026-09-19", pagat: true, anys: 6 },
      { parada: "Licors de la Cerdanya", responsable: "Bernat Prat", lloguer: 55, dia: "2026-11-07", pagat: false, anys: 3 },
      { parada: "Pa de pagès", responsable: "Quim Verdaguer", lloguer: 40, dia: "2026-10-03", pagat: true, anys: 12 },
    ] },
    { name: "vendes_fira", description: "Les vendes de les fires ja fetes: parada, producte, quilos venuts, euros ingressats i dia.", records: [
      { parada: "Mel de Berga", producte: "mel de farigola", quilos: 14, euros: 210, dia: "2026-09-19" },
      { parada: "Mel de Berga", producte: "mel de bosc", quilos: 9, euros: 144, dia: "2026-09-19" },
      { parada: "Sabons artesans", producte: "sabó d'oliva", quilos: 3, euros: 96, dia: "2026-09-26" },
      { parada: "Sabons artesans", producte: "sabó de llorer", quilos: 2, euros: 70, dia: "2026-09-26" },
      { parada: "Pa de pagès", producte: "pa de pagès gran", quilos: 85, euros: 340, dia: "2026-10-03" },
      { parada: "Pa de pagès", producte: "coca de forner", quilos: 12, euros: 96, dia: "2026-10-03" },
    ] } ] },
  { name: "Encàrrecs i pressupostos", queries: [
    { name: "encarrecs", description: "Els encàrrecs de cosit a mida: client, descripció, pressupost en euros, hores previstes, si l'ha acceptat i data límit d'entrega.", records: [
      { client: "Cooperativa La Fura", descripcio: "cortines de lli", pressupost: 420, hores: 18, acceptat: true, limit: "2026-10-20" },
      { client: "Ariadna Bosch", descripcio: "funda de coixí", pressupost: 60, hores: 3, acceptat: true, limit: "2026-10-09" },
      { client: "Hotel Montseny", descripcio: "davantals de cuina", pressupost: 380, hores: 16, acceptat: false, limit: "2026-10-30" },
      { client: "Marc Tarrés", descripcio: "bossa de pell", pressupost: 150, hores: 8, acceptat: true, limit: "2026-10-12" },
      { client: "Escola Bressol Els Pins", descripcio: "titelles de feltre", pressupost: 240, hores: 14, acceptat: false, limit: "2026-10-15" },
      { client: "Ariadna Bosch", descripcio: "mantell brodat", pressupost: 210, hores: 12, acceptat: true, limit: "2026-11-10" },
      { client: "Berta Llull", descripcio: "jaqueta de vellut", pressupost: 520, hores: 26, acceptat: false, limit: "2026-11-14" },
      { client: "Hotel Montseny", descripcio: "tovallons", pressupost: 180, hores: 7, acceptat: true, limit: "2026-10-05" },
      { client: "Marc Tarrés", descripcio: "cinturó", pressupost: 70, hores: 4, acceptat: false, limit: "2026-09-30" },
      { client: "Cooperativa La Fura", descripcio: "funda de sofà", pressupost: 300, hores: 15, acceptat: true, limit: "2026-10-07" },
    ] },
    { name: "bestretes_encarrecs", description: "Els diners que els clients han avançat: client, euros, dia i forma de pagament (efectiu, bizum o transferència).", records: [
      { client: "Ariadna Bosch", euros: 30, dia: "2026-09-20", metode: "efectiu" },
      { client: "Cooperativa La Fura", euros: 200, dia: "2026-09-28", metode: "transferència" },
      { client: "Marc Tarrés", euros: 75, dia: "2026-10-01", metode: "bizum" },
      { client: "Hotel Montseny", euros: 90, dia: "2026-10-03", metode: "transferència" },
      { client: "Cooperativa La Fura", euros: 100, dia: "2026-10-06", metode: "bizum" },
      { client: "Ariadna Bosch", euros: 100, dia: "2026-10-07", metode: "bizum" },
    ] } ] },
];

// helpers for week ranges
const WK = (f) => `${f} >= "2026-10-05" and ${f} <= "2026-10-11"`;
const NW = (f) => `${f} >= "2026-10-12" and ${f} <= "2026-10-18"`;
const OCT = (f) => `${f} >= "2026-10-01" and ${f} <= "2026-10-31"`;
const SEP = (f) => `${f} >= "2026-09-01" and ${f} <= "2026-09-30"`;
const LW = (f) => `${f} >= "2026-09-28" and ${f} <= "2026-10-04"`;
const L7 = (f) => `${f} >= "2026-10-01" and ${f} <= "2026-10-07"`;
const sum = (q, cond, fld) => `(([.${q}[] | select(${cond}) | .${fld}] | add) // 0)`;
const cnt = (q, cond) => `([.${q}[] | select(${cond})] | length)`;
const lst = (q, cond, fld) => `[.${q}[] | select(${cond}) | .${fld}]`;
const ul = (q, cond, fld) => `([.${q}[] | select(${cond}) | .${fld}] | unique)`;
const one = (q, cond) => `first(.${q}[] | select(${cond}))`;
const has = (f, w) => `(.${f} | ascii_downcase | contains("${w}"))`;
const eq = (f, w) => `(.${f} | ascii_downcase) == "${w}"`;

const ex = []; // [toolIndex, question, schemaSpec, queries, filter]
function add(t, q, spec, queries, filter) { ex.push({ t, question: q, schema: schema(spec), queries, filter }); }
const CT = "classes_taller", IT = "inscripcions_taller", EM = "estoc_materials", CP = "comandes_proveidor",
  CR = "cua_reparacions", HT = "hores_taller", PE = "prestecs_eines", CE = "cataleg_eines", PF = "parades_fira",
  VF = "vendes_fira", EN = "encarrecs", BE = "bestretes_encarrecs";

// ===== T0 tallers =====
add(0, "Quant val el taller de marqueteria?", "euros:n", [CT], `${one(CT, has("titol", "marqueteria"))} | {euros: .preu}`);
add(0, "Qui porta les tintes naturals?", "monitora:s", [CT], `${one(CT, has("titol", "tintes"))} | {monitora: .monitora}`);
add(0, "Quantes classes tenim al calendari?", "total:i", [CT], `{total: (.${CT} | length)}`);
add(0, "Quantes classes tenim aquesta setmana?", "total:i", [CT], `{total: ${cnt(CT, WK(".data"))}}`);
add(0, "Quant puja tot plegat el que costen les classes d'aquesta setmana?", "euros:n", [CT], `{euros: ${sum(CT, WK(".data"), "preu")}}`);
add(0, "Quants minuts de classe tindrem la setmana que ve?", "minuts:n", [CT], `{minuts: ${sum(CT, NW(".data"), "minuts")}}`);
add(0, "Quines classes ja no tenen lloc?", "classes:l", [CT], `{classes: ${ul(CT, ".plena", "titol")}}`);
add(0, "Quantes classes encara tenen lloc?", "total:i", [CT], `{total: ${cnt(CT, ".plena | not")}}`);
add(0, "Quina és la classe més llarga i quant dura?", "titol:s,minuts:n", [CT], `.${CT} | max_by(.minuts) | {titol: .titol, minuts: .minuts}`);
add(0, "Quina és la propera classe i qui la fa?", "titol:s,monitora:s", [CT], `[.${CT}[] | select(.data >= "${DATE}")] | min_by(.data) | {titol: .titol, monitora: .monitora}`);
add(0, "Quina va ser l'última classe d'abans d'avui i de quin dia?", "titol:s,dia:d", [CT], `[.${CT}[] | select(.data < "${DATE}")] | max_by(.data) | {titol: .titol, dia: .data}`);
add(0, "Quanta gent no ha pagat encara?", "total:i", [IT], `{total: ${cnt(IT, ".ha_pagat | not")}}`);
add(0, "Quants diners han entrat de les inscripcions?", "euros:n", [IT], `{euros: ((([.${IT}[] | .euros] | add)) // 0)}`);
add(0, "Qui encara no ha passat per caixa?", "persones:l", [IT], `{persones: ${ul(IT, ".ha_pagat | not", "persona")}}`);
add(0, "Quant ha pagat la Laia fins ara?", "euros:n", [IT], `{euros: ${sum(IT, has("persona", "laia"), "euros")}}`);
add(0, "A quines classes va la Marta?", "classes:l", [IT], `{classes: ${lst(IT, has("persona", "marta"), "classe")}}`);
add(0, "Quantes inscripcions porta en Pau?", "total:i", [IT], `{total: ${cnt(IT, has("persona", "pau"))}}`);
add(0, "Què fa la Sílvia?", "classes:l", [CT], `{classes: ${ul(CT, has("monitora", "sílvia"), "titol")}}`);
add(0, "Quin és el taller més barat i quant val?", "titol:s,euros:n", [CT], `.${CT} | min_by(.preu) | {titol: .titol, euros: .preu}`);
add(0, "Quant sumen les classes que queden aquest mes?", "euros:n", [CT], `{euros: ${sum(CT, `${OCT(".data")} and .data >= "${DATE}"`, "preu")}}`);
add(0, "Quantes classes ens queden aquest mes?", "total:i", [CT], `{total: ${cnt(CT, `${OCT(".data")} and .data >= "${DATE}"`)}}`);
add(0, "Quantes hores de classe vam fer el mes passat?", "hores:n", [CT], `{hores: (${sum(CT, SEP(".data"), "minuts")} / 60)}`);
add(0, "Hi ha alguna classe demà?", "hi_ha:b", [CT], `{hi_ha: any(.${CT}[]; .data == "2026-10-08")}`);
add(0, "Què tenim avui i amb qui?", "titol:s,monitora:s", [CT], `${one(CT, `.data == "${DATE}"`)} | {titol: .titol, monitora: .monitora}`);
add(0, "Quantes classes porta la Núria i quant sumen en euros?", "total:i,euros:n", [CT], `{total: ${cnt(CT, has("monitora", "núria"))}, euros: ${sum(CT, has("monitora", "núria"), "preu")}}`);
add(0, "Quins tallers de la Sílvia encara no estan plens?", "tallers:l", [CT], `{tallers: ${ul(CT, `${has("monitora", "sílvia")} and (.plena | not)`, "titol")}}`);
add(0, "Quantes classes hi ha aquesta setmana i quants metres de cotó orgànic ens queden?", "classes:i,metres:n", [CT, EM], `{classes: ${cnt(CT, WK(".data"))}, metres: (${one(EM, has("nom", "cotó orgànic"))} | .metres)}`);
add(0, "Quants minuts sumen les classes que no estan plenes?", "minuts:n", [CT], `{minuts: ${sum(CT, ".plena | not", "minuts")}}`);
add(0, "Quants alumnes hi ha de mitjana a cada classe?", "mitjana:n", [], null);
add(0, "Quin és el telèfon de la Núria?", "telefon:s", [], null);

// ===== T1 estoc =====
add(1, "Quants metres de lli blanc ens queden?", "metres:n", [EM], `${one(EM, has("nom", "lli blanc"))} | {metres: .metres}`);
add(1, "A quant va el metre de la seda?", "euros:n", [EM], `${one(EM, has("nom", "seda"))} | {euros: .preu_metre}`);
add(1, "Quantes teles tenim?", "total:i", [EM], `{total: ${cnt(EM, `.categoria == "tela"`)}}`);
add(1, "Quants metres de tela hi ha en total?", "metres:n", [EM], `{metres: ${sum(EM, `.categoria == "tela"`, "metres")}}`);
add(1, "Quants metres de fil tenim entre tots?", "metres:n", [EM], `{metres: ${sum(EM, `.categoria == "fil"`, "metres")}}`);
add(1, "Què s'està acabant?", "materials:l", [EM], `{materials: ${lst(EM, ".queda_poc", "nom")}}`);
add(1, "Quants materials no van justos?", "total:i", [EM], `{total: ${cnt(EM, ".queda_poc | not")}}`);
add(1, "Quines teles tenim de sobres?", "teles:l", [EM], `{teles: ${lst(EM, `.categoria == "tela" and (.queda_poc | not)`, "nom")}}`);
add(1, "Quin és el material més car i a quant va el metre?", "nom:s,euros:n", [EM], `.${EM} | max_by(.preu_metre) | {nom: .nom, euros: .preu_metre}`);
add(1, "Quin és el més barat de comprar per metre?", "nom:s,euros:n", [EM], `.${EM} | min_by(.preu_metre) | {nom: .nom, euros: .preu_metre}`);
add(1, "Què vam comprar l'última vegada i quin dia?", "nom:s,dia:d", [EM], `[.${EM}[] | select(.ultima_compra <= "${DATE}")] | max_by(.ultima_compra) | {nom: .nom, dia: .ultima_compra}`);
add(1, "Quin material fa més temps que no comprem?", "nom:s,dia:d", [EM], `.${EM} | min_by(.ultima_compra) | {nom: .nom, dia: .ultima_compra}`);
add(1, "Quants materials hem comprat aquesta setmana?", "total:i", [EM], `{total: ${cnt(EM, WK(".ultima_compra"))}}`);
add(1, "Quant val tot el que encara no ha arribat?", "euros:n", [CP], `{euros: ${sum(CP, ".rebuda | not", "euros")}}`);
add(1, "Quantes comandes falten per arribar?", "total:i", [CP], `{total: ${cnt(CP, ".rebuda | not")}}`);
add(1, "Quan arriba el proper paquet i de qui?", "dia:d,proveidor:s", [CP], `[.${CP}[] | select((.rebuda | not) and .arribada >= "${DATE}")] | min_by(.arribada) | {dia: .arribada, proveidor: .proveidor}`);
add(1, "Quants diners hem gastat amb Teixits Rius?", "euros:n", [CP], `{euros: ${sum(CP, eq("proveidor", "teixits rius"), "euros")}}`);
add(1, "Quantes comandes de Teixits Rius no han arribat?", "total:i", [CP], `{total: ${cnt(CP, `${eq("proveidor", "teixits rius")} and (.rebuda | not)`)}}`);
add(1, "Què ens porta la Merceria Pons?", "materials:l", [CP], `{materials: ${lst(CP, eq("proveidor", "merceria pons"), "material")}}`);
add(1, "Quant ens arribarà la setmana que ve?", "euros:n", [CP], `{euros: ${sum(CP, NW(".arribada"), "euros")}}`);
add(1, "Quantes comandes arriben la setmana que ve?", "total:i", [CP], `{total: ${cnt(CP, NW(".arribada"))}}`);
add(1, "Quant han costat les comandes que ja hem rebut aquest mes?", "euros:n", [CP], `{euros: ${sum(CP, `.rebuda and ${OCT(".arribada")}`, "euros")}}`);
add(1, "Quantes comandes van arribar el mes passat?", "total:i", [CP], `{total: ${cnt(CP, SEP(".arribada"))}}`);
add(1, "Quant vam gastar en comandes el mes passat?", "euros:n", [CP], `{euros: ${sum(CP, SEP(".arribada"), "euros")}}`);
add(1, "Qui ens ha de portar la pana?", "proveidor:s", [CP], `${one(CP, has("material", "pana"))} | {proveidor: .proveidor}`);
add(1, "Quina és la comanda més cara i qui la fa?", "proveidor:s,euros:n", [CP], `.${CP} | max_by(.euros) | {proveidor: .proveidor, euros: .euros}`);
add(1, "Quants materials tenim i quants van justos?", "total:i,pocs:i", [EM], `{total: (.${EM} | length), pocs: ${cnt(EM, ".queda_poc")}}`);
add(1, "Quants metres de cotó estampat queden i quantes peces estan en curs a la botiga d'arregls?", "metres:n,peces:i", [EM, CR], `{metres: (${one(EM, has("nom", "cotó estampat"))} | .metres), peces: ${cnt(CR, `.estat == "en curs"`)}}`);
add(1, "De quin color és la llana merina?", "color:s", [], null);
add(1, "Quin és el telèfon de Teixits Rius?", "telefon:s", [], null);

// ===== T2 reparacions =====
add(2, "Per quan és la jaqueta de pell?", "dia:d", [CR], `${one(CR, has("peca", "jaqueta"))} | {dia: .entrega}`);
add(2, "De qui és el vestit de núvia?", "client:s", [CR], `${one(CR, has("peca", "vestit"))} | {client: .client}`);
add(2, "Què em queda per fer?", "peces:l", [CR], `{peces: ${lst(CR, `.estat != "llesta"`, "peca")}}`);
add(2, "Quantes peces hi ha a la cua?", "total:i", [CR], `{total: (.${CR} | length)}`);
add(2, "Quantes peces són urgents?", "total:i", [CR], `{total: ${cnt(CR, ".urgent")}}`);
add(2, "Quant sumen els urgents?", "euros:n", [CR], `{euros: ${sum(CR, ".urgent", "euros")}}`);
add(2, "Quantes peces no corren pressa?", "total:i", [CR], `{total: ${cnt(CR, ".urgent | not")}}`);
add(2, "Quants diners hi ha en peces que ja estan llestes?", "euros:n", [CR], `{euros: ${sum(CR, `.estat == "llesta"`, "euros")}}`);
add(2, "Quant ens queda per cobrar del que encara no hem acabat?", "euros:n", [CR], `{euros: ${sum(CR, `.estat != "llesta"`, "euros")}}`);
add(2, "Quantes peces ja puc donar?", "total:i", [CR], `{total: ${cnt(CR, `.estat == "llesta"`)}}`);
add(2, "Què ha deixat la Mercè?", "peces:l", [CR], `{peces: ${lst(CR, has("client", "mercè"), "peca")}}`);
add(2, "Quantes coses ha portat l'Anna?", "total:i", [CR], `{total: ${cnt(CR, has("client", "anna"))}}`);
add(2, "Quant ha de pagar en Joan en total?", "euros:n", [CR], `{euros: ${sum(CR, has("client", "joan"), "euros")}}`);
add(2, "Quina és la reparació més cara i de qui és?", "client:s,euros:n", [CR], `.${CR} | max_by(.euros) | {client: .client, euros: .euros}`);
add(2, "Quina és la peça més barata d'arreglar i quant val?", "peca:s,euros:n", [CR], `.${CR} | min_by(.euros) | {peca: .peca, euros: .euros}`);
add(2, "Quina és la propera entrega i quin dia toca?", "peca:s,dia:d", [CR], `[.${CR}[] | select(.entrega >= "${DATE}")] | min_by(.entrega) | {peca: .peca, dia: .entrega}`);
add(2, "Quina entrega queda més lluny?", "peca:s,dia:d", [CR], `.${CR} | max_by(.entrega) | {peca: .peca, dia: .entrega}`);
add(2, "Quina va ser l'última cosa que havíem de lliurar fins avui?", "peca:s,dia:d", [CR], `[.${CR}[] | select(.entrega <= "${DATE}")] | max_by(.entrega) | {peca: .peca, dia: .entrega}`);
add(2, "Quantes entregues tenim aquesta setmana?", "total:i", [CR], `{total: ${cnt(CR, WK(".entrega"))}}`);
add(2, "Quant sumen les peces que s'han d'entregar la setmana que ve?", "euros:n", [CR], `{euros: ${sum(CR, NW(".entrega"), "euros")}}`);
add(2, "Quantes peces toquen aquest mes?", "total:i", [CR], `{total: ${cnt(CR, OCT(".entrega"))}}`);
add(2, "Quantes peces es van entregar el mes passat?", "total:i", [CR], `{total: ${cnt(CR, SEP(".entrega"))}}`);
add(2, "Quantes hores hi ha dedicat la Rosa?", "hores:n", [HT], `{hores: ${sum(HT, has("qui", "rosa"), "hores")}}`);
add(2, "Quantes hores portem en el vestit de núvia?", "hores:n", [HT], `{hores: ${sum(HT, has("peca", "vestit de núvia"), "hores")}}`);
add(2, "Quantes hores hem treballat els últims 7 dies?", "hores:n", [HT], `{hores: ${sum(HT, L7(".dia"), "hores")}}`);
add(2, "Quantes hores es van treballar ahir?", "hores:n", [HT], `{hores: ${sum(HT, `.dia == "2026-10-06"`, "hores")}}`);
add(2, "Qui ha fet la sessió més llarga i de quantes hores?", "qui:s,hores:n", [HT], `.${HT} | max_by(.hores) | {qui: .qui, hores: .hores}`);
add(2, "Quantes peces hi ha en curs i quantes esperen torn?", "en_curs:i,pendents:i", [CR], `{en_curs: ${cnt(CR, `.estat == "en curs"`)}, pendents: ${cnt(CR, `.estat == "pendent"`)}}`);
add(2, "Quant ha de pagar l'Anna i qui té ara el trepant?", "euros:n,qui:s", [CR, PE], `{euros: ${sum(CR, has("client", "anna"), "euros")}, qui: (${one(PE, `${has("eina", "trepant")} and (.tornada | not)`)} | .qui_la_te)}`);
add(2, "De quin color és la jaqueta de pell?", "color:s", [], null);

// ===== T3 eines =====
add(3, "Qui té la lijadora?", "qui:s", [PE], `${one(PE, `${has("eina", "lijadora")} and (.tornada | not)`)} | {qui: .qui_la_te}`);
add(3, "Quan s'ha de tornar la serra de calar?", "dia:d", [PE], `${one(PE, `${has("eina", "serra de calar")} and (.tornada | not)`)} | {dia: .retorn}`);
add(3, "Quantes eines estan fora?", "total:i", [PE], `{total: ${cnt(PE, ".tornada | not")}}`);
add(3, "Quantes eines ja han tornat?", "total:i", [PE], `{total: ${cnt(PE, ".tornada")}}`);
add(3, "Quanta fiança tenim en joc?", "euros:n", [PE], `{euros: ${sum(PE, ".tornada | not", "fianca")}}`);
add(3, "Quants diners hem tornat de fiança?", "euros:n", [PE], `{euros: ${sum(PE, ".tornada", "fianca")}}`);
add(3, "Quant hem cobrat de fiances en total?", "euros:n", [PE], `{euros: ((([.${PE}[] | .fianca] | add)) // 0)}`);
add(3, "Què té en Ramon sense tornar?", "eines:l", [PE], `{eines: ${lst(PE, `${has("qui_la_te", "ramon")} and (.tornada | not)`, "eina")}}`);
add(3, "Quantes eines té l'Eva sense tornar?", "total:i", [PE], `{total: ${cnt(PE, `${has("qui_la_te", "eva")} and (.tornada | not)`)}}`);
add(3, "Qui encara té alguna cosa nostra?", "persones:l", [PE], `{persones: ${ul(PE, ".tornada | not", "qui_la_te")}}`);
add(3, "Què porta retard?", "eines:l", [PE], `{eines: ${lst(PE, `(.tornada | not) and .retorn < "${DATE}"`, "eina")}}`);
add(3, "Quants préstecs han sortit aquesta setmana?", "total:i", [PE], `{total: ${cnt(PE, WK(".sortida"))}}`);
add(3, "Quanta fiança hem cobrat aquesta setmana?", "euros:n", [PE], `{euros: ${sum(PE, WK(".sortida"), "fianca")}}`);
add(3, "Quants préstecs vam fer el mes passat?", "total:i", [PE], `{total: ${cnt(PE, SEP(".sortida"))}}`);
add(3, "Quantes eines hem de recuperar la setmana que ve?", "total:i", [PE], `{total: ${cnt(PE, `${NW(".retorn")} and (.tornada | not)`)}}`);
add(3, "Quina és la fiança més alta i de quina eina?", "eina:s,euros:n", [PE], `.${PE} | max_by(.fianca) | {eina: .eina, euros: .fianca}`);
add(3, "Quina és l'eina més antiga i de quin any és?", "eina:s,any:i", [CE], `.${CE} | min_by(.any_compra) | {eina: .eina, any: .any_compra}`);
add(3, "Quina és la que val més i de quin any és?", "eina:s,any:i", [CE], `.${CE} | max_by(.valor) | {eina: .eina, any: .any_compra}`);
add(3, "Quina és l'elèctrica més barata i quant val?", "eina:s,euros:n", [CE], `[.${CE}[] | select(.categoria == "elèctrica")] | min_by(.valor) | {eina: .eina, euros: .valor}`);
add(3, "Quant val tot el que tenim de manual?", "euros:n", [CE], `{euros: ${sum(CE, `.categoria == "manual"`, "valor")}}`);
add(3, "Quantes eines són elèctriques?", "total:i", [CE], `{total: ${cnt(CE, `.categoria == "elèctrica"`)}}`);
add(3, "Quines eines hem comprat després del 2020?", "eines:l", [CE], `{eines: ${lst(CE, ".any_compra > 2020", "eina")}}`);
add(3, "Quin és l'últim préstec que s'ha fet i qui se l'ha endut?", "eina:s,qui:s", [PE], `[.${PE}[] | select(.sortida <= "${DATE}")] | max_by(.sortida) | {eina: .eina, qui: .qui_la_te}`);
add(3, "Qui fa més temps que té una eina sense tornar-la i quina?", "qui:s,eina:s", [PE], `[.${PE}[] | select(.tornada | not)] | min_by(.sortida) | {qui: .qui_la_te, eina: .eina}`);
add(3, "Quantes vegades hem deixat el trepant?", "total:i", [PE], `{total: ${cnt(PE, has("eina", "trepant"))}}`);
add(3, "Quant de fiança es dóna per la hidronetejadora?", "euros:n", [PE], `${one(PE, has("eina", "hidronetejadora"))} | {euros: .fianca}`);
add(3, "Quantes eines no han tornat i quanta fiança sumen?", "total:i,euros:n", [PE], `{total: ${cnt(PE, ".tornada | not")}, euros: ${sum(PE, ".tornada | not", "fianca")}}`);
add(3, "Quan arriba la propera comanda de materials i qui té la serra de calar?", "dia:d,qui:s", [CP, PE], `{dia: ([.${CP}[] | select((.rebuda | not) and .arribada >= "${DATE}")] | min_by(.arribada) | .arribada), qui: (${one(PE, `${has("eina", "serra de calar")} and (.tornada | not)`)} | .qui_la_te)}`);
add(3, "Quant costa llogar el trepant un dia?", "euros:n", [], null);
add(3, "De quina marca és el soldador?", "marca:s", [], null);

// ===== T4 fira =====
add(4, "Qui porta la parada de formatges?", "responsable:s", [PF], `${one(PF, has("parada", "formatges"))} | {responsable: .responsable}`);
add(4, "Quant val la parada dels licors?", "euros:n", [PF], `${one(PF, has("parada", "licors"))} | {euros: .lloguer}`);
add(4, "Quantes parades tenim apuntades?", "total:i", [PF], `{total: (.${PF} | length)}`);
add(4, "Quantes parades no han pagat?", "total:i", [PF], `{total: ${cnt(PF, ".pagat | not")}}`);
add(4, "Quant ens deuen en total?", "euros:n", [PF], `{euros: ${sum(PF, ".pagat | not", "lloguer")}}`);
add(4, "Quant hem cobrat de lloguers?", "euros:n", [PF], `{euros: ${sum(PF, ".pagat", "lloguer")}}`);
add(4, "Qui encara no ha pagat?", "persones:l", [PF], `{persones: ${ul(PF, ".pagat | not", "responsable")}}`);
add(4, "Quantes parades hi ha aquesta setmana?", "total:i", [PF], `{total: ${cnt(PF, WK(".dia"))}}`);
add(4, "Quants diners entraran de lloguers la setmana que ve?", "euros:n", [PF], `{euros: ${sum(PF, NW(".dia"), "lloguer")}}`);
add(4, "Quantes parades hi haurà encara aquest mes?", "total:i", [PF], `{total: ${cnt(PF, `${OCT(".dia")} and .dia >= "${DATE}"`)}}`);
add(4, "Quant van pujar els lloguers del mes passat?", "euros:n", [PF], `{euros: ${sum(PF, SEP(".dia"), "lloguer")}}`);
add(4, "Quantes parades hi va haver els últims 7 dies?", "total:i", [PF], `{total: ${cnt(PF, L7(".dia"))}}`);
add(4, "Quin és el proper dia de fira?", "dia:d", [PF], `{dia: ([.${PF}[] | select(.dia >= "${DATE}")] | min_by(.dia) | .dia)}`);
add(4, "Quina parada queda més lluny al calendari i quin dia?", "parada:s,dia:d", [PF], `.${PF} | max_by(.dia) | {parada: .parada, dia: .dia}`);
add(4, "Quina va ser l'última parada que es va muntar?", "parada:s,dia:d", [PF], `[.${PF}[] | select(.dia <= "${DATE}")] | max_by(.dia) | {parada: .parada, dia: .dia}`);
add(4, "Qui paga el lloguer més alt i quant?", "responsable:s,euros:n", [PF], `.${PF} | max_by(.lloguer) | {responsable: .responsable, euros: .lloguer}`);
add(4, "Quina parada surt més barata?", "parada:s,euros:n", [PF], `.${PF} | min_by(.lloguer) | {parada: .parada, euros: .lloguer}`);
add(4, "Quant fa que en Quim hi és?", "anys:n", [PF], `${one(PF, has("responsable", "quim"))} | {anys: .anys}`);
add(4, "Qui fa més anys que ve a la fira i quants?", "responsable:s,anys:n", [PF], `.${PF} | max_by(.anys) | {responsable: .responsable, anys: .anys}`);
add(4, "Qui hi és de més nou?", "responsable:s,anys:n", [PF], `.${PF} | min_by(.anys) | {responsable: .responsable, anys: .anys}`);
add(4, "Quants quilos de mel hem tret?", "quilos:n", [VF], `{quilos: ${sum(VF, has("producte", "mel"), "quilos")}}`);
add(4, "Quant vam fer amb el pa?", "euros:n", [VF], `{euros: ${sum(VF, has("parada", "pa de"), "euros")}}`);
add(4, "Quant hem facturat tot plegat a les fires?", "euros:n", [VF], `{euros: ((([.${VF}[] | .euros] | add)) // 0)}`);
add(4, "Quin producte ha sortit en més quilos?", "producte:s,quilos:n", [VF], `.${VF} | max_by(.quilos) | {producte: .producte, quilos: .quilos}`);
add(4, "Què ha deixat menys diners i quant?", "producte:s,euros:n", [VF], `.${VF} | min_by(.euros) | {producte: .producte, euros: .euros}`);
add(4, "Quants quilos vam vendre la setmana passada?", "quilos:n", [VF], `{quilos: ${sum(VF, LW(".dia"), "quilos")}}`);
add(4, "Quants diners vam fer el mes passat?", "euros:n", [VF], `{euros: ${sum(VF, SEP(".dia"), "euros")}}`);
add(4, "Quants quilos de pa vam vendre i quants diners en vam treure?", "quilos:n,euros:n", [VF], `{quilos: ${sum(VF, has("parada", "pa de"), "quilos")}, euros: ${sum(VF, has("parada", "pa de"), "euros")}}`);
add(4, "Quants metres de llana merina queden i quant falta per cobrar de parades?", "metres:n,euros:n", [EM, PF], `{metres: (${one(EM, has("nom", "llana merina"))} | .metres), euros: ${sum(PF, ".pagat | not", "lloguer")}}`);
add(4, "Quanta gent va passar per la fira?", "persones:i", [], null);

// ===== T5 encarrecs =====
add(5, "Quant val la bossa de pell?", "euros:n", [EN], `${one(EN, has("descripcio", "bossa"))} | {euros: .pressupost}`);
add(5, "Per quan vol la funda de coixí l'Ariadna?", "dia:d", [EN], `${one(EN, has("descripcio", "coixí"))} | {dia: .limit}`);
add(5, "Quants encàrrecs tenim?", "total:i", [EN], `{total: (.${EN} | length)}`);
add(5, "Quants pressupostos encara no han dit que sí?", "total:i", [EN], `{total: ${cnt(EN, ".acceptat | not")}}`);
add(5, "Quant sumen els pressupostos que no s'han acceptat?", "euros:n", [EN], `{euros: ${sum(EN, ".acceptat | not", "pressupost")}}`);
add(5, "Quants diners ens entraran dels encàrrecs que sí han dit que sí?", "euros:n", [EN], `{euros: ${sum(EN, ".acceptat", "pressupost")}}`);
add(5, "Quantes hores tenim compromeses?", "hores:n", [EN], `{hores: ${sum(EN, ".acceptat", "hores")}}`);
add(5, "Quantes hores portarien els que encara no s'han decidit?", "hores:n", [EN], `{hores: ${sum(EN, ".acceptat | not", "hores")}}`);
add(5, "Quants encàrrecs té l'Ariadna?", "total:i", [EN], `{total: ${cnt(EN, has("client", "ariadna"))}}`);
add(5, "Quant puja tot el que ha demanat en Marc?", "euros:n", [EN], `{euros: ${sum(EN, has("client", "marc"), "pressupost")}}`);
add(5, "Qui no ha acceptat encara?", "clients:l", [EN], `{clients: ${ul(EN, ".acceptat | not", "client")}}`);
add(5, "Quin és l'encàrrec més car i de qui?", "client:s,euros:n", [EN], `.${EN} | max_by(.pressupost) | {client: .client, euros: .pressupost}`);
add(5, "Quin és el més petit i quant val?", "descripcio:s,euros:n", [EN], `.${EN} | min_by(.pressupost) | {descripcio: .descripcio, euros: .pressupost}`);
add(5, "Quin encàrrec ens portarà més hores?", "descripcio:s,hores:n", [EN], `.${EN} | max_by(.hores) | {descripcio: .descripcio, hores: .hores}`);
add(5, "Quin és el proper termini?", "descripcio:s,dia:d", [EN], `[.${EN}[] | select(.limit >= "${DATE}")] | min_by(.limit) | {descripcio: .descripcio, dia: .limit}`);
add(5, "Quin termini queda més lluny?", "client:s,dia:d", [EN], `.${EN} | max_by(.limit) | {client: .client, dia: .limit}`);
add(5, "Quin va ser l'últim termini que ja ha passat?", "descripcio:s,dia:d", [EN], `[.${EN}[] | select(.limit < "${DATE}")] | max_by(.limit) | {descripcio: .descripcio, dia: .limit}`);
add(5, "Quants encàrrecs hem d'entregar aquesta setmana?", "total:i", [EN], `{total: ${cnt(EN, WK(".limit"))}}`);
add(5, "Quant sumen els encàrrecs de la setmana que ve?", "euros:n", [EN], `{euros: ${sum(EN, NW(".limit"), "pressupost")}}`);
add(5, "Quants encàrrecs venen aquest mes?", "total:i", [EN], `{total: ${cnt(EN, OCT(".limit"))}}`);
add(5, "Quants diners hi ha en pressupostos sense acceptar que venen aquest mes?", "euros:n", [EN], `{euros: ${sum(EN, `${OCT(".limit")} and (.acceptat | not)`, "pressupost")}}`);
add(5, "Quants encàrrecs vencien el mes passat?", "total:i", [EN], `{total: ${cnt(EN, SEP(".limit"))}}`);
add(5, "Quants diners han avançat els clients?", "euros:n", [BE], `{euros: ((([.${BE}[] | .euros] | add)) // 0)}`);
add(5, "Quant ha avançat la Cooperativa La Fura?", "euros:n", [BE], `{euros: ${sum(BE, has("client", "la fura"), "euros")}}`);
add(5, "Quants diners ens han fet arribar per bizum?", "euros:n", [BE], `{euros: ${sum(BE, `.metode == "bizum"`, "euros")}}`);
add(5, "Quant ens van avançar la setmana passada?", "euros:n", [BE], `{euros: ${sum(BE, LW(".dia"), "euros")}}`);
add(5, "Quin va ser l'últim avançament i de qui?", "client:s,euros:n", [BE], `[.${BE}[] | select(.dia <= "${DATE}")] | max_by(.dia) | {client: .client, euros: .euros}`);
add(5, "Quants encàrrecs tenim i quantes hores sumen?", "total:i,hores:n", [EN], `{total: (.${EN} | length), hores: ((([.${EN}[] | .hores] | add)) // 0)}`);
add(5, "Quant han avançat els clients i quantes parades no han pagat el lloguer?", "euros:n,parades:i", [BE, PF], `{euros: ((([.${BE}[] | .euros] | add)) // 0), parades: ${cnt(PF, ".pagat | not")}}`);
add(5, "Quant cobrem per hora?", "euros:n", [], null);

// ---------- build ----------
const counts = {}; ex.forEach((e) => (counts[e.t] = (counts[e.t] || 0) + 1));
console.error("per tool", JSON.stringify(counts));

const data = {};
tools.forEach((t) => t.queries.forEach((q) => (data[q.name] = q.records)));

let dropped = 0; const kept = []; const report = [];
for (const e of ex) {
  if (e.filter === null) { kept.push(e); report.push(`NULL  ${e.question}`); continue; }
  const input = {}; e.queries.forEach((n) => (input[n] = data[n]));
  const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
  const out = r.stdout.trim();
  let ok = r.status === 0 && out;
  if (ok) {
    let o; try { o = JSON.parse(out); } catch { ok = false; }
    if (ok) {
      const keys = Object.keys(e.schema.properties).sort().join();
      ok = o && typeof o === "object" && Object.keys(o).sort().join() === keys && Object.values(o).every((v) => v !== null);
    }
  }
  if (!ok) { dropped++; report.push(`DROP  ${e.question} :: ${r.stderr.trim()} :: ${out}`); continue; }
  kept.push(e); report.push(`${e.t} ${e.question}  =>  ${out}`);
}
fs.writeFileSync(__dirname + "/t45_report.txt", report.join("\n") + "\n");
const examples = kept.map(({ question, schema, queries, filter }) => ({ question, schema, queries, filter }));
fs.writeFileSync(__dirname + "/t45.json", JSON.stringify({ date: DATE, tools, examples }, null, 1));
console.log(`done ${kept.length} dropped ${dropped}`);
