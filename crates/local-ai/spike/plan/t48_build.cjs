const fs = require('fs');
const { spawnSync } = require('child_process');
const R = (f, [a, b]) => `select(.${f} >= "${a}" and .${f} <= "${b}")`;
const TW = ["2027-04-19", "2027-04-25"], NW = ["2027-04-26", "2027-05-02"], LW = ["2027-04-12", "2027-04-18"],
  MO = ["2027-04-01", "2027-04-30"], LM = ["2027-03-01", "2027-03-31"], L7 = ["2027-04-14", "2027-04-21"];
const D = (t, c, k) => `{${t}: ((${k}) // 0)}`;

const data = {};
const tools = [];
function tool(name, queries) { tools.push({ name, queries }); for (const q of queries) data[q.name] = q.records; }

tool("Sopars del club", [
  { name: "sopars", description: "Els sopars del club amb la data, qui els fa, el tema, quants comensals hi ha, el cost en euros i si són sense carn.",
    records: [
      { data: "2027-03-18", amfitrio: "Núria", tema: "Cuina del Marroc", comensals: 8, euros: 96, sense_carn: false },
      { data: "2027-03-25", amfitrio: "Pau", tema: "Calçotada tardana", comensals: 12, euros: 140, sense_carn: false },
      { data: "2027-04-01", amfitrio: "Mercè", tema: "Verdures de temporada", comensals: 7, euros: 63, sense_carn: true },
      { data: "2027-04-08", amfitrio: "Joan", tema: "Arròs de muntanya", comensals: 9, euros: 108, sense_carn: false },
      { data: "2027-04-15", amfitrio: "Sílvia", tema: "Cuina índia", comensals: 10, euros: 85, sense_carn: true },
      { data: "2027-04-20", amfitrio: "Pau", tema: "Tapes de bar", comensals: 6, euros: 72, sense_carn: false },
      { data: "2027-04-23", amfitrio: "Núria", tema: "Peix al forn", comensals: 8, euros: 120, sense_carn: false },
      { data: "2027-04-30", amfitrio: "Marta", tema: "Sopar japonès", comensals: 10, euros: 150, sense_carn: false },
      { data: "2027-05-07", amfitrio: "Joan", tema: "Pizzes a la brasa", comensals: 12, euros: 110, sense_carn: false },
      { data: "2027-05-14", amfitrio: "Mercè", tema: "Menú vegà", comensals: 8, euros: 70, sense_carn: true }] },
  { name: "plats_sopar", description: "Els plats de cada sopar amb la data del sopar, el nom del plat, si és entrant, principal o postres, qui el cuina, els minuts que costa i el cost en euros.",
    records: [
      { data: "2027-04-01", nom: "Escalivada", tipus: "entrant", cuiner: "Mercè", minuts: 40, euros: 10 },
      { data: "2027-04-08", nom: "Arròs de muntanya", tipus: "principal", cuiner: "Joan", minuts: 75, euros: 28 },
      { data: "2027-04-15", nom: "Dal de llenties", tipus: "principal", cuiner: "Sílvia", minuts: 50, euros: 12 },
      { data: "2027-04-15", nom: "Samoses", tipus: "entrant", cuiner: "Sílvia", minuts: 60, euros: 15 },
      { data: "2027-04-20", nom: "Croquetes", tipus: "entrant", cuiner: "Pau", minuts: 90, euros: 18 },
      { data: "2027-04-20", nom: "Patates braves", tipus: "entrant", cuiner: "Pau", minuts: 30, euros: 8 },
      { data: "2027-04-23", nom: "Lluç al forn", tipus: "principal", cuiner: "Núria", minuts: 45, euros: 40 },
      { data: "2027-04-23", nom: "Crema catalana", tipus: "postres", cuiner: "Núria", minuts: 35, euros: 9 },
      { data: "2027-04-30", nom: "Sushi variat", tipus: "principal", cuiner: "Marta", minuts: 120, euros: 55 },
      { data: "2027-05-14", nom: "Pastís de xocolata vegà", tipus: "postres", cuiner: "Mercè", minuts: 80, euros: 14 }] }]);

tool("Convidats i dietes", [
  { name: "convidats", description: "Els convidats als sopars amb el nom, la dieta, el dia del sopar, si han pagat, quants acompanyants porten i la quota en euros.",
    records: [
      { nom: "Josep Lluís", dieta: "cap", sopar: "2027-04-15", ha_pagat: true, acompanyants: 2, quota_euros: 10 },
      { nom: "Montserrat", dieta: "vegetarià", sopar: "2027-04-20", ha_pagat: true, acompanyants: 1, quota_euros: 12 },
      { nom: "Sílvia", dieta: "cap", sopar: "2027-04-20", ha_pagat: true, acompanyants: 0, quota_euros: 12 },
      { nom: "Laia", dieta: "vegetarià", sopar: "2027-04-23", ha_pagat: true, acompanyants: 1, quota_euros: 15 },
      { nom: "Oriol", dieta: "celíac", sopar: "2027-04-23", ha_pagat: false, acompanyants: 0, quota_euros: 15 },
      { nom: "Mireia", dieta: "sense lactosa", sopar: "2027-04-23", ha_pagat: true, acompanyants: 2, quota_euros: 15 },
      { nom: "Jordi", dieta: "cap", sopar: "2027-04-30", ha_pagat: false, acompanyants: 1, quota_euros: 18 },
      { nom: "Anna", dieta: "vegà", sopar: "2027-04-30", ha_pagat: true, acompanyants: 0, quota_euros: 18 },
      { nom: "Biel", dieta: "cap", sopar: "2027-04-30", ha_pagat: false, acompanyants: 3, quota_euros: 20 },
      { nom: "Júlia", dieta: "celíac", sopar: "2027-05-07", ha_pagat: true, acompanyants: 1, quota_euros: 14 },
      { nom: "Roger", dieta: "al·lèrgic als fruits secs", sopar: "2027-05-07", ha_pagat: false, acompanyants: 0, quota_euros: 14 }] }]);

