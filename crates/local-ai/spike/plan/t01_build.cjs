const fs = require("fs");
const { spawnSync } = require("child_process");
const D = "2026-11-18";

const nm = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `(.${f} | ascii_downcase | contains("${v}"))`;
const L = (q, c, out) => `first(${q}[] | select(${c})) | {${out}}`;
const LIST = (q, c, f, key) => `{${key}: [${q}[] | select(${c}) | .${f}]}`;
const CNT = (q, c, key = "total") => `{${key}: ([${q}[] | select(${c})] | length)}`;
const SUM = (q, c, f, key) => `{${key}: (([${q}[] | select(${c}) | .${f}] | add) // 0)}`;
const AVG = (q, c, f, key) => `{${key}: ([${q}[] | select(${c}) | .${f}] | add / length)}`;
const between = (f, a, b) => `.${f} >= "${a}" and .${f} <= "${b}"`;

const T = { s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" }, a: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
const examples = [];
function ex(question, props, queries, filter) {
  const properties = {};
  for (const [k, t] of Object.entries(props)) properties[k] = T[t];
  examples.push({ question, schema: { type: "object", properties, required: Object.keys(props) }, queries, filter });
}
const un = (question) => ex(question, { resposta: "s" }, [], null);
examples.length = 0;
const unans = (question, k) => { examples.push({ question, schema: { type: "object", properties: { [k]: T.s }, required: [k] }, queries: [], filter: null }); };

// ---------------- DATA ----------------
const plantes = [
  ["Ficus", "Menjador", "2026-11-14", "2026-11-21", "Marta", 500],
  ["Monstera", "Menjador", "2026-11-16", "2026-11-23", "Marta", 750],
  ["Aloe vera", "Balcó", "2026-11-09", "2026-11-30", "Jordi", 200],
  ["Gerani", "Balcó", "2026-11-17", "2026-11-19", "Jordi", 300],
  ["Orquídia", "Bany", "2026-11-11", "2026-11-18", "Núria", 100],
  ["Alfàbrega", "Cuina", "2026-11-15", "2026-11-19", "Núria", 250],
  ["Cactus", "Estudi", "2026-10-20", "2026-11-24", "Marta", 100],
  ["Pothos", "Rebedor", "2026-11-12", "2026-11-26", "Jordi", 400],
  ["Farigola", "Balcó", "2026-11-15", "2026-11-20", "Núria", 200],
  ["Hortènsia", "Terrassa", "2026-11-10", "2026-11-17", "Marta", 1500],
].map(([planta, lloc, darrer_reg, proper_reg, qui_la_rega, aigua_ml]) => ({ planta, lloc, darrer_reg, proper_reg, qui_la_rega, aigua_ml }));

const mascotes = [
  ["Linus", "Vacuna de la ràbia", "2026-11-25", "Pau", false, 35],
  ["Mixa", "Revisió al veterinari", "2026-11-20", "Laia", false, 40],
  ["Linus", "Bany i raspallat", "2026-11-14", "Pau", true, 25],
  ["Mixa", "Desparasitació", "2026-11-02", "Laia", true, 12],
  ["Boira", "Compra de pinso", "2026-11-17", "Roger", true, 28],
  ["Linus", "Compra de pinso", "2026-11-08", "Pau", true, 42],
  ["Boira", "Neteja de la gàbia", "2026-11-18", "Roger", false, 0],
  ["Mixa", "Compra de sorra", "2026-11-19", "Laia", false, 9],
  ["Linus", "Visita a la perruqueria canina", "2026-12-05", "Pau", false, 30],
  ["Boira", "Revisió al veterinari", "2026-10-21", "Laia", true, 35],
].map(([mascota, tasca, data, qui_ho_porta, fet, euros]) => ({ mascota, tasca, data, qui_ho_porta, fet, euros }));

const feines = [
  ["Arnau", "Posar la rentadora", "2026-11-16", 2, true],
  ["Júlia", "Treure les escombraries", "2026-11-17", 1, true],
  ["Blai", "Parar la taula", "2026-11-18", 1, false],
  ["Aina", "Ordenar l'habitació", "2026-11-14", 3, true],
  ["Arnau", "Passejar el gos", "2026-11-19", 2, false],
  ["Júlia", "Estendre la roba", "2026-11-12", 2, true],
  ["Blai", "Fer el llit", "2026-11-10", 1, true],
  ["Aina", "Fregar els plats", "2026-11-22", 2, false],
  ["Arnau", "Netejar la cuina", "2026-11-28", 5, false],
  ["Júlia", "Ajudar a cuinar", "2026-11-20", 3, false],
  ["Blai", "Parar la taula", "2026-11-11", 1, true],
].map(([nen, feina, data, euros, feta]) => ({ nen, feina, data, euros, feta }));

const menu = [
  ["2026-11-12", "Llenties amb arròs", "Roser", true, ["Anna", "Quim", "Roser", "Biel"]],
  ["2026-11-14", "Pizza casolana", "Quim", true, ["Anna", "Quim", "Biel"]],
  ["2026-11-15", "Escudella i carn d'olla", "Roser", false, ["Anna", "Quim", "Roser", "Biel"]],
  ["2026-11-16", "Truita de patates", "Anna", true, ["Anna", "Roser"]],
  ["2026-11-17", "Macarrons amb tomàquet", "Quim", true, ["Anna", "Quim", "Biel"]],
  ["2026-11-18", "Pollastre al forn", "Anna", false, ["Anna", "Quim", "Roser", "Biel"]],
  ["2026-11-19", "Crema de carbassa", "Roser", true, ["Roser", "Biel"]],
  ["2026-11-21", "Peix amb patates", "Quim", false, ["Anna", "Quim"]],
  ["2026-11-22", "Canelons", "Roser", false, ["Anna", "Quim", "Roser", "Biel", "Iaia"]],
  ["2026-11-25", "Cigrons amb espinacs", "Anna", true, ["Quim", "Biel"]],
  ["2026-11-27", "Hamburgueses", "Quim", false, ["Biel", "Quim"]],
].map(([data, plat, qui_cuina, vegetaria, comensals]) => ({ data, plat, qui_cuina, vegetaria, comensals }));

const medicines = [
  ["Rosa", "Omeprazol", "08:00", "2026-12-15", false, 1],
  ["Rosa", "Paracetamol", "20:00", "2026-11-20", true, 2],
  ["Pere", "Metformina", "09:00", "2026-12-20", true, 2],
  ["Pere", "Atorvastatina", "22:00", "2026-12-20", false, 1],
  ["Carme", "Amoxicil·lina", "13:00", "2026-11-22", true, 3],
  ["Carme", "Vitamina D", "09:00", "2026-11-17", true, 1],
  ["Ferran", "Ibuprofèn", "14:00", "2026-11-19", true, 2],
  ["Ferran", "Antihistamínic", "21:00", "2026-12-10", false, 2],
  ["Rosa", "Vitamina B12", "08:00", "2026-11-30", false, 1],
  ["Pere", "Enalapril", "08:00", "2026-12-20", false, 1],
].map(([persona, medicament, hora, fins_al, amb_menjar, dosis_dia]) => ({ persona, medicament, hora, fins_al, amb_menjar, dosis_dia }));

const llar = [
  ["Revisar la caldera", "Cuina", "2026-11-25", 80, "Ramon", false],
  ["Canviar la bombeta", "Rebedor", "2026-11-14", 3, "Sílvia", true],
  ["Netejar els vidres", "Sala", "2026-11-20", 0, "Ramon", false],
  ["Pintar el rebedor", "Rebedor", "2026-12-05", 120, "Eva", false],
  ["Arreglar la persiana", "Habitació", "2026-11-10", 45, "Ramon", true],
  ["Canviar el filtre de la campana", "Cuina", "2026-11-18", 15, "Sílvia", false],
  ["Segellar la dutxa", "Bany", "2026-11-12", 8, "Eva", true],
  ["Desembussar el desguàs", "Bany", "2026-11-17", 25, "Ramon", true],
  ["Revisar l'extintor", "Rebedor", "2026-12-15", 0, "Sílvia", false],
  ["Netejar la xemeneia", "Sala", "2026-11-28", 60, "Eva", false],
].map(([tasca, espai, data_limit, euros, qui_ho_porta, feta]) => ({ tasca, espai, data_limit, euros, qui_ho_porta, feta }));

const tools = [
  { name: "Reg de plantes", queries: [{ name: "plantes_reg", description: "Torna les plantes de casa amb el nom de la planta, el lloc on és, la data de l'últim reg, la data del proper reg, qui la rega i els mil·lilitres d'aigua que necessita.", records: plantes }] },
  { name: "Cures de les mascotes", queries: [{ name: "cures_mascotes", description: "Torna les tasques de les mascotes amb el nom de la mascota, la tasca, la data, qui s'ho porta, si ja està feta i quants euros costa.", records: mascotes }] },
  { name: "Feines i paga dels nens", queries: [{ name: "feines_nens", description: "Torna les feines de casa dels nens amb el nen, la feina, la data, els euros de paga i si ja està feta.", records: feines }] },
  { name: "Menú familiar", queries: [{ name: "menu_setmanal", description: "Torna els àpats planificats amb la data, el plat, qui cuina, si és vegetarià i la llista de persones que mengen.", records: menu }] },
  { name: "Horari de medicines", queries: [{ name: "presa_medicines", description: "Torna els tractaments de cada persona amb el medicament, l'hora de la presa, la data en què s'acaba, si s'ha de prendre amb menjar i quantes dosis es prenen al dia.", records: medicines }] },
  { name: "Manteniment de la llar", queries: [{ name: "manteniment_llar", description: "Torna les tasques de manteniment de casa amb la tasca, l'espai de la casa, la data límit, el cost en euros, qui se n'encarrega i si ja està feta.", records: llar }] },
];

// ---------------- 1. PLANTES ----------------
{
  const q = ".plantes_reg", Q = ["plantes_reg"];
  const pl = (v) => nm("planta", v), qr = (v) => nm("qui_la_rega", v), lo = (v) => nm("lloc", v);
  ex("Quan vam regar el ficus l'última vegada?", { ultim_reg: "d" }, Q, L(q, pl("ficus"), "ultim_reg: .darrer_reg"));
  ex("On és l'aloe vera?", { lloc: "s" }, Q, L(q, pl("aloe vera"), "lloc: .lloc"));
  ex("Qui s'ocupa del gerani?", { persona: "s" }, Q, L(q, pl("gerani"), "persona: .qui_la_rega"));
  ex("Quin dia toca regar la farigola?", { dia: "d" }, Q, L(q, pl("farigola"), "dia: .proper_reg"));
  ex("Quina planta tenim al bany?", { planta: "s" }, Q, L(q, lo("bany"), "planta: .planta"));
  ex("El cactus, quan el vam regar per últim cop?", { data: "d" }, Q, L(q, pl("cactus"), "data: .darrer_reg"));
  ex("Qui rega el pothos?", { qui: "s" }, Q, L(q, pl("pothos"), "qui: .qui_la_rega"));
  ex("Quantes plantes tenim?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quantes plantes hi ha al balcó?", { total: "i" }, Q, CNT(q, lo("balcó")));
  ex("Quantes plantes rega la Marta?", { total: "i" }, Q, CNT(q, qr("marta")));
  ex("Quantes plantes vam regar ahir?", { total: "i" }, Q, CNT(q, `.darrer_reg == "2026-11-17"`));
  ex("Quanta aigua necessiten les plantes de la Marta?", { aigua_ml: "n" }, Q, SUM(q, qr("marta"), "aigua_ml", "aigua_ml"));
  ex("Quanta aigua es gasta al balcó quan reguem tot?", { aigua_ml: "n" }, Q, SUM(q, lo("balcó"), "aigua_ml", "aigua_ml"));
  ex("Quina és la mitjana d'aigua per planta?", { mitjana_ml: "n" }, Q, `{mitjana_ml: ([${q}[] | .aigua_ml] | add / length)}`);
  ex("De mitjana, quanta aigua posa en Jordi a cada planta?", { mitjana_ml: "n" }, Q, AVG(q, qr("jordi"), "aigua_ml", "mitjana_ml"));
  ex("Quines plantes rega la Núria?", { plantes: "a" }, Q, LIST(q, qr("núria"), "planta", "plantes"));
  ex("Digues-me les plantes del menjador", { plantes: "a" }, Q, LIST(q, lo("menjador"), "planta", "plantes"));
  ex("Quines plantes necessiten més de mig litre?", { plantes: "a" }, Q, LIST(q, ".aigua_ml > 500", "planta", "plantes"));
  ex("Quines plantes vam regar abans del dia 12?", { plantes: "a" }, Q, LIST(q, `.darrer_reg < "2026-11-12"`, "planta", "plantes"));
  ex("Quina planta necessita més aigua?", { planta: "s", aigua_ml: "n" }, Q, `${q} | max_by(.aigua_ml) | {planta: .planta, aigua_ml: .aigua_ml}`);
  ex("Quina és la darrera planta que hem regat?", { planta: "s", data: "d" }, Q, `[${q}[] | select(.darrer_reg <= "${D}")] | max_by(.darrer_reg) | {planta: .planta, data: .darrer_reg}`);
  ex("Quina és la propera planta que cal regar?", { planta: "s", dia: "d" }, Q, `[${q}[] | select(.proper_reg >= "${D}")] | min_by(.proper_reg) | {planta: .planta, dia: .proper_reg}`);
  ex("Què hem de regar avui?", { plantes: "a" }, Q, LIST(q, `.proper_reg == "${D}"`, "planta", "plantes"));
  ex("I demà, què toca regar?", { plantes: "a" }, Q, LIST(q, `.proper_reg == "2026-11-19"`, "planta", "plantes"));
  ex("Quantes plantes s'han de regar aquesta setmana?", { total: "i" }, Q, CNT(q, between("proper_reg", "2026-11-16", "2026-11-22")));
  ex("Quines plantes hem regat els últims 7 dies?", { plantes: "a" }, Q, LIST(q, between("darrer_reg", "2026-11-12", D), "planta", "plantes"));
  ex("Quina és la planta més assedegada i qui la rega?", { planta: "s", persona: "s" }, Q, `${q} | max_by(.aigua_ml) | {planta: .planta, persona: .qui_la_rega}`);
  ex("Quantes plantes hi ha al balcó i quines són?", { total: "i", plantes: "a" }, Q, `{total: ([${q}[] | select(${lo("balcó")})] | length), plantes: [${q}[] | select(${lo("balcó")}) | .planta]}`);
  ex("Quan toca regar l'aloe vera i quan s'ha de revisar la caldera?", { reg_aloe: "d", revisio_caldera: "d" }, ["plantes_reg", "manteniment_llar"],
    `{reg_aloe: (${L(".plantes_reg", pl("aloe vera"), "d: .proper_reg")} | .d), revisio_caldera: (${L(".manteniment_llar", has("tasca", "caldera"), "d: .data_limit")} | .d)}`);
  unans("Quin tipus de terra necessita el ficus?", "terra");
}

// ---------------- 2. MASCOTES ----------------
{
  const q = ".cures_mascotes", Q = ["cures_mascotes"];
  const ma = (v) => nm("mascota", v), qp = (v) => nm("qui_ho_porta", v), ta = (v) => has("tasca", v);
  ex("Quan toca portar la Mixa al veterinari?", { data: "d" }, Q, L(q, `${ma("mixa")} and ${ta("veterinari")}`, "data: .data"));
  ex("Qui ha de posar la vacuna al Linus?", { persona: "s" }, Q, L(q, `${ma("linus")} and ${ta("vacuna")}`, "persona: .qui_ho_porta"));
  ex("Quant va costar el pinso del Linus?", { euros: "n" }, Q, L(q, `${ma("linus")} and ${ta("pinso")}`, "euros: .euros"));
  ex("El bany del Linus ja està fet?", { fet: "b" }, Q, L(q, `${ma("linus")} and ${ta("bany")}`, "fet: .fet"));
  ex("Quan vam desparasitar la Mixa?", { data: "d" }, Q, L(q, `${ma("mixa")} and ${ta("desparasit")}`, "data: .data"));
  ex("Qui s'encarrega de la gàbia de la Boira?", { persona: "s" }, Q, L(q, `${ma("boira")} and ${ta("gàbia")}`, "persona: .qui_ho_porta"));
  ex("Quan hem d'anar a la perruqueria amb el Linus?", { data: "d" }, Q, L(q, `${ma("linus")} and ${ta("perruqueria")}`, "data: .data"));
  ex("Quantes tasques tenim apuntades?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quantes coses ha fet el Pau?", { total: "i" }, Q, CNT(q, `${qp("pau")} and .fet == true`));
  ex("Quantes tasques queden per fer?", { total: "i" }, Q, CNT(q, `.fet | not`));
  ex("Quantes tasques són de la Mixa?", { total: "i" }, Q, CNT(q, ma("mixa")));
  ex("Quant sumen les despeses apuntades del Linus?", { euros: "n" }, Q, SUM(q, ma("linus"), "euros", "euros"));
  ex("Quants euros s'han pagat ja en tasques fetes?", { euros: "n" }, Q, SUM(q, `.fet == true`, "euros", "euros"));
  ex("Quin és el cost mitjà de les tasques de la Laia?", { mitjana_euros: "n" }, Q, AVG(q, qp("laia"), "euros", "mitjana_euros"));
  ex("Quant ha de pagar encara el Pau?", { euros: "n" }, Q, SUM(q, `${qp("pau")} and (.fet | not)`, "euros", "euros"));
  ex("Quines mascotes han d'anar o han anat al veterinari?", { mascotes: "a" }, Q, LIST(q, ta("veterinari"), "mascota", "mascotes"));
  ex("Què té pendent la Laia?", { tasques: "a" }, Q, LIST(q, `${qp("laia")} and (.fet | not)`, "tasca", "tasques"));
  ex("Quines mascotes tenen alguna cosa de 40 euros o més?", { mascotes: "a" }, Q, `{mascotes: ([${q}[] | select(.euros >= 40) | .mascota] | unique)}`);
  ex("Què té apuntat el Roger?", { tasques: "a" }, Q, LIST(q, qp("roger"), "tasca", "tasques"));
  ex("Quina és la tasca més cara?", { tasca: "s", euros: "n" }, Q, `${q} | max_by(.euros) | {tasca: .tasca, euros: .euros}`);
  ex("Quina va ser l'última cosa que es va fer?", { tasca: "s", mascota: "s" }, Q, `[${q}[] | select(.fet == true and .data <= "${D}")] | max_by(.data) | {tasca: .tasca, mascota: .mascota}`);
  ex("Què és el següent que cal fer?", { tasca: "s", mascota: "s" }, Q, `[${q}[] | select(.fet == false and .data >= "${D}")] | min_by(.data) | {tasca: .tasca, mascota: .mascota}`);
  ex("Què hem de fer avui amb els animals?", { tasques: "a" }, Q, LIST(q, `.data == "${D}"`, "tasca", "tasques"));
  ex("I demà, què hi ha?", { tasques: "a" }, Q, LIST(q, `.data == "2026-11-19"`, "tasca", "tasques"));
  ex("Quantes tasques hi ha aquesta setmana?", { total: "i" }, Q, CNT(q, between("data", "2026-11-16", "2026-11-22")));
  ex("Quants euros hem pagat ja aquest mes?", { euros: "n" }, Q, SUM(q, `.fet == true and ${between("data", "2026-11-01", "2026-11-30")}`, "euros", "euros"));
  ex("Quant costa la revisió de la Mixa i qui l'ha de portar?", { euros: "n", persona: "s" }, Q, L(q, `${ma("mixa")} and ${ta("veterinari")}`, "euros: .euros, persona: .qui_ho_porta"));
  ex("Quantes tasques fa la Laia i quant sumen?", { total: "i", euros: "n" }, Q, `{total: ([${q}[] | select(${qp("laia")})] | length), euros: (([${q}[] | select(${qp("laia")}) | .euros] | add) // 0)}`);
  ex("Quin dia toca regar la farigola i quan és la visita de la Mixa al veterinari?", { reg_farigola: "d", veterinari_mixa: "d" }, ["plantes_reg", "cures_mascotes"],
    `{reg_farigola: (${L(".plantes_reg", nm("planta", "farigola"), "d: .proper_reg")} | .d), veterinari_mixa: (${L(".cures_mascotes", `${ma("mixa")} and ${ta("veterinari")}`, "d: .data")} | .d)}`);
  unans("De quina raça és el Linus?", "raca");
}

// ---------------- 3. FEINES ----------------
{
  const q = ".feines_nens", Q = ["feines_nens"];
  const ne = (v) => nm("nen", v), fe = (v) => has("feina", v);
  ex("Quant cobra l'Aina per fregar els plats?", { euros: "n" }, Q, L(q, `${ne("aina")} and ${fe("plats")}`, "euros: .euros"));
  ex("Qui treu les escombraries?", { nen: "s" }, Q, L(q, fe("escombraries"), "nen: .nen"));
  ex("Quan va estendre la roba la Júlia?", { data: "d" }, Q, L(q, `${ne("júlia")} and ${fe("roba")}`, "data: .data"));
  ex("L'Arnau ja ha passejat el gos?", { feta: "b" }, Q, L(q, `${ne("arnau")} and ${fe("gos")}`, "feta: .feta"));
  ex("Quant paguem per netejar la cuina?", { euros: "n" }, Q, L(q, fe("cuina") + ` and ${fe("netejar")}`, "euros: .euros"));
  ex("Quan toca ajudar a cuinar?", { data: "d" }, Q, L(q, fe("ajudar"), "data: .data"));
  ex("Qui va fer el llit?", { nen: "s" }, Q, L(q, fe("llit"), "nen: .nen"));
  ex("Quantes feines hi ha apuntades?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quantes feines ha fet el Blai?", { total: "i" }, Q, CNT(q, `${ne("blai")} and .feta == true`));
  ex("Quantes feines falten per fer?", { total: "i" }, Q, CNT(q, `.feta | not`));
  ex("Quantes vegades surt parar la taula?", { total: "i" }, Q, CNT(q, fe("taula")));
  ex("Quants euros ha cobrat ja la Júlia?", { euros: "n" }, Q, SUM(q, `${ne("júlia")} and .feta == true`, "euros", "euros"));
  ex("Quant falta per pagar de les feines pendents?", { euros: "n" }, Q, SUM(q, `.feta | not`, "euros", "euros"));
  ex("Quant cobra de mitjana l'Aina per feina?", { mitjana_euros: "n" }, Q, AVG(q, ne("aina"), "euros", "mitjana_euros"));
  ex("Quants euros sumen les feines del Blai?", { euros: "n" }, Q, SUM(q, ne("blai"), "euros", "euros"));
  ex("Quines feines té la Júlia?", { feines: "a" }, Q, LIST(q, ne("júlia"), "feina", "feines"));
  ex("Qui té alguna feina de 3 euros o més?", { nens: "a" }, Q, `{nens: ([${q}[] | select(.euros >= 3) | .nen] | unique)}`);
  ex("Quines feines estan fetes?", { feines: "a" }, Q, LIST(q, `.feta == true`, "feina", "feines"));
  ex("Què li falta fer a l'Arnau?", { feines: "a" }, Q, LIST(q, `${ne("arnau")} and (.feta | not)`, "feina", "feines"));
  ex("Quina és la feina més ben pagada?", { feina: "s", euros: "n" }, Q, `${q} | max_by(.euros) | {feina: .feina, euros: .euros}`);
  ex("Quina va ser l'última feina feta?", { nen: "s", feina: "s" }, Q, `[${q}[] | select(.feta == true and .data <= "${D}")] | max_by(.data) | {nen: .nen, feina: .feina}`);
  ex("Quina és la propera feina que queda per fer?", { feina: "s", nen: "s" }, Q, `[${q}[] | select(.feta == false and .data >= "${D}")] | min_by(.data) | {feina: .feina, nen: .nen}`);
  ex("Què s'ha de fer avui?", { feines: "a" }, Q, LIST(q, `.data == "${D}"`, "feina", "feines"));
  ex("Quines feines hi ha demà?", { feines: "a" }, Q, LIST(q, `.data == "2026-11-19"`, "feina", "feines"));
  ex("Quants euros sumen les feines d'aquesta setmana?", { euros: "n" }, Q, SUM(q, between("data", "2026-11-16", "2026-11-22"), "euros", "euros"));
  ex("Quantes feines es van fer la setmana passada?", { total: "i" }, Q, CNT(q, `.feta == true and ${between("data", "2026-11-09", "2026-11-15")}`));
  ex("Qui cobra més per una feina, i quant?", { nen: "s", euros: "n" }, Q, `${q} | max_by(.euros) | {nen: .nen, euros: .euros}`);
  ex("Quantes feines té el Blai i quants euros sumen?", { total: "i", euros: "n" }, Q, `{total: ([${q}[] | select(${ne("blai")})] | length), euros: (([${q}[] | select(${ne("blai")}) | .euros] | add) // 0)}`);
  ex("Quan toca passejar el gos i quan és la vacuna del Linus?", { passejada: "d", vacuna: "d" }, ["feines_nens", "cures_mascotes"],
    `{passejada: (${L(".feines_nens", fe("gos"), "d: .data")} | .d), vacuna: (${L(".cures_mascotes", `${nm("mascota", "linus")} and ${has("tasca", "vacuna")}`, "d: .data")} | .d)}`);
  unans("Quants diners tenen estalviats els nens?", "estalvis");
}

// ---------------- 4. MENU ----------------
{
  const q = ".menu_setmanal", Q = ["menu_setmanal"];
  const qc = (v) => nm("qui_cuina", v), pt = (v) => has("plat", v), co = (v) => `any(.comensals[]; ascii_downcase == "${v}")`;
  const nCom = `.comensals | length`;
  ex("Què mengem avui?", { plat: "s" }, Q, L(q, `.data == "${D}"`, "plat: .plat"));
  ex("Qui cuina la pizza?", { persona: "s" }, Q, L(q, pt("pizza"), "persona: .qui_cuina"));
  ex("Quan fem els canelons?", { data: "d" }, Q, L(q, pt("canelons"), "data: .data"));
  ex("La crema de carbassa és vegetariana?", { vegetaria: "b" }, Q, L(q, pt("crema"), "vegetaria: .vegetaria"));
  ex("Qui fa l'escudella?", { persona: "s" }, Q, L(q, pt("escudella"), "persona: .qui_cuina"));
  ex("Què toca el 25 de novembre?", { plat: "s" }, Q, L(q, `.data == "2026-11-25"`, "plat: .plat"));
  ex("Qui menja la truita de patates?", { comensals: "a" }, Q, L(q, pt("truita"), "comensals: .comensals"));
  ex("Quants àpats hi ha apuntats?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quants plats són vegetarians?", { total: "i" }, Q, CNT(q, `.vegetaria == true`));
  ex("Quantes vegades cuina la Roser?", { total: "i" }, Q, CNT(q, qc("roser")));
  ex("Quants àpats hi ha amb el Biel?", { total: "i" }, Q, CNT(q, co("biel")));
  ex("Quanta gent s'asseu a taula entre tots els àpats?", { persones: "i" }, Q, `{persones: ([${q}[] | ${nCom}] | add)}`);
  ex("De mitjana, quanta gent menja a cada àpat?", { mitjana: "n" }, Q, `{mitjana: ([${q}[] | ${nCom}] | add / length)}`);
  ex("Quanta gent menja plats vegetarians en total?", { persones: "i" }, Q, `{persones: (([${q}[] | select(.vegetaria == true) | ${nCom}] | add) // 0)}`);
  ex("Quanta gent s'asseu als àpats que cuina la Roser?", { persones: "i" }, Q, `{persones: (([${q}[] | select(${qc("roser")}) | ${nCom}] | add) // 0)}`);
  ex("Quins plats cuina el Quim?", { plats: "a" }, Q, LIST(q, qc("quim"), "plat", "plats"));
  ex("Quins plats no són vegetarians?", { plats: "a" }, Q, LIST(q, `.vegetaria | not`, "plat", "plats"));
  ex("Quins dies menja la Roser a casa?", { dies: "a" }, Q, LIST(q, co("roser"), "data", "dies"));
  ex("Quins dies cuina l'Anna?", { dies: "a" }, Q, LIST(q, qc("anna"), "data", "dies"));
  ex("Quin àpat té més gent a taula?", { plat: "s", data: "d" }, Q, `${q} | max_by(${nCom}) | {plat: .plat, data: .data}`);
  ex("Quin és el darrer plat apuntat fins avui?", { plat: "s", data: "d" }, Q, `[${q}[] | select(.data <= "${D}")] | max_by(.data) | {plat: .plat, data: .data}`);
  ex("Quan cuina el Quim el proper cop?", { data: "d" }, Q, `[${q}[] | select(.data >= "${D}" and ${qc("quim")})] | min_by(.data) | {data: .data}`);
  ex("Què mengem demà?", { plat: "s" }, Q, L(q, `.data == "2026-11-19"`, "plat: .plat"));
  ex("Qui va cuinar ahir?", { persona: "s" }, Q, L(q, `.data == "2026-11-17"`, "persona: .qui_cuina"));
  ex("Quants àpats hi ha la setmana que ve?", { total: "i" }, Q, CNT(q, between("data", "2026-11-23", "2026-11-29")));
  ex("Quantes racions de menjar calen aquesta setmana?", { racions: "i" }, Q, `{racions: (([${q}[] | select(${between("data", "2026-11-16", "2026-11-22")}) | ${nCom}] | add) // 0)}`);
  ex("Què mengem avui i qui cuina?", { plat: "s", persona: "s" }, Q, L(q, `.data == "${D}"`, "plat: .plat, persona: .qui_cuina"));
  ex("Quantes vegades cuina la Roser i quins plats són?", { total: "i", plats: "a" }, Q, `{total: ([${q}[] | select(${qc("roser")})] | length), plats: [${q}[] | select(${qc("roser")}) | .plat]}`);
  ex("Què mengem avui i a quina hora pren l'ibuprofèn el Ferran?", { plat: "s", hora: "s" }, ["menu_setmanal", "presa_medicines"],
    `{plat: (${L(".menu_setmanal", `.data == "${D}"`, "p: .plat")} | .p), hora: (${L(".presa_medicines", `${nm("persona", "ferran")} and ${has("medicament", "ibuprofèn")}`, "h: .hora")} | .h)}`);
  unans("Quant costa el menú d'aquesta setmana?", "euros");
}

// ---------------- 5. MEDICINES ----------------
{
  const q = ".presa_medicines", Q = ["presa_medicines"];
  const pe = (v) => nm("persona", v), me = (v) => has("medicament", v);
  ex("A quina hora pren el paracetamol la Rosa?", { hora: "s" }, Q, L(q, `${pe("rosa")} and ${me("paracetamol")}`, "hora: .hora"));
  ex("Fins quan s'ha de prendre l'ibuprofèn?", { data: "d" }, Q, L(q, me("ibuprofèn"), "data: .fins_al"));
  ex("Qui pren metformina?", { persona: "s" }, Q, L(q, me("metformina"), "persona: .persona"));
  ex("L'omeprazol s'ha de prendre amb menjar?", { amb_menjar: "b" }, Q, L(q, me("omeprazol"), "amb_menjar: .amb_menjar"));
  ex("Quantes vegades al dia es pren l'ibuprofèn?", { vegades: "i" }, Q, L(q, me("ibuprofèn"), "vegades: .dosis_dia"));
  ex("A quina hora es pren l'atorvastatina?", { hora: "s" }, Q, L(q, me("atorvastatina"), "hora: .hora"));
  ex("Qui pren l'antihistamínic?", { persona: "s" }, Q, L(q, me("antihistamínic"), "persona: .persona"));
  ex("Quants medicaments hi ha apuntats?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quants medicaments pren la Rosa?", { total: "i" }, Q, CNT(q, pe("rosa")));
  ex("Quants medicaments s'han de prendre amb menjar?", { total: "i" }, Q, CNT(q, `.amb_menjar == true`));
  ex("Quanta gent pren medicaments?", { persones: "i" }, Q, `{persones: ([${q}[] | .persona] | unique | length)}`);
  ex("Quantes pastilles pren el Pere al dia?", { dosis: "i" }, Q, SUM(q, pe("pere"), "dosis_dia", "dosis"));
  ex("Quantes dosis es prenen al dia entre tots?", { dosis: "i" }, Q, `{dosis: ([${q}[] | .dosis_dia] | add)}`);
  ex("Quantes dosis al dia té de mitjana cada medicament del Ferran?", { mitjana: "n" }, Q, AVG(q, pe("ferran"), "dosis_dia", "mitjana"));
  ex("Quantes dosis al dia són amb menjar?", { dosis: "i" }, Q, SUM(q, `.amb_menjar == true`, "dosis_dia", "dosis"));
  ex("Què pren la Rosa?", { medicaments: "a" }, Q, LIST(q, pe("rosa"), "medicament", "medicaments"));
  ex("Quins medicaments es prenen abans de les 10 del matí?", { medicaments: "a" }, Q, LIST(q, `.hora < "10:00"`, "medicament", "medicaments"));
  ex("Qui ha de prendre alguna cosa a partir de les 8 del vespre?", { persones: "a" }, Q, `{persones: ([${q}[] | select(.hora >= "20:00") | .persona] | unique)}`);
  ex("Quins medicaments pren el Pere?", { medicaments: "a" }, Q, LIST(q, pe("pere"), "medicament", "medicaments"));
  ex("Quin medicament té més dosis al dia?", { medicament: "s", persona: "s" }, Q, `${q} | max_by(.dosis_dia) | {medicament: .medicament, persona: .persona}`);
  ex("Quin va ser l'últim tractament que es va acabar?", { medicament: "s", persona: "s" }, Q, `[${q}[] | select(.fins_al <= "${D}")] | max_by(.fins_al) | {medicament: .medicament, persona: .persona}`);
  ex("Quin és el proper tractament que s'acaba?", { medicament: "s", data: "d" }, Q, `[${q}[] | select(.fins_al >= "${D}")] | min_by(.fins_al) | {medicament: .medicament, data: .fins_al}`);
  ex("Què s'acaba demà?", { medicaments: "a" }, Q, LIST(q, `.fins_al == "2026-11-19"`, "medicament", "medicaments"));
  ex("Quins tractaments acaben aquesta setmana?", { medicaments: "a" }, Q, LIST(q, between("fins_al", "2026-11-16", "2026-11-22"), "medicament", "medicaments"));
  ex("Quants tractaments van acabar ahir?", { total: "i" }, Q, CNT(q, `.fins_al == "2026-11-17"`));
  ex("Quants medicaments tenen la data final dins d'aquest mes?", { total: "i" }, Q, CNT(q, between("fins_al", "2026-11-01", "2026-11-30")));
  ex("Quins medicaments pren el Ferran i quantes dosis fa al dia en total?", { medicaments: "a", dosis: "i" }, Q, `{medicaments: [${q}[] | select(${pe("ferran")}) | .medicament], dosis: ([${q}[] | select(${pe("ferran")}) | .dosis_dia] | add)}`);
  ex("L'ibuprofèn, a quina hora es pren i va amb menjar?", { hora: "s", amb_menjar: "b" }, Q, L(q, me("ibuprofèn"), "hora: .hora, amb_menjar: .amb_menjar"));
  ex("Quin plat toca el 25 de novembre i fins quan pren l'enalapril el Pere?", { plat: "s", data: "d" }, ["menu_setmanal", "presa_medicines"],
    `{plat: (${L(".menu_setmanal", `.data == "2026-11-25"`, "p: .plat")} | .p), data: (${L(".presa_medicines", `${pe("pere")} and ${me("enalapril")}`, "d: .fins_al")} | .d)}`);
  unans("Quins efectes secundaris té l'omeprazol?", "efectes");
}

// ---------------- 6. LLAR ----------------
{
  const q = ".manteniment_llar", Q = ["manteniment_llar"];
  const ta = (v) => has("tasca", v), qp = (v) => nm("qui_ho_porta", v), es = (v) => nm("espai", v);
  ex("Quan s'ha de revisar la caldera?", { data: "d" }, Q, L(q, ta("caldera"), "data: .data_limit"));
  ex("Quant costarà pintar el rebedor?", { euros: "n" }, Q, L(q, ta("pintar"), "euros: .euros"));
  ex("Qui arregla la persiana?", { persona: "s" }, Q, L(q, ta("persiana"), "persona: .qui_ho_porta"));
  ex("A quin lloc de casa hi ha la xemeneia per netejar?", { espai: "s" }, Q, L(q, ta("xemeneia"), "espai: .espai"));
  ex("La bombeta ja està canviada?", { feta: "b" }, Q, L(q, ta("bombeta"), "feta: .feta"));
  ex("Quan és el límit per revisar l'extintor?", { data: "d" }, Q, L(q, ta("extintor"), "data: .data_limit"));
  ex("Qui segella la dutxa?", { persona: "s" }, Q, L(q, ta("dutxa"), "persona: .qui_ho_porta"));
  ex("Quantes tasques hi ha a casa?", { total: "i" }, Q, `{total: (${q} | length)}`);
  ex("Quantes tasques tenim pendents?", { total: "i" }, Q, CNT(q, `.feta | not`));
  ex("Quantes coses porta el Ramon?", { total: "i" }, Q, CNT(q, qp("ramon")));
  ex("Quantes tasques hi ha al bany?", { total: "i" }, Q, CNT(q, es("bany")));
  ex("Quant costen totes les tasques que queden?", { euros: "n" }, Q, SUM(q, `.feta | not`, "euros", "euros"));
  ex("Quants diners s'han gastat ja en tasques fetes?", { euros: "n" }, Q, SUM(q, `.feta == true`, "euros", "euros"));
  ex("Quin cost mitjà tenen les tasques del Ramon?", { mitjana_euros: "n" }, Q, AVG(q, qp("ramon"), "euros", "mitjana_euros"));
  ex("Quant sumen les tasques de l'Eva?", { euros: "n" }, Q, SUM(q, qp("eva"), "euros", "euros"));
  ex("Quines tasques hi ha al rebedor?", { tasques: "a" }, Q, LIST(q, es("rebedor"), "tasca", "tasques"));
  ex("Quines tasques no costen res?", { tasques: "a" }, Q, LIST(q, `.euros == 0`, "tasca", "tasques"));
  ex("Què té pendent la Sílvia?", { tasques: "a" }, Q, LIST(q, `${qp("sílvia")} and (.feta | not)`, "tasca", "tasques"));
  ex("Quines tasques costen més de 50 euros?", { tasques: "a" }, Q, LIST(q, `.euros > 50`, "tasca", "tasques"));
  ex("Quina és la tasca més cara?", { tasca: "s", euros: "n" }, Q, `${q} | max_by(.euros) | {tasca: .tasca, euros: .euros}`);
  ex("Quina és la darrera tasca que s'ha fet?", { tasca: "s" }, Q, `[${q}[] | select(.feta == true and .data_limit <= "${D}")] | max_by(.data_limit) | {tasca: .tasca}`);
  ex("Quina és la propera tasca per fer?", { tasca: "s", data: "d" }, Q, `[${q}[] | select(.feta == false and .data_limit >= "${D}")] | min_by(.data_limit) | {tasca: .tasca, data: .data_limit}`);
  ex("Què s'ha de fer avui a casa?", { tasques: "a" }, Q, LIST(q, `.data_limit == "${D}"`, "tasca", "tasques"));
  ex("Quines tasques tenim aquesta setmana?", { tasques: "a" }, Q, LIST(q, between("data_limit", "2026-11-16", "2026-11-22"), "tasca", "tasques"));
  ex("Quant val el que cal fer la setmana que ve?", { euros: "n" }, Q, SUM(q, between("data_limit", "2026-11-23", "2026-11-29"), "euros", "euros"));
  ex("Quantes tasques tocaven la setmana passada?", { total: "i" }, Q, CNT(q, between("data_limit", "2026-11-09", "2026-11-15")));
  ex("Quant costa revisar la caldera i qui ho porta?", { euros: "n", persona: "s" }, Q, L(q, ta("caldera"), "euros: .euros, persona: .qui_ho_porta"));
  ex("Quantes tasques queden i quant sumen?", { total: "i", euros: "n" }, Q, `{total: ([${q}[] | select(.feta | not)] | length), euros: (([${q}[] | select(.feta | not) | .euros] | add) // 0)}`);
  ex("Quan s'ha de pintar el rebedor i quant cobra l'Arnau per netejar la cuina?", { pintura: "d", paga: "n" }, ["manteniment_llar", "feines_nens"],
    `{pintura: (${L(".manteniment_llar", ta("pintar"), "d: .data_limit")} | .d), paga: (${L(".feines_nens", `${nm("nen", "arnau")} and ${has("feina", "cuina")}`, "e: .euros")} | .e)}`);
  unans("Quin és el telèfon del lampista?", "telefon");
}

// ---------------- VERIFY ----------------
const byQuery = {};
for (const t of tools) for (const qq of t.queries) byQuery[qq.name] = qq.records;
const report = [];
const kept = [];
let dropped = 0;
for (const e of examples) {
  if (e.filter === null) { kept.push(e); report.push(`UNANS | ${e.question}`); continue; }
  const input = {};
  for (const qn of e.queries) input[qn] = byQuery[qn];
  const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
  const want = Object.keys(e.schema.properties).sort().join(",");
  let ok = r.status === 0;
  let out = (r.stdout || "").trim();
  let why = r.stderr;
  if (ok) {
    try {
      const lines = out.split("\n");
      if (lines.length !== 1) throw new Error("not one output");
      const v = JSON.parse(lines[0]);
      if (typeof v !== "object" || v === null || Array.isArray(v)) throw new Error("not object");
      if (Object.keys(v).sort().join(",") !== want) throw new Error("keys " + Object.keys(v));
      if (Object.values(v).some((x) => x === null)) throw new Error("null");
    } catch (er) { ok = false; why = String(er); }
  }
  if (ok) kept.push(e); else dropped++;
  report.push(`${ok ? "OK  " : "FAIL"} | ${e.question} => ${out} ${ok ? "" : why}`);
}
const dir = __dirname;
fs.writeFileSync(dir + "/t01_report.txt", report.join("\n") + "\n");
fs.writeFileSync(dir + "/t01.json", JSON.stringify({ date: D, tools, examples: kept }, null, 1));
console.log("kept", kept.length, "dropped", dropped, "total", examples.length);