tool("Compres d'ingredients", [
  { name: "compres", description: "Les compres d'ingredients amb la data, l'ingredient, la botiga, els euros que ha costat, els quilos i qui l'ha comprat.",
    records: [
      { data: "2027-03-24", ingredient: "Calçots", botiga: "Mercat de la Llibertat", euros: 22.5, quilos: 6, qui: "Pau" },
      { data: "2027-03-25", ingredient: "Salsa romesco", botiga: "Ca la Rosa", euros: 9, quilos: 1.5, qui: "Pau" },
      { data: "2027-04-02", ingredient: "Carbassa", botiga: "Bonpreu", euros: 7.8, quilos: 4, qui: "Mercè" },
      { data: "2027-04-09", ingredient: "Arròs bomba", botiga: "Ca la Rosa", euros: 12, quilos: 3, qui: "Joan" },
      { data: "2027-04-09", ingredient: "Bolets", botiga: "Mercat de la Llibertat", euros: 25, quilos: 2, qui: "Joan" },
      { data: "2027-04-14", ingredient: "Llenties", botiga: "Bonpreu", euros: 6.4, quilos: 2, qui: "Sílvia" },
      { data: "2027-04-16", ingredient: "Espècies", botiga: "Ca la Rosa", euros: 18, quilos: 0.5, qui: "Sílvia" },
      { data: "2027-04-19", ingredient: "Patates", botiga: "Bonpreu", euros: 5.2, quilos: 5, qui: "Pau" },
      { data: "2027-04-20", ingredient: "Gambes", botiga: "Peixateria Garriga", euros: 34, quilos: 2, qui: "Núria" },
      { data: "2027-04-21", ingredient: "Lluç", botiga: "Peixateria Garriga", euros: 48, quilos: 3.5, qui: "Núria" }] },
  { name: "bestretes", description: "Els diners que algú ha avançat per les compres, amb qui els ha avançat, els euros, el dia i si ja se li han tornat.",
    records: [
      { qui: "Pau", euros: 31.5, data: "2027-03-24", retornat: true },
      { qui: "Mercè", euros: 7.8, data: "2027-04-02", retornat: true },
      { qui: "Joan", euros: 37, data: "2027-04-09", retornat: false },
      { qui: "Sílvia", euros: 24.4, data: "2027-04-16", retornat: false },
      { qui: "Pau", euros: 5.2, data: "2027-04-19", retornat: false },
      { qui: "Núria", euros: 34, data: "2027-04-20", retornat: false },
      { qui: "Núria", euros: 48, data: "2027-04-21", retornat: false }] }]);

tool("Celler de vins", [
  { name: "celler", description: "Els vins del celler amb el nom, el tipus (negre, blanc, rosat o escumós), l'any, el preu en euros, les ampolles que en queden i el dia que es va comprar.",
    records: [
      { nom: "Priorat Clos Petit", tipus: "negre", any: 2019, preu: 24, unitats: 6, data_compra: "2027-03-15" },
      { nom: "Penedès Brut Nature", tipus: "escumós", any: 2021, preu: 11, unitats: 14, data_compra: "2027-03-22" },
      { nom: "Empordà Blanc de Garnatxa", tipus: "blanc", any: 2023, preu: 9.5, unitats: 8, data_compra: "2027-03-30" },
      { nom: "Montsant Vinyes Velles", tipus: "negre", any: 2018, preu: 18, unitats: 4, data_compra: "2027-04-03" },
      { nom: "Priorat Gran Reserva", tipus: "negre", any: 2015, preu: 45, unitats: 2, data_compra: "2027-04-05" },
      { nom: "Terra Alta Garnatxa Blanca", tipus: "blanc", any: 2022, preu: 12, unitats: 6, data_compra: "2027-04-10" },
      { nom: "Alella Rosat de Verema", tipus: "rosat", any: 2024, preu: 8, unitats: 10, data_compra: "2027-04-14" },
      { nom: "Cava Reserva Familiar", tipus: "escumós", any: 2020, preu: 15, unitats: 5, data_compra: "2027-04-18" },
      { nom: "Ribera d'Ebre Negre Jove", tipus: "negre", any: 2024, preu: 7.5, unitats: 12, data_compra: "2027-04-20" },
      { nom: "Conca de Barberà Trepat", tipus: "rosat", any: 2025, preu: 9, unitats: 6, data_compra: "2027-04-21" }] }]);

tool("Valoracions de plats", [
  { name: "valoracions", description: "Les valoracions dels plats amb el plat, qui l'ha valorat, el dia, la nota de l'1 al 10, els minuts d'espera i si el repetiria.",
    records: [
      { plat: "Calçots", qui: "Sílvia", data: "2027-03-25", nota: 9, temps_espera: 25, repetiria: true },
      { plat: "Calçots", qui: "Josep Lluís", data: "2027-03-26", nota: 8, temps_espera: 25, repetiria: true },
      { plat: "Escalivada", qui: "Joan", data: "2027-04-01", nota: 4, temps_espera: 30, repetiria: false },
      { plat: "Escalivada", qui: "Mercè", data: "2027-04-02", nota: 6, temps_espera: 35, repetiria: false },
      { plat: "Arròs de muntanya", qui: "Núria", data: "2027-04-08", nota: 9, temps_espera: 20, repetiria: true },
      { plat: "Arròs de muntanya", qui: "Pau", data: "2027-04-09", nota: 7, temps_espera: 20, repetiria: true },
      { plat: "Dal de llenties", qui: "Mercè", data: "2027-04-15", nota: 6, temps_espera: 5, repetiria: false },
      { plat: "Samoses", qui: "Pau", data: "2027-04-15", nota: 9, temps_espera: 15, repetiria: true },
      { plat: "Samoses", qui: "Joan", data: "2027-04-16", nota: 8, temps_espera: 15, repetiria: true },
      { plat: "Croquetes", qui: "Sílvia", data: "2027-04-20", nota: 10, temps_espera: 10, repetiria: true },
      { plat: "Patates braves", qui: "Núria", data: "2027-04-20", nota: 7, temps_espera: 10, repetiria: true },
      { plat: "Croquetes", qui: "Marta", data: "2027-04-21", nota: 5, temps_espera: 10, repetiria: false }] }]);

tool("Equipament de cuina", [
  { name: "equipament_cuina", description: "Les peces d'equipament de cuina amb el nom, l'estat, quantes unitats hi ha, el valor en euros, el dia de la propera revisió i si està deixat a algú.",
    records: [
      { nom: "Forn de convecció", estat: "bo", quantitat: 1, valor: 450, propera_revisio: "2027-05-10", prestat: false },
      { nom: "Olles grans", estat: "bo", quantitat: 4, valor: 60, propera_revisio: "2027-04-28", prestat: false },
      { nom: "Batedora", estat: "s'ha de reparar", quantitat: 1, valor: 80, propera_revisio: "2027-04-22", prestat: false },
      { nom: "Planxa de gas", estat: "bo", quantitat: 1, valor: 120, propera_revisio: "2027-05-20", prestat: false },
      { nom: "Paelles", estat: "bo", quantitat: 3, valor: 45, propera_revisio: "2027-04-12", prestat: true },
      { nom: "Cassoles de fang", estat: "malmès", quantitat: 6, valor: 7, propera_revisio: "2027-04-06", prestat: false },
      { nom: "Termòmetre de cuina", estat: "bo", quantitat: 2, valor: 15, propera_revisio: "2027-04-20", prestat: true },
      { nom: "Mandolina", estat: "s'ha de reparar", quantitat: 1, valor: 25, propera_revisio: "2027-04-24", prestat: false },
      { nom: "Brasa portàtil", estat: "bo", quantitat: 1, valor: 150, propera_revisio: "2027-04-21", prestat: true },
      { nom: "Morter de pedra", estat: "bo", quantitat: 2, valor: 30, propera_revisio: "2027-05-30", prestat: false }] },
  { name: "reparacions", description: "Les reparacions d'equipament amb la peça, el taller, el cost en euros, el dia d'entrega, si ja està feta i si és urgent.",
    records: [
      { peca: "Forn de convecció", taller: "Tallers Ferrer", euros: 90, dia: "2027-03-20", feta: true, urgent: false },
      { peca: "Paelles", taller: "Ferreteria Pujol", euros: 18, dia: "2027-03-28", feta: true, urgent: false },
      { peca: "Termòmetre de cuina", taller: "Ferreteria Pujol", euros: 6, dia: "2027-04-14", feta: true, urgent: false },
      { peca: "Batedora", taller: "Tallers Ferrer", euros: 35, dia: "2027-04-22", feta: false, urgent: true },
      { peca: "Mandolina", taller: "Ferreteria Pujol", euros: 12, dia: "2027-04-24", feta: false, urgent: false },
      { peca: "Brasa portàtil", taller: "Tallers Ferrer", euros: 40, dia: "2027-04-27", feta: false, urgent: true },
      { peca: "Planxa de gas", taller: "Tallers Ferrer", euros: 55, dia: "2027-05-04", feta: false, urgent: false }] }]);

const ex = [];
const tp = { s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" }, as: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
function E(question, props, queries, filter) {
  const properties = {}; for (const [k, v] of Object.entries(props)) properties[k] = tp[v];
  ex.push({ question, schema: { type: "object", properties, required: Object.keys(props) }, queries, filter });
}
const N = (question) => E(question, {}, [], null);
// helpers
const one = (q, cond, f) => `first(.${q}[] | select(${cond})) | .${f}`;
const lc = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `.${f} | ascii_downcase | contains("${v}")`;
const cnt = (q, sel) => `{total: ([.${q}[] | ${sel}] | length)}`;
const sum = (key, q, sel, f) => `{${key}: (([.${q}[] | ${sel ? sel + " | " : ""}.${f}] | add) // 0)}`;

// ---------- Tool 1
const S = "sopars", P = "plats_sopar";
E("Qui cuina aquest divendres?", { amfitrio: 's' }, [S], `{amfitrio: (${one(S, `.data == "2027-04-23"`, "amfitrio")})}`);
E("De què era el sopar de la Sílvia?", { tema: 's' }, [S], `{tema: (${one(S, lc("amfitrio", "sílvia"), "tema")})}`);
E("Quanta gent va seure a taula amb l'arròs de muntanya?", { comensals: 'i' }, [S], `{comensals: (${one(S, has("tema", "arròs"), "comensals")})}`);
E("Quant va sortir la calçotada?", { euros: 'n' }, [S], `{euros: (${one(S, has("tema", "calçotada"), "euros")})}`);
E("Quants sopars tenim apuntats?", { total: 'i' }, [S], `{total: (.${S} | length)}`);
E("Quants sopars van sense carn?", { total: 'i' }, [S], cnt(S, "select(.sense_carn)"));
E("Quants sopars no són vegetarians?", { total: 'i' }, [S], cnt(S, "select(.sense_carn | not)"));
E("Quanta gent haurà passat per taula aquest mes?", { total: 'i' }, [S], sum("total", S, R("data", MO), "comensals"));
E("Quants sopars hi ha aquest mes?", { total: 'i' }, [S], cnt(S, R("data", MO)));
E("Quants diners ha posat en Pau als sopars?", { euros: 'n' }, [S], sum("euros", S, `select(${lc("amfitrio", "pau")})`, "euros"));
E("Quant costa de mitjana un sopar?", { euros: 'n' }, [S], `{euros: ([.${S}[] | .euros] | add / length)}`);
E("Quins sopars van sense carn?", { temes: 'as' }, [S], `{temes: [.${S}[] | select(.sense_carn) | .tema]}`);
E("Qui cuinarà la setmana que ve?", { amfitrions: 'as' }, [S], `{amfitrions: [.${S}[] | ${R("data", NW)} | .amfitrio]}`);
E("Quin és el sopar que més val i de quant?", { tema: 's', euros: 'n' }, [S], `.${S} | max_by(.euros) | {tema: .tema, euros: .euros}`);
E("Qui fa el sopar més barat i quant val?", { amfitrio: 's', euros: 'n' }, [S], `.${S} | min_by(.euros) | {amfitrio: .amfitrio, euros: .euros}`);
E("Quin va ser l'últim sopar que ja hem fet?", { tema: 's', data: 'd' }, [S], `[.${S}[] | select(.data <= "2027-04-21")] | max_by(.data) | {tema: .tema, data: .data}`);
E("Quin és el proper sopar i qui el fa?", { data: 'd', amfitrio: 's' }, [S], `[.${S}[] | select(.data >= "2027-04-21")] | min_by(.data) | {data: .data, amfitrio: .amfitrio}`);
E("Fins quan tenim sopars programats?", { data: 'd' }, [S], `.${S} | max_by(.data) | {data: .data}`);
E("De què era el sopar d'ahir?", { tema: 's' }, [S], `{tema: (${one(S, `.data == "2027-04-20"`, "tema")})}`);
E("Quants sopars vam fer la setmana passada?", { total: 'i' }, [S], cnt(S, R("data", LW)));
E("Quant costen els sopars d'aquesta setmana?", { euros: 'n' }, [S], sum("euros", S, R("data", TW), "euros"));
E("Quants sopars sense carn hi ha i quanta gent hi vindrà entre tots?", { sopars: 'i', comensals: 'i' }, [S],
  `{sopars: ([.${S}[] | select(.sense_carn)] | length), comensals: (([.${S}[] | select(.sense_carn) | .comensals] | add) // 0)}`);
E("Quant es tarda a fer les croquetes?", { minuts: 'n' }, [P], `{minuts: (${one(P, has("nom", "croquetes"), "minuts")})}`);
E("Qui prepara el sushi?", { cuiner: 's' }, [P], `{cuiner: (${one(P, has("nom", "sushi"), "cuiner")})}`);
E("Quants minuts de fogons sumen els plats d'aquest mes?", { total: 'n' }, [P], sum("total", P, R("data", MO), "minuts"));
E("Quants entrants tenim?", { total: 'i' }, [P], cnt(P, `select(.tipus == "entrant")`));
E("Quants plats que no són entrants hi ha?", { total: 'i' }, [P], cnt(P, `select(.tipus != "entrant")`));
E("Quanta gent vindrà divendres i quin plat principal farem?", { comensals: 'i', plat: 's' }, [S, P],
  `{comensals: (${one(S, `.data == "2027-04-23"`, "comensals")}), plat: (${one(P, `.data == "2027-04-23" and .tipus == "principal"`, "nom")})}`);
N("Qui ha portat el vi al sopar de la Mercè?");
N("Què ha dit la gent del sopar japonès?");

// ---------- Tool 2
const C = "convidats";
E("Què menja en Oriol?", { dieta: 's' }, [C], `{dieta: (${one(C, lc("nom", "oriol"), "dieta")})}`);
E("Quin dia ve la Mireia?", { sopar: 'd' }, [C], `{sopar: (${one(C, lc("nom", "mireia"), "sopar")})}`);
E("Quant ha de pagar en Roger?", { euros: 'n' }, [C], `{euros: (${one(C, lc("nom", "roger"), "quota_euros")})}`);
E("Quants acompanyants porta en Biel?", { acompanyants: 'i' }, [C], `{acompanyants: (${one(C, lc("nom", "biel"), "acompanyants")})}`);
E("Ha pagat la Laia?", { ha_pagat: 'b' }, [C], `{ha_pagat: (${one(C, lc("nom", "laia"), "ha_pagat")})}`);
E("Quina quota paga la Júlia?", { euros: 'n' }, [C], `{euros: (${one(C, lc("nom", "júlia"), "quota_euros")})}`);
E("Quants convidats tenim apuntats?", { total: 'i' }, [C], `{total: (.${C} | length)}`);
E("Quants convidats no han pagat?", { total: 'i' }, [C], cnt(C, "select(.ha_pagat | not)"));
E("Quant hem cobrat fins ara?", { euros: 'n' }, [C], sum("euros", C, "select(.ha_pagat)", "quota_euros"));
E("Quant ens falta cobrar?", { euros: 'n' }, [C], sum("euros", C, "select(.ha_pagat | not)", "quota_euros"));
E("Qui deu diners encara?", { noms: 'as' }, [C], `{noms: [.${C}[] | select(.ha_pagat | not) | .nom]}`);
E("Quants acompanyants venen en total?", { total: 'i' }, [C], sum("total", C, "", "acompanyants"));
E("Quants acompanyants venen el 30 d'abril?", { total: 'i' }, [C], sum("total", C, `select(.sopar == "2027-04-30")`, "acompanyants"));
E("Quants convidats vénen el 30 d'abril?", { total: 'i' }, [C], cnt(C, `select(.sopar == "2027-04-30")`));
E("Qui no menja carn?", { noms: 'as' }, [C], `{noms: [.${C}[] | select(.dieta == "vegetarià" or .dieta == "vegà") | .nom]}`);
E("Quants convidats tenen algun règim especial?", { total: 'i' }, [C], cnt(C, `select(.dieta != "cap")`));
E("Quants no segueixen cap dieta?", { total: 'i' }, [C], cnt(C, `select(.dieta == "cap")`));
E("Quants celíacs vindran?", { total: 'i' }, [C], cnt(C, `select(.dieta == "celíac")`));
E("Hi ha algú al·lèrgic als fruits secs?", { hi_ha: 'b' }, [C], `{hi_ha: any(.${C}[]; ${has("dieta", "fruits secs")})}`);
E("Qui ve acompanyat de més gent i quants en porta?", { nom: 's', acompanyants: 'i' }, [C], `.${C} | max_by(.acompanyants) | {nom: .nom, acompanyants: .acompanyants}`);
E("Qui paga la quota més alta i quant?", { nom: 's', euros: 'n' }, [C], `.${C} | max_by(.quota_euros) | {nom: .nom, euros: .quota_euros}`);
E("Fins a quin dia hi ha gent apuntada?", { data: 'd' }, [C], `.${C} | max_by(.sopar) | {data: .sopar}`);
E("Quan toca el proper sopar amb algun celíac?", { data: 'd' }, [C], `[.${C}[] | select(.dieta == "celíac" and .sopar >= "2027-04-21")] | min_by(.sopar) | {data: .sopar}`);
E("Qui va venir ahir?", { noms: 'as' }, [C], `{noms: [.${C}[] | select(.sopar == "2027-04-20") | .nom]}`);
E("Quants convidats vénen aquesta setmana?", { total: 'i' }, [C], cnt(C, R("sopar", TW)));
E("Quant ingressarem aquesta setmana si paguen tots?", { euros: 'n' }, [C], sum("euros", C, R("sopar", TW), "quota_euros"));
E("Quants van venir els últims 7 dies?", { total: 'i' }, [C], cnt(C, R("sopar", L7)));
E("Quants vegetarians hi ha i quant paguen entre tots?", { total: 'i', euros: 'n' }, [C],
  `{total: ([.${C}[] | select(.dieta == "vegetarià")] | length), euros: (([.${C}[] | select(.dieta == "vegetarià") | .quota_euros] | add) // 0)}`);
E("Quin sopar tenim divendres i quants convidats hi vénen?", { tema: 's', convidats: 'i' }, [S, C],
  `{tema: (${one(S, `.data == "2027-04-23"`, "tema")}), convidats: ([.${C}[] | select(.sopar == "2027-04-23")] | length)}`);
N("Qui porta el vi?");
N("On és el sopar del 30?");

// ---------- Tool 3
const K = "compres", B = "bestretes";
E("On vam comprar els bolets?", { botiga: 's' }, [K], `{botiga: (${one(K, has("ingredient", "bolets"), "botiga")})}`);
E("Quant va costar el lluç?", { euros: 'n' }, [K], `{euros: (${one(K, has("ingredient", "lluç"), "euros")})}`);
E("Qui va portar la carbassa?", { qui: 's' }, [K], `{qui: (${one(K, has("ingredient", "carbassa"), "qui")})}`);
E("Quants quilos de patates hi havia?", { quilos: 'n' }, [K], `{quilos: (${one(K, has("ingredient", "patates"), "quilos")})}`);
E("Quantes compres tenim apuntades?", { total: 'i' }, [K], `{total: (.${K} | length)}`);
E("Quant s'ha gastat en total?", { euros: 'n' }, [K], sum("euros", K, "", "euros"));
E("Quants quilos hem carregat en total?", { quilos: 'n' }, [K], sum("quilos", K, "", "quilos"));
E("Quant ha posat en Pau?", { euros: 'n' }, [K], sum("euros", K, `select(${lc("qui", "pau")})`, "euros"));
E("Quant hem deixat al Bonpreu?", { euros: 'n' }, [K], sum("euros", K, `select(${lc("botiga", "bonpreu")})`, "euros"));
E("Quantes compres no són del Bonpreu?", { total: 'i' }, [K], cnt(K, `select((.botiga | ascii_downcase) != "bonpreu")`));
E("Quant hem gastat fora del Bonpreu?", { euros: 'n' }, [K], sum("euros", K, `select((.botiga | ascii_downcase) != "bonpreu")`, "euros"));
E("Quant val de mitjana un tiquet?", { euros: 'n' }, [K], `{euros: ([.${K}[] | .euros] | add / length)}`);
E("Quin és el tiquet més car i què era?", { ingredient: 's', euros: 'n' }, [K], `.${K} | max_by(.euros) | {ingredient: .ingredient, euros: .euros}`);
E("Què és el més barat que hem comprat?", { ingredient: 's', euros: 'n' }, [K], `.${K} | min_by(.euros) | {ingredient: .ingredient, euros: .euros}`);
E("Quina compra pesava més i quant?", { ingredient: 's', quilos: 'n' }, [K], `.${K} | max_by(.quilos) | {ingredient: .ingredient, quilos: .quilos}`);
E("Quina va ser l'última compra i qui la va fer?", { ingredient: 's', qui: 's' }, [K], `[.${K}[] | select(.data <= "2027-04-21")] | max_by(.data) | {ingredient: .ingredient, qui: .qui}`);
E("Quan es va fer la primera compra?", { data: 'd' }, [K], `.${K} | min_by(.data) | {data: .data}`);
E("Què vam comprar ahir?", { ingredients: 'as' }, [K], `{ingredients: [.${K}[] | select(.data == "2027-04-20") | .ingredient]}`);
E("Quant hem gastat aquesta setmana?", { euros: 'n' }, [K], sum("euros", K, R("data", TW), "euros"));
E("Quantes compres hem fet aquesta setmana?", { total: 'i' }, [K], cnt(K, R("data", TW)));
E("Quant vam gastar el mes passat?", { euros: 'n' }, [K], sum("euros", K, R("data", LM), "euros"));
E("Quants quilos vam comprar els últims 7 dies?", { quilos: 'n' }, [K], sum("quilos", K, R("data", L7), "quilos"));
E("Qui ha avançat diners?", { noms: 'as' }, [B], `{noms: ([.${B}[] | .qui] | unique)}`);
E("Quant devem encara?", { euros: 'n' }, [B], sum("euros", B, "select(.retornat | not)", "euros"));
E("Quantes bestretes encara no s'han tornat?", { total: 'i' }, [B], cnt(B, "select(.retornat | not)"));
E("Quant se li deu a la Núria?", { euros: 'n' }, [B], sum("euros", B, `select((.retornat | not) and ${lc("qui", "núria")})`, "euros"));
E("Quant ja s'ha tornat i quant queda per tornar?", { tornat: 'n', pendent: 'n' }, [B],
  `{tornat: (([.${B}[] | select(.retornat) | .euros] | add) // 0), pendent: (([.${B}[] | select(.retornat | not) | .euros] | add) // 0)}`);
E("Quin ingredient ha costat més i quant queda per tornar?", { ingredient: 's', pendent: 'n' }, [K, B],
  `{ingredient: (.${K} | max_by(.euros) | .ingredient), pendent: (([.${B}[] | select(.retornat | not) | .euros] | add) // 0)}`);
N("Quant costarà la compra de la setmana que ve?");
N("Quin és el telèfon de la peixateria?");

// ---------- Tool 4
const V = "celler";
E("De quin any és el Trepat?", { any: 'i' }, [V], `{any: (${one(V, has("nom", "trepat"), "any")})}`);
E("Quant val el Clos Petit?", { preu: 'n' }, [V], `{preu: (${one(V, has("nom", "clos petit"), "preu")})}`);
E("Quantes ampolles de brut nature en queden?", { unitats: 'i' }, [V], `{unitats: (${one(V, has("nom", "brut nature"), "unitats")})}`);
E("Quin tipus de vi és l'Alella?", { tipus: 's' }, [V], `{tipus: (${one(V, has("nom", "alella"), "tipus")})}`);
E("Quantes ampolles tenim al celler?", { total: 'i' }, [V], sum("total", V, "", "unitats"));
E("Quants vins diferents hi ha?", { total: 'i' }, [V], `{total: (.${V} | length)}`);
E("Quants vins són negres?", { total: 'i' }, [V], cnt(V, `select(.tipus == "negre")`));
E("Quantes ampolles de negre tenim?", { total: 'i' }, [V], sum("total", V, `select(.tipus == "negre")`, "unitats"));
E("Quants vins no són negres?", { total: 'i' }, [V], cnt(V, `select(.tipus != "negre")`));
E("Quantes ampolles no són de negre?", { total: 'i' }, [V], sum("total", V, `select(.tipus != "negre")`, "unitats"));
E("Quant ens costaria comprar una ampolla de cada?", { euros: 'n' }, [V], sum("euros", V, "", "preu"));
E("Quant val de mitjana una ampolla?", { euros: 'n' }, [V], `{euros: ([.${V}[] | .preu] | add / length)}`);
E("Quantes ampolles de bombolles tenim?", { total: 'i' }, [V], sum("total", V, `select(.tipus == "escumós")`, "unitats"));
E("Quins vins vam comprar aquesta setmana?", { noms: 'as' }, [V], `{noms: [.${V}[] | ${R("data_compra", TW)} | .nom]}`);
E("Quantes ampolles hem comprat aquest mes?", { total: 'i' }, [V], sum("total", V, R("data_compra", MO), "unitats"));
E("Quants vins vam comprar el mes passat?", { total: 'i' }, [V], cnt(V, R("data_compra", LM)));
E("Quin és el vi més antic i de quin any és?", { nom: 's', any: 'i' }, [V], `.${V} | min_by(.any) | {nom: .nom, any: .any}`);
E("Quin és el vi més jove?", { nom: 's', any: 'i' }, [V], `.${V} | max_by(.any) | {nom: .nom, any: .any}`);
E("Quin vi és el més car i quant val?", { nom: 's', preu: 'n' }, [V], `.${V} | max_by(.preu) | {nom: .nom, preu: .preu}`);
E("Quin és el més barat?", { nom: 's', preu: 'n' }, [V], `.${V} | min_by(.preu) | {nom: .nom, preu: .preu}`);
E("Quin va ser l'últim que vam comprar?", { nom: 's' }, [V], `[.${V}[] | select(.data_compra <= "2027-04-21")] | max_by(.data_compra) | {nom: .nom}`);
E("De quin en queden més ampolles?", { nom: 's', unitats: 'i' }, [V], `.${V} | max_by(.unitats) | {nom: .nom, unitats: .unitats}`);
E("Quins vins són d'abans del 2020?", { noms: 'as' }, [V], `{noms: [.${V}[] | select(.any < 2020) | .nom]}`);
E("Quins vins no són ni negres ni blancs?", { noms: 'as' }, [V], `{noms: [.${V}[] | select(.tipus != "negre" and .tipus != "blanc") | .nom]}`);
E("Quin rosat és el més barat?", { nom: 's' }, [V], `[.${V}[] | select(.tipus == "rosat")] | min_by(.preu) | {nom: .nom}`);
E("Quants blancs hi ha i quantes ampolles sumen?", { vins: 'i', ampolles: 'i' }, [V],
  `{vins: ([.${V}[] | select(.tipus == "blanc")] | length), ampolles: (([.${V}[] | select(.tipus == "blanc") | .unitats] | add) // 0)}`);
E("Quants sopars farem aquest mes i quantes ampolles hem comprat?", { sopars: 'i', ampolles: 'i' }, [S, V],
  `{sopars: ([.${S}[] | ${R("data", MO)}] | length), ampolles: (([.${V}[] | ${R("data_compra", MO)} | .unitats] | add) // 0)}`);
N("Quin vi va bé amb el lluç?");
N("Quin any es va fundar el celler?");

// ---------- Tool 5
const A = "valoracions";
E("Quina nota va posar la Sílvia a les croquetes?", { nota: 'n' }, [A], `{nota: (${one(A, `${lc("qui", "sílvia")} and (${has("plat", "croquetes")})`, "nota")})}`);
E("Repetiria en Joan l'escalivada?", { repetiria: 'b' }, [A], `{repetiria: (${one(A, `${lc("qui", "joan")} and (${has("plat", "escalivada")})`, "repetiria")})}`);
E("Quant va esperar en Pau les samoses?", { minuts: 'n' }, [A], `{minuts: (${one(A, `${lc("qui", "pau")} and (${has("plat", "samoses")})`, "temps_espera")})}`);
E("Quantes valoracions tenim?", { total: 'i' }, [A], `{total: (.${A} | length)}`);
E("Quantes valoracions ha fet en Pau?", { total: 'i' }, [A], cnt(A, `select(${lc("qui", "pau")})`));
E("Quantes notes són d'un 7 o més?", { total: 'i' }, [A], cnt(A, "select(.nota >= 7)"));
E("Quantes no arriben al 7?", { total: 'i' }, [A], cnt(A, "select(.nota < 7)"));
E("Quants no repetirien?", { total: 'i' }, [A], cnt(A, "select(.repetiria | not)"));
E("Quants repetirien?", { total: 'i' }, [A], cnt(A, "select(.repetiria)"));
E("Quins plats ha deixat algú que no repetiria?", { plats: 'as' }, [A], `{plats: ([.${A}[] | select(.repetiria | not) | .plat] | unique)}`);
E("Quina nota treuen de mitjana les samoses?", { mitjana: 'n' }, [A], `{mitjana: ([.${A}[] | select(${has("plat", "samoses")}) | .nota] | add / length)}`);
E("Quina és la nota mitjana de tot?", { mitjana: 'n' }, [A], `{mitjana: ([.${A}[] | .nota] | add / length)}`);
E("Quants minuts hem perdut esperant en total?", { minuts: 'n' }, [A], sum("minuts", A, "", "temps_espera"));
E("Quina ha estat la millor nota i de qui?", { plat: 's', qui: 's', nota: 'n' }, [A], `.${A} | max_by(.nota) | {plat: .plat, qui: .qui, nota: .nota}`);
E("Qui ha puntuat més baix i què?", { qui: 's', plat: 's' }, [A], `.${A} | min_by(.nota) | {qui: .qui, plat: .plat}`);
E("Quina és la darrera valoració que ha entrat?", { qui: 's', plat: 's' }, [A], `[.${A}[] | select(.data <= "2027-04-21")] | max_by(.data) | {qui: .qui, plat: .plat}`);
E("Quina va ser la primera valoració?", { qui: 's', plat: 's' }, [A], `.${A} | min_by(.data) | {qui: .qui, plat: .plat}`);
E("Quin plat ha fet esperar més i quants minuts?", { plat: 's', minuts: 'n' }, [A], `.${A} | max_by(.temps_espera) | {plat: .plat, minuts: .temps_espera}`);
E("Quin es fa esperar menys i quant?", { plat: 's', minuts: 'n' }, [A], `.${A} | min_by(.temps_espera) | {plat: .plat, minuts: .temps_espera}`);
E("Quantes valoracions van arribar ahir?", { total: 'i' }, [A], cnt(A, `select(.data == "2027-04-20")`));
E("Quantes valoracions hi ha aquesta setmana?", { total: 'i' }, [A], cnt(A, R("data", TW)));
E("Quants punts sumen les notes d'aquesta setmana?", { total: 'n' }, [A], sum("total", A, R("data", TW), "nota"));
E("Quantes notes es van posar la setmana passada?", { total: 'i' }, [A], cnt(A, R("data", LW)));
E("Quantes valoracions vam rebre el mes passat?", { total: 'i' }, [A], cnt(A, R("data", LM)));
E("Qui ha posat un 9 o més?", { noms: 'as' }, [A], `{noms: ([.${A}[] | select(.nota >= 9) | .qui] | unique)}`);
E("Què ha valorat la Núria?", { plats: 'as' }, [A], `{plats: [.${A}[] | select(${lc("qui", "núria")}) | .plat]}`);
E("Quantes valoracions té l'arròs i quina nota mitjana?", { total: 'i', mitjana: 'n' }, [A],
  `{total: ([.${A}[] | select(${has("plat", "arròs")})] | length), mitjana: ([.${A}[] | select(${has("plat", "arròs")}) | .nota] | add / length)}`);
E("Quanta estona porta fer les croquetes i quina nota mitjana tenen?", { minuts: 'n', mitjana: 'n' }, [P, A],
  `{minuts: (${one(P, has("nom", "croquetes"), "minuts")}), mitjana: ([.${A}[] | select(${has("plat", "croquetes")}) | .nota] | add / length)}`);
N("Quina recepta fan servir per les samoses?");
N("Qui va valorar els plats l'any passat?");

// ---------- Tool 6
const Q = "equipament_cuina", X = "reparacions";
E("En quin estat és la batedora?", { estat: 's' }, [Q], `{estat: (${one(Q, has("nom", "batedora"), "estat")})}`);
E("Quantes olles tenim?", { quantitat: 'i' }, [Q], `{quantitat: (${one(Q, has("nom", "olles"), "quantitat")})}`);
E("Quant val el forn?", { euros: 'n' }, [Q], `{euros: (${one(Q, has("nom", "forn"), "valor")})}`);
E("Quan s'ha de revisar la planxa?", { data: 'd' }, [Q], `{data: (${one(Q, has("nom", "planxa"), "propera_revisio")})}`);
E("Quantes peces tenim apuntades?", { total: 'i' }, [Q], `{total: (.${Q} | length)}`);
E("Quantes unitats hi ha entre totes les peces?", { total: 'i' }, [Q], sum("total", Q, "", "quantitat"));
E("Quant val tot l'equip?", { euros: 'n' }, [Q], sum("euros", Q, "", "valor"));
E("Quant val de mitjana una peça?", { euros: 'n' }, [Q], `{euros: ([.${Q}[] | .valor] | add / length)}`);
E("Quantes peces estan en bon estat?", { total: 'i' }, [Q], cnt(Q, `select(.estat == "bo")`));
E("Quantes peces no estan bé?", { total: 'i' }, [Q], cnt(Q, `select(.estat != "bo")`));
E("Què hem deixat a algú?", { noms: 'as' }, [Q], `{noms: [.${Q}[] | select(.prestat) | .nom]}`);
E("Quant val el que tenim deixat?", { euros: 'n' }, [Q], sum("euros", Q, "select(.prestat)", "valor"));
E("Què em queda per fer?", { peces: 'as' }, [X], `{peces: [.${X}[] | select(.feta | not) | .peca]}`);
E("Quant sumen les reparacions que falten?", { euros: 'n' }, [X], sum("euros", X, "select(.feta | not)", "euros"));
E("Quant sumen els urgents?", { euros: 'n' }, [X], sum("euros", X, "select(.urgent)", "euros"));
E("Quants n'hi ha d'urgents?", { total: 'i' }, [X], cnt(X, "select(.urgent)"));
E("Quines reparacions no són d'en Ferrer?", { peces: 'as' }, [X], `{peces: [.${X}[] | select(.taller | ascii_downcase | contains("ferrer") | not) | .peca]}`);
E("Quant ens costen les reparacions de la ferreteria?", { euros: 'n' }, [X], sum("euros", X, `select(${has("taller", "pujol")})`, "euros"));
E("Quina és la propera reparació?", { peca: 's', dia: 'd' }, [X], `[.${X}[] | select(.dia >= "2027-04-21")] | min_by(.dia) | {peca: .peca, dia: .dia}`);
E("Quina reparació és la més llunyana?", { peca: 's', dia: 'd' }, [X], `.${X} | max_by(.dia) | {peca: .peca, dia: .dia}`);
E("Quina reparació és la més cara i de quin taller?", { peca: 's', taller: 's' }, [X], `.${X} | max_by(.euros) | {peca: .peca, taller: .taller}`);
E("Quina és la reparació més barata i quant val?", { peca: 's', euros: 'n' }, [X], `.${X} | min_by(.euros) | {peca: .peca, euros: .euros}`);
E("Què es porta al taller aquesta setmana?", { peces: 'as' }, [X], `{peces: [.${X}[] | ${R("dia", TW)} | .peca]}`);
E("Quant costaran les reparacions d'aquesta setmana?", { euros: 'n' }, [X], sum("euros", X, R("dia", TW), "euros"));
E("Quantes reparacions hi ha la setmana que ve?", { total: 'i' }, [X], cnt(X, R("dia", NW)));
E("Quant vam gastar en reparacions el mes passat?", { euros: 'n' }, [X], sum("euros", X, R("dia", LM), "euros"));
E("Quantes peces s'han de revisar aquesta setmana?", { total: 'i' }, [Q], cnt(Q, R("propera_revisio", TW)));
E("Quina revisió toca primer a partir d'avui?", { nom: 's', data: 'd' }, [Q], `[.${Q}[] | select(.propera_revisio >= "2027-04-21")] | min_by(.propera_revisio) | {nom: .nom, data: .propera_revisio}`);
E("Quantes peces estan malmeses i quant costaran les reparacions pendents?", { malmeses: 'i', euros: 'n' }, [Q, X],
  `{malmeses: ([.${Q}[] | select(.estat == "malmès")] | length), euros: (([.${X}[] | select(.feta | not) | .euros] | add) // 0)}`);
N("Quin és el model del forn?");
N("Qui té les paelles?");

// ---------- verify
const tcount = [30, 30, 30, 30, 30, 30];
const per = ex.length;
console.error("examples built:", per);
const kept = [], dropped = [];
for (const e of ex) {
  if (e.filter === null) { kept.push(e); continue; }
  const input = {}; for (const q of e.queries) input[q] = data[q];
  const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
  let ok = r.status === 0, out = null;
  if (ok) {
    try { out = JSON.parse(r.stdout);
      const keys = Object.keys(e.schema.properties).sort().join();
      if (typeof out !== "object" || out === null || Object.keys(out).sort().join() !== keys) ok = false;
      for (const [k, v] of Object.entries(out || {})) {
        const t = e.schema.properties[k]?.type;
        if (v === null || (t === "array" ? !Array.isArray(v) : t === "integer" ? !Number.isInteger(v) : typeof v !== (t === "number" ? "number" : t))) ok = false;
      }
    } catch (x) { ok = false; }
  }
  if (!ok) { dropped.push(e.question + " :: " + r.stderr + r.stdout); continue; }
  console.log(e.question + "  ->  " + JSON.stringify(out));
  kept.push(e);
}
console.error("dropped:", dropped);
fs.writeFileSync("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t48.json", JSON.stringify({ date: "2027-04-21", tools, examples: kept }, null, 1));
console.error("done", kept.length, "dropped", dropped.length);
