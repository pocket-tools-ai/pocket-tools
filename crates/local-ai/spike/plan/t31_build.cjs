const fs = require("fs");
const { spawnSync } = require("child_process");
const DATE = "2026-10-01";

const V = "visites_pisos", B = "feines_bricolatge", E = "compres_eines",
  T = "testos", N = "estoc_neteja", K = "copies_claus";

const data = {
  [V]: [
    ["Carrer de Verdi 45, Gràcia", "2026-09-12", 1150, 2, ["Marta", "Pau"], true],
    ["Carrer del Torrent de l'Olla 12, Gràcia", "2026-09-19", 980, 2, ["Marta"], false],
    ["Avinguda Meridiana 210, Sant Andreu", "2026-09-24", 1050, 3, ["Pau", "Laia"], true],
    ["Carrer de Sants 88, Sants", "2026-09-30", 1200, 3, ["Marta", "Pau", "Laia"], true],
    ["Carrer de Pere IV 130, Poblenou", "2026-10-02", 1300, 2, ["Laia"], true],
    ["Carrer de Provença 275, Eixample", "2026-10-03", 1400, 3, ["Marta", "Pau"], true],
    ["Carrer de la Riera Alta 7, Raval", "2026-10-06", 900, 1, ["Pau"], false],
    ["Passeig de Maragall 56, Guinardó", "2026-10-08", 1100, 2, ["Marta", "Laia"], false],
    ["Carrer de Lepant 99, Sagrada Família", "2026-10-14", 1250, 3, ["Pau", "Marta"], true],
    ["Carrer d'Aragó 30, Sant Antoni", "2026-10-20", 1350, 2, ["Laia", "Pau"], true],
  ].map(r => ({ adreca: r[0], data: r[1], lloguer: r[2], habitacions: r[3], qui_hi_va: r[4], ascensor: r[5] })),
  [B]: [
    ["Pintar el menjador", "menjador", "Jordi", "2026-09-20", true, 85],
    ["Canviar l'aixeta de la cuina", "cuina", "Marta", "2026-09-25", true, 32],
    ["Tapar els forats de la paret", "habitació petita", "Jordi", "2026-09-28", true, 12],
    ["Pintar el rebedor", "rebedor", "Núria", "2026-10-02", false, 60],
    ["Muntar l'estanteria del traster", "traster", "Jordi", "2026-10-04", false, 45],
    ["Segellar la banyera", "bany", "Marta", "2026-10-05", false, 9],
    ["Pintar la porta d'entrada", "rebedor", "Núria", "2026-10-10", false, 28],
    ["Canviar els endolls del passadís", "passadís", "Jordi", "2026-10-15", false, 40],
    ["Enganxar el paper de paret", "habitació petita", "Núria", "2026-10-22", false, 75],
    ["Pintar el sostre del bany", "bany", "Marta", "2026-10-30", false, 38],
    ["Arreglar la persiana", "menjador", "Jordi", "2026-09-10", true, 55],
  ].map(r => ({ feina: r[0], habitacio: r[1], qui_ho_fa: r[2], data_limit: r[3], fet: r[4], cost_material: r[5] })),
  [E]: [
    ["Trepant sense fil", "Bauhaus", 89.9, "2026-09-05", "Jordi"],
    ["Joc de tornavisos", "Brico Depot", 14.5, "2026-09-12", "Marta"],
    ["Escala plegable", "Leroy Merlin", 64, "2026-09-18", "Núria"],
    ["Maleta d'eines", "Bauhaus", 39.95, "2026-09-22", "Jordi"],
    ["Nivell làser", "Amazon", 27.5, "2026-09-26", "Marta"],
    ["Serra de mà", "Ferreteria Soler", 12, "2026-09-29", "Jordi"],
    ["Rodets de pintar", "Leroy Merlin", 18.7, "2026-09-30", "Núria"],
    ["Pistola de silicona", "Brico Depot", 9.9, "2026-10-01", "Marta"],
    ["Alicates", "Ferreteria Soler", 8.8, "2026-08-28", "Núria"],
    ["Caixa de cargols", "Bauhaus", 11.2, "2026-09-08", "Jordi"],
  ].map(r => ({ eina: r[0], botiga: r[1], euros: r[2], data: r[3], comprador: r[4] })),
  [T]: [
    ["Monstera", "menjador", 30, "2026-09-27", "2026-10-15", "Laia"],
    ["Pothos", "cuina", 18, "2026-09-29", "2026-11-02", "Laia"],
    ["Ficus", "menjador", 35, "2026-09-24", "2026-10-08", "Pere"],
    ["Alfàbrega", "balcó", 15, "2026-09-30", "2026-10-20", "Pere"],
    ["Cactus", "habitació", 12, "2026-09-10", "2026-11-05", "Laia"],
    ["Aloe vera", "balcó", 20, "2026-09-18", "2026-10-03", "Carme"],
    ["Gerani", "balcó", 25, "2026-10-01", "2026-10-25", "Carme"],
    ["Orquídia", "bany", 14, "2026-09-26", "2026-10-12", "Carme"],
    ["Romaní", "balcó", 22, "2026-09-28", "2026-11-08", "Pere"],
    ["Falgueres", "bany", 28, "2026-09-21", "2026-10-05", "Laia"],
  ].map(r => ({ planta: r[0], ubicacio: r[1], mida_cm: r[2], ultim_rec: r[3], proper_trasplantament: r[4], cuidador: r[5] })),
  [N]: [
    ["Lleixiu", 2, "balcó", 1.2, "2026-09-14", false],
    ["Rentavaixelles", 1, "cuina", 2.1, "2026-09-20", true],
    ["Detergent de roba", 3, "bany", 7.5, "2026-09-02", false],
    ["Netejavidres", 0, "traster", 2.8, "2026-08-25", true],
    ["Fregasòls", 2, "balcó", 3.2, "2026-09-27", false],
    ["Desengreixant", 1, "cuina", 3.9, "2026-09-29", false],
    ["Suavitzant", 0, "bany", 2.5, "2026-09-05", true],
    ["Pastilles rentaplats", 4, "cuina", 5.9, "2026-09-30", false],
    ["Salfumant", 1, "traster", 1.6, "2026-08-30", false],
    ["Esponges", 5, "cuina", 1.9, "2026-09-25", false],
  ].map(r => ({ producte: r[0], unitats: r[1], on_es_guarda: r[2], preu_unitat: r[3], ultima_compra: r[4], cal_comprar: r[5] })),
  [K]: [
    ["Portal", ["Marta", "Pau"], 2, "2026-09-03", 7, "Clau Express"],
    ["Pis de dalt", ["Laia"], 1, "2026-09-10", 3.5, "Ferreteria Soler"],
    ["Traster", ["Marta", "Pau", "Laia"], 3, "2026-09-15", 10.5, "Clau Express"],
    ["Cotxe", ["Pau"], 1, "2026-09-20", 85, "Concessionari Ribas"],
    ["Casa del poble", ["Laia", "Marta"], 2, "2026-09-26", 9, "Ferreteria Soler"],
    ["Bústia", ["Pau", "Laia", "Marta"], 3, "2026-09-29", 4.5, "Clau Express"],
    ["Garatge", ["Pau"], 1, "2026-10-01", 6, "Ferreteria Soler"],
    ["Bicicletes", ["Laia"], 2, "2026-08-28", 8, "Clau Express"],
    ["Casa de la platja", ["Marta", "Pau"], 2, "2026-09-08", 12, "Clau Express"],
  ].map(r => ({ clau: r[0], qui_les_te: r[1], copies: r[2], data_copia: r[3], euros: r[4], lloc: r[5] })),
};

const desc = {
  [V]: "Torna els pisos de lloguer que es visiten: adreça, data de la visita, lloguer mensual en euros, nombre d'habitacions, qui hi va i si té ascensor.",
  [B]: "Torna les feines de pintura i bricolatge de casa: la feina, l'habitació, qui s'hi dedica, la data límit, si ja està feta i el cost del material en euros.",
  [E]: "Torna les eines comprades: nom de l'eina, botiga, euros pagats, data de la compra i qui la va comprar.",
  [T]: "Torna els testos de plantes: la planta, on és, la mida del test en centímetres, l'últim dia que es va regar, el dia del proper trasplantament i qui la cuida.",
  [N]: "Torna els productes de neteja: nom, unitats que en queden, on es guarden, preu per unitat en euros, data de l'última compra i si cal comprar-ne.",
  [K]: "Torna les claus que s'han copiat: quina clau, qui en té còpia, nombre de còpies, data de la còpia, euros pagats i on es van fer.",
};
const tools = [
  ["Visites de pisos", V], ["Pintura i bricolatge", B], ["Compres d'eines", E],
  ["Testos de plantes", T], ["Productes de neteja", N], ["Còpies de claus", K],
];

// ---- filter helpers (one consistent style)
const tok = s => s.replace(/@([VBETNK])/g, (_, c) => "." + { V, B, E, T, N, K }[c]);
const has = (f, w) => `.${f} | ascii_downcase | contains("${w}")`;
const eq = (f, w) => `(.${f} | ascii_downcase) == "${w}"`;
const anyp = (f, w) => `any(.${f}[]; ascii_downcase == "${w}")`;
const sel = (...c) => c.length === 1 ? `select(${c[0]})`
  : `select(${c.map(x => (x.startsWith("(") || !x.includes("|")) ? x : `(${x})`).join(" and ")})`;
const inr = (f, a, b) => `.${f} >= "${a}" and .${f} <= "${b}"`;
const one = (t, cond, body) => `first(@${t}[] | ${sel(...cond)}) | ${body}`;
const cnt = (t, cond, k = "total") => `{${k}: ([@${t}[]${cond ? " | " + sel(...cond) : ""}] | length)}`;
const sum = (t, cond, f, k) => `{${k}: (([@${t}[]${cond ? " | " + sel(...cond) : ""} | .${f}] | add) // 0)}`;
const avg = (t, cond, f, k) => `{${k}: ([@${t}[]${cond ? " | " + sel(...cond) : ""} | .${f}] | add / length)}`;
const lst = (t, cond, f, k) => `{${k}: [@${t}[] | ${sel(...cond)} | .${f}]}`;
const flat = (...a) => a;

const ex = [];
const add = (q, sch, queries, filter) => ex.push({ q, sch, queries, filter });

// ================= Visites de pisos =================
{
  const t = "V", Q = [V];
  add("Quant costa el pis de Provença?", { lloguer: "n" }, Q, tok(one(t, [has("adreca", "provença")], "{lloguer: .lloguer}")));
  add("Quantes habitacions té el pis de Sants?", { habitacions: "i" }, Q, tok(one(t, [has("adreca", "sants")], "{habitacions: .habitacions}")));
  add("I el pis del Raval, té ascensor?", { te_ascensor: "b" }, Q, tok(one(t, [has("adreca", "raval")], "{te_ascensor: .ascensor}")));
  add("Quin dia anem a veure el del Poblenou?", { dia: "d" }, Q, tok(one(t, [has("adreca", "poblenou")], "{dia: .data}")));
  add("Persones que visiten el pis de l'avinguda Meridiana", { persones: "a" }, Q, tok(one(t, [has("adreca", "meridiana")], "{persones: .qui_hi_va}")));
  add("Quan anem al pis del Guinardó?", { dia: "d" }, Q, tok(one(t, [has("adreca", "guinardó")], "{dia: .data}")));
  add("Lloguer mensual del pis del carrer Lepant", { euros: "n" }, Q, tok(one(t, [has("adreca", "lepant")], "{euros: .lloguer}")));
  add("Quants pisos tenim a la llista?", { total: "i" }, Q, tok(cnt(t, null).replace("[@V[]]", "@V")));
  add("Nombre de pisos amb ascensor", { total: "i" }, Q, tok(cnt(t, ["(.ascensor == true)"])));
  add("Quants pisos de tres habitacions hem mirat?", { total: "i" }, Q, tok(cnt(t, [".habitacions == 3"])));
  add("Nombre de pisos on va la Marta", { total: "i" }, Q, tok(cnt(t, [anyp("qui_hi_va", "marta")])));
  add("Quin lloguer mitjà tenen els pisos que mirem?", { lloguer_mitja: "n" }, Q, tok(avg(t, null, "lloguer", "lloguer_mitja")));
  add("Suma dels lloguers dels pisos amb ascensor", { euros: "n" }, Q, tok(sum(t, [".ascensor == true"], "lloguer", "euros")));
  add("De mitjana, quant costen els de tres habitacions?", { lloguer_mitja: "n" }, Q, tok(avg(t, [".habitacions == 3"], "lloguer", "lloguer_mitja")));
  add("Lloguer total dels pisos on va el Pau", { euros: "n" }, Q, tok(sum(t, [anyp("qui_hi_va", "pau")], "lloguer", "euros")));
  add("Quins pisos no tenen ascensor?", { adreces: "a" }, Q, tok(lst(t, [".ascensor == false"], "adreca", "adreces")));
  add("Llista dels pisos de menys de 1100 euros", { adreces: "a" }, Q, tok(lst(t, [".lloguer < 1100"], "adreca", "adreces")));
  add("Quins pisos vol veure la Laia?", { adreces: "a" }, Q, tok(lst(t, [anyp("qui_hi_va", "laia")], "adreca", "adreces")));
  add("Adreces dels pisos de dues habitacions amb ascensor", { adreces: "a" }, Q, tok(lst(t, [".habitacions == 2", ".ascensor == true"], "adreca", "adreces")));
  add("Quin és el pis més car?", { adreca: "s", lloguer: "n" }, Q, tok("@V | max_by(.lloguer) | {adreca: .adreca, lloguer: .lloguer}"));
  add("Quin va ser l'últim pis que vam veure?", { adreca: "s" }, Q, tok(`[@V[] | select(.data <= "${DATE}")] | max_by(.data) | {adreca: .adreca}`));
  add("Propera visita a un pis", { adreca: "s", dia: "d" }, Q, tok(`[@V[] | select(.data >= "${DATE}")] | min_by(.data) | {adreca: .adreca, dia: .data}`));
  add("Què visitem demà?", { adreca: "s" }, Q, tok(one(t, [`.data == "2026-10-02"`], "{adreca: .adreca}")));
  add("Quants pisos veiem aquesta setmana?", { total: "i" }, Q, tok(cnt(t, [inr("data", "2026-09-28", "2026-10-04")])));
  add("Pisos visitats la setmana passada", { adreces: "a" }, Q, tok(lst(t, [inr("data", "2026-09-21", "2026-09-27")], "adreca", "adreces")));
  add("Total de lloguers dels pisos de la setmana que ve", { euros: "n" }, Q, tok(sum(t, [inr("data", "2026-10-05", "2026-10-11")], "lloguer", "euros")));
  add("Quants pisos tenim i a quant surten de mitjana?", { total: "i", lloguer_mitja: "n" }, Q, tok(`{total: (@V | length), lloguer_mitja: ([@V[] | .lloguer] | add / length)}`));
  add("Quin és el pis més barat i qui hi va?", { adreca: "s", persones: "a" }, Q, tok("@V | min_by(.lloguer) | {adreca: .adreca, persones: .qui_hi_va}"));
  add("Quants pisos veu la Marta i quantes claus té?", { pisos: "i", claus: "i" }, [V, K], tok(`{pisos: ([@V[] | ${sel(anyp("qui_hi_va", "marta"))}] | length), claus: ([@K[] | ${sel(anyp("qui_les_te", "marta"))}] | length)}`));
  add("Quin pis té la comunitat més cara?", { adreca: "s" }, [], null);
}

// ================= Pintura i bricolatge =================
{
  const t = "B", Q = [B];
  add("Qui s'encarrega de segellar la banyera?", { qui: "s" }, Q, tok(one(t, [has("feina", "banyera")], "{qui: .qui_ho_fa}")));
  add("Per quan hem de tenir pintat el rebedor?", { dia: "d" }, Q, tok(one(t, [has("feina", "pintar el rebedor")], "{dia: .data_limit}")));
  add("Cost del material per canviar l'aixeta", { euros: "n" }, Q, tok(one(t, [has("feina", "aixeta")], "{euros: .cost_material}")));
  add("Ja està arreglada la persiana?", { feta: "b" }, Q, tok(one(t, [has("feina", "persiana")], "{feta: .fet}")));
  add("A quina habitació va el paper de paret?", { habitacio: "s" }, Q, tok(one(t, [has("feina", "paper de paret")], "{habitacio: .habitacio}")));
  add("Responsable de muntar l'estanteria", { qui: "s" }, Q, tok(one(t, [has("feina", "estanteria")], "{qui: .qui_ho_fa}")));
  add("Quant ens costarà el material per pintar el sostre del bany?", { euros: "n" }, Q, tok(one(t, [has("feina", "sostre")], "{euros: .cost_material}")));
  add("Quantes feines tenim apuntades?", { total: "i" }, Q, tok(cnt(t, null).replace("[@B[]]", "@B")));
  add("Nombre de feines pendents", { total: "i" }, Q, tok(cnt(t, [".fet == false"])));
  add("Quantes feines té el Jordi?", { total: "i" }, Q, tok(cnt(t, [eq("qui_ho_fa", "jordi")])));
  add("Quantes tasques són de pintar?", { total: "i" }, Q, tok(cnt(t, [has("feina", "pintar")])));
  add("Quant hem gastat en material de les feines ja fetes?", { euros: "n" }, Q, tok(sum(t, [".fet == true"], "cost_material", "euros")));
  add("Cost total del material de les feines pendents", { euros: "n" }, Q, tok(sum(t, [".fet == false"], "cost_material", "euros")));
  add("Quant gasta de mitjana la Marta en material?", { euros_mitjana: "n" }, Q, tok(avg(t, [eq("qui_ho_fa", "marta")], "cost_material", "euros_mitjana")));
  add("Quant material necessitem pel bany?", { euros: "n" }, Q, tok(sum(t, [eq("habitacio", "bany")], "cost_material", "euros")));
  add("Quines feines queden per fer?", { feines: "a" }, Q, tok(lst(t, [".fet == false"], "feina", "feines")));
  add("Feines assignades a la Núria", { feines: "a" }, Q, tok(lst(t, [eq("qui_ho_fa", "núria")], "feina", "feines")));
  add("Què hem de fer al rebedor?", { feines: "a" }, Q, tok(lst(t, [eq("habitacio", "rebedor")], "feina", "feines")));
  add("Feines amb menys de 30 euros de material", { feines: "a" }, Q, tok(lst(t, [".cost_material < 30"], "feina", "feines")));
  add("Quina és la feina que més material gasta?", { feina: "s", euros: "n" }, Q, tok("@B | max_by(.cost_material) | {feina: .feina, euros: .cost_material}"));
  add("Feina pendent amb la data límit més propera", { feina: "s", dia: "d" }, Q, tok(`[@B[] | select(.fet == false and .data_limit >= "${DATE}")] | min_by(.data_limit) | {feina: .feina, dia: .data_limit}`));
  add("I la feina més barata de material, quina és?", { feina: "s" }, Q, tok("@B | min_by(.cost_material) | {feina: .feina}"));
  add("Què s'ha de fer demà?", { feina: "s" }, Q, tok(one(t, [`.data_limit == "2026-10-02"`], "{feina: .feina}")));
  add("Quantes feines tenim aquesta setmana?", { total: "i" }, Q, tok(cnt(t, [inr("data_limit", "2026-09-28", "2026-10-04")])));
  add("Feines per a la setmana que ve", { feines: "a" }, Q, tok(lst(t, [inr("data_limit", "2026-10-05", "2026-10-11")], "feina", "feines")));
  add("Cost del material de les feines amb data límit dels últims 7 dies", { euros: "n" }, Q, tok(sum(t, [inr("data_limit", "2026-09-25", "2026-10-01")], "cost_material", "euros")));
  add("Quantes feines queden i quant material ens cal?", { pendents: "i", euros: "n" }, Q, tok(`{pendents: ([@B[] | ${sel(".fet == false")}] | length), euros: (([@B[] | ${sel(".fet == false")} | .cost_material] | add) // 0)}`));
  add("Qui ha de pintar el sostre del bany i per quan?", { qui: "s", dia: "d" }, Q, tok(one(t, [has("feina", "sostre")], "{qui: .qui_ho_fa, dia: .data_limit}")));
  add("Quant ha pagat el Jordi en eines i quant material necessiten les seves feines?", { euros_eines: "n", euros_material: "n" }, [E, B], tok(`{euros_eines: (([@E[] | ${sel(eq("comprador", "jordi"))} | .euros] | add) // 0), euros_material: (([@B[] | ${sel(eq("qui_ho_fa", "jordi"))} | .cost_material] | add) // 0)}`));
  add("Quantes hores trigarem a pintar el rebedor?", { hores: "n" }, [], null);
}

// ================= Compres d'eines =================
{
  const t = "E", Q = [E];
  add("Quant va costar el trepant?", { euros: "n" }, Q, tok(one(t, [has("eina", "trepant")], "{euros: .euros}")));
  add("On vam comprar l'escala?", { botiga: "s" }, Q, tok(one(t, [has("eina", "escala")], "{botiga: .botiga}")));
  add("Qui va comprar el nivell làser", { qui: "s" }, Q, tok(one(t, [has("eina", "nivell")], "{qui: .comprador}")));
  add("Quin dia vam comprar la serra?", { dia: "d" }, Q, tok(one(t, [has("eina", "serra")], "{dia: .data}")));
  add("Preu de l'eina anomenada alicates", { euros: "n" }, Q, tok(one(t, [has("eina", "alicates")], "{euros: .euros}")));
  add("A quina botiga va anar el Jordi a buscar els cargols?", { botiga: "s" }, Q, tok(one(t, [has("eina", "cargols")], "{botiga: .botiga}")));
  add("Quant ens va costar la maleta d'eines?", { euros: "n" }, Q, tok(one(t, [has("eina", "maleta")], "{euros: .euros}")));
  add("Quantes eines hem comprat en total?", { total: "i" }, Q, tok(cnt(t, null).replace("[@E[]]", "@E")));
  add("Nombre de compres fetes al Bauhaus", { total: "i" }, Q, tok(cnt(t, [eq("botiga", "bauhaus")])));
  add("Quantes coses ha comprat la Núria?", { total: "i" }, Q, tok(cnt(t, [eq("comprador", "núria")])));
  add("Nombre de compres de més de 20 euros", { total: "i" }, Q, tok(cnt(t, [".euros > 20"])));
  add("Total d'euros pagats per la Marta", { euros: "n" }, Q, tok(sum(t, [eq("comprador", "marta")], "euros", "euros")));
  add("Quant hem gastat entre tots en eines?", { euros: "n" }, Q, tok(`{euros: (([@E[] | .euros] | add) // 0)}`));
  add("De mitjana, quant costa cada compra del Jordi?", { euros_mitjana: "n" }, Q, tok(avg(t, [eq("comprador", "jordi")], "euros", "euros_mitjana")));
  add("Quant hem deixat a Leroy Merlin?", { euros: "n" }, Q, tok(sum(t, [eq("botiga", "leroy merlin")], "euros", "euros")));
  add("Què ha comprat el Jordi?", { eines: "a" }, Q, tok(lst(t, [eq("comprador", "jordi")], "eina", "eines")));
  add("Eines comprades per menys de 15 euros", { eines: "a" }, Q, tok(lst(t, [".euros < 15"], "eina", "eines")));
  add("Quines eines vam agafar a la ferreteria Soler?", { eines: "a" }, Q, tok(lst(t, [has("botiga", "soler")], "eina", "eines")));
  add("Botigues on ha comprat la Marta", { botigues: "a" }, Q, tok(`{botigues: ([@E[] | ${sel(eq("comprador", "marta"))} | .botiga] | unique)}`));
  add("Quina és l'eina més cara que tenim?", { eina: "s", euros: "n" }, Q, tok("@E | max_by(.euros) | {eina: .eina, euros: .euros}"));
  add("Què és el més barat que hem comprat?", { eina: "s" }, Q, tok("@E | min_by(.euros) | {eina: .eina}"));
  add("Última compra registrada", { eina: "s", dia: "d" }, Q, tok(`[@E[] | select(.data <= "${DATE}")] | max_by(.data) | {eina: .eina, dia: .data}`));
  add("Què vam comprar ahir?", { eina: "s" }, Q, tok(one(t, [`.data == "2026-09-30"`], "{eina: .eina}")));
  add("Total d'euros gastats aquesta setmana", { euros: "n" }, Q, tok(sum(t, [inr("data", "2026-09-28", "2026-10-04")], "euros", "euros")));
  add("Quantes compres vam fer la setmana passada?", { total: "i" }, Q, tok(cnt(t, [inr("data", "2026-09-21", "2026-09-27")])));
  add("Eines comprades els últims 7 dies", { eines: "a" }, Q, tok(lst(t, [inr("data", "2026-09-25", "2026-10-01")], "eina", "eines")));
  add("Quina és l'eina més cara i qui la va comprar?", { eina: "s", qui: "s" }, Q, tok("@E | max_by(.euros) | {eina: .eina, qui: .comprador}"));
  add("Quantes compres hi ha i quant s'ha pagat en total?", { total: "i", euros: "n" }, Q, tok(`{total: (@E | length), euros: ([@E[] | .euros] | add)}`));
  add("Quantes eines ha comprat la Núria i quantes feines té assignades?", { eines_comprades: "i", feines: "i" }, [E, B], tok(`{eines_comprades: ([@E[] | ${sel(eq("comprador", "núria"))}] | length), feines: ([@B[] | ${sel(eq("qui_ho_fa", "núria"))}] | length)}`));
  add("Quines eines ens ha donat més problemes?", { eina: "s" }, [], null);
}

// ================= Testos de plantes =================
{
  const t = "T", Q = [T];
  add("Quan es va regar el ficus per última vegada?", { dia: "d" }, Q, tok(one(t, [has("planta", "ficus")], "{dia: .ultim_rec}")));
  add("On és el cactus?", { lloc: "s" }, Q, tok(one(t, [has("planta", "cactus")], "{lloc: .ubicacio}")));
  add("Mida del test de la monstera", { centimetres: "i" }, Q, tok(one(t, [has("planta", "monstera")], "{centimetres: .mida_cm}")));
  add("Qui té cura del romaní?", { qui: "s" }, Q, tok(one(t, [has("planta", "romaní")], "{qui: .cuidador}")));
  add("Quan trasplantem l'aloe vera?", { dia: "d" }, Q, tok(one(t, [has("planta", "aloe")], "{dia: .proper_trasplantament}")));
  add("On tenim les falgueres?", { lloc: "s" }, Q, tok(one(t, [has("planta", "falguer")], "{lloc: .ubicacio}")));
  add("De quina mida és el test de l'alfàbrega?", { centimetres: "i" }, Q, tok(one(t, [has("planta", "alfàbrega")], "{centimetres: .mida_cm}")));
  add("Quants testos tenim?", { total: "i" }, Q, tok(cnt(t, null).replace("[@T[]]", "@T")));
  add("Nombre de plantes al balcó", { total: "i" }, Q, tok(cnt(t, [eq("ubicacio", "balcó")])));
  add("Quantes plantes cuida la Laia?", { total: "i" }, Q, tok(cnt(t, [eq("cuidador", "laia")])));
  add("Testos de més de 25 cm, quants hi ha?", { total: "i" }, Q, tok(cnt(t, [".mida_cm > 25"])));
  add("Quina és la mida mitjana dels testos?", { centimetres_mitjana: "n" }, Q, tok(avg(t, null, "mida_cm", "centimetres_mitjana")));
  add("Suma dels centímetres dels testos del menjador", { centimetres: "i" }, Q, tok(sum(t, [eq("ubicacio", "menjador")], "mida_cm", "centimetres")));
  add("Quina mida mitjana tenen els testos de la Carme?", { centimetres_mitjana: "n" }, Q, tok(avg(t, [eq("cuidador", "carme")], "mida_cm", "centimetres_mitjana")));
  add("Quants centímetres fan en total els testos del Pere?", { centimetres: "i" }, Q, tok(sum(t, [eq("cuidador", "pere")], "mida_cm", "centimetres")));
  add("Quines plantes hi ha al bany?", { plantes: "a" }, Q, tok(lst(t, [eq("ubicacio", "bany")], "planta", "plantes")));
  add("Plantes cuidades pel Pere", { plantes: "a" }, Q, tok(lst(t, [eq("cuidador", "pere")], "planta", "plantes")));
  add("Quines plantes hem de trasplantar a l'octubre?", { plantes: "a" }, Q, tok(lst(t, [inr("proper_trasplantament", "2026-10-01", "2026-10-31")], "planta", "plantes")));
  add("Plantes amb el test de menys de 20 cm", { plantes: "a" }, Q, tok(lst(t, [".mida_cm < 20"], "planta", "plantes")));
  add("Quina és la planta amb el test més gran?", { planta: "s", centimetres: "i" }, Q, tok("@T | max_by(.mida_cm) | {planta: .planta, centimetres: .mida_cm}"));
  add("Propera planta a trasplantar", { planta: "s", dia: "d" }, Q, tok(`[@T[] | select(.proper_trasplantament >= "${DATE}")] | min_by(.proper_trasplantament) | {planta: .planta, dia: .proper_trasplantament}`));
  add("Quina planta fa més temps que no es rega?", { planta: "s" }, Q, tok("@T | min_by(.ultim_rec) | {planta: .planta}"));
  add("Què s'ha regat avui?", { planta: "s" }, Q, tok(one(t, [`.ultim_rec == "${DATE}"`], "{planta: .planta}")));
  add("Quines plantes es van regar ahir?", { plantes: "a" }, Q, tok(lst(t, [`.ultim_rec == "2026-09-30"`], "planta", "plantes")));
  add("Plantes per trasplantar aquesta setmana", { plantes: "a" }, Q, tok(lst(t, [inr("proper_trasplantament", "2026-09-28", "2026-10-04")], "planta", "plantes")));
  add("Nombre de plantes regades els últims 7 dies", { total: "i" }, Q, tok(cnt(t, [inr("ultim_rec", "2026-09-25", "2026-10-01")])));
  add("Quina planta és la més gran i qui la cuida?", { planta: "s", qui: "s" }, Q, tok("@T | max_by(.mida_cm) | {planta: .planta, qui: .cuidador}"));
  add("Quantes plantes hi ha al balcó i quant fa la més gran?", { total: "i", centimetres: "i" }, Q, tok(`{total: ([@T[] | ${sel(eq("ubicacio", "balcó"))}] | length), centimetres: ([@T[] | ${sel(eq("ubicacio", "balcó"))}] | max_by(.mida_cm) | .mida_cm)}`));
  add("Quantes plantes hi ha al balcó i quants productes de neteja hi guardem?", { plantes: "i", productes: "i" }, [T, N], tok(`{plantes: ([@T[] | ${sel(eq("ubicacio", "balcó"))}] | length), productes: ([@N[] | ${sel(eq("on_es_guarda", "balcó"))}] | length)}`));
  add("Quanta aigua necessita la monstera cada setmana?", { litres: "n" }, [], null);
}

// ================= Productes de neteja =================
{
  const t = "N", Q = [N];
  add("Quantes unitats de lleixiu ens queden?", { unitats: "i" }, Q, tok(one(t, [has("producte", "lleixiu")], "{unitats: .unitats}")));
  add("On guardem el netejavidres?", { lloc: "s" }, Q, tok(one(t, [has("producte", "netejavidres")], "{lloc: .on_es_guarda}")));
  add("Preu del suavitzant", { euros: "n" }, Q, tok(one(t, [has("producte", "suavitzant")], "{euros: .preu_unitat}")));
  add("Quan vam comprar l'últim detergent?", { dia: "d" }, Q, tok(one(t, [has("producte", "detergent")], "{dia: .ultima_compra}")));
  add("Cal comprar rentavaixelles?", { cal_comprar: "b" }, Q, tok(one(t, [has("producte", "rentavaixelles")], "{cal_comprar: .cal_comprar}")));
  add("Lloc on hi ha el salfumant", { lloc: "s" }, Q, tok(one(t, [has("producte", "salfumant")], "{lloc: .on_es_guarda}")));
  add("Quant val un paquet d'esponges?", { euros: "n" }, Q, tok(one(t, [has("producte", "esponges")], "{euros: .preu_unitat}")));
  add("Quants productes diferents tenim?", { total: "i" }, Q, tok(cnt(t, null).replace("[@N[]]", "@N")));
  add("Nombre de productes que cal comprar", { total: "i" }, Q, tok(cnt(t, [".cal_comprar == true"])));
  add("Quants productes hi ha a la cuina?", { total: "i" }, Q, tok(cnt(t, [eq("on_es_guarda", "cuina")])));
  add("Nombre de productes sense cap unitat", { total: "i" }, Q, tok(cnt(t, [".unitats == 0"])));
  add("Quantes unitats hi ha en total?", { unitats: "i" }, Q, tok(`{unitats: (([@N[] | .unitats] | add) // 0)}`));
  add("Unitats guardades al balcó", { unitats: "i" }, Q, tok(sum(t, [eq("on_es_guarda", "balcó")], "unitats", "unitats")));
  add("Quin és el preu mitjà dels productes?", { euros_mitjana: "n" }, Q, tok(avg(t, null, "preu_unitat", "euros_mitjana")));
  add("Quantes unitats tenim a la cuina?", { unitats: "i" }, Q, tok(sum(t, [eq("on_es_guarda", "cuina")], "unitats", "unitats")));
  add("Què hem de comprar?", { productes: "a" }, Q, tok(lst(t, [".cal_comprar == true"], "producte", "productes")));
  add("Productes guardats al traster", { productes: "a" }, Q, tok(lst(t, [eq("on_es_guarda", "traster")], "producte", "productes")));
  add("Quins productes valen més de 3 euros?", { productes: "a" }, Q, tok(lst(t, [".preu_unitat > 3"], "producte", "productes")));
  add("Productes de què només queda una unitat", { productes: "a" }, Q, tok(lst(t, [".unitats == 1"], "producte", "productes")));
  add("De què tenim més unitats?", { producte: "s", unitats: "i" }, Q, tok("@N | max_by(.unitats) | {producte: .producte, unitats: .unitats}"));
  add("Producte més car", { producte: "s", euros: "n" }, Q, tok("@N | max_by(.preu_unitat) | {producte: .producte, euros: .preu_unitat}"));
  add("Què vam comprar per última vegada?", { producte: "s" }, Q, tok(`[@N[] | select(.ultima_compra <= "${DATE}")] | max_by(.ultima_compra) | {producte: .producte}`));
  add("Què vam comprar ahir?", { producte: "s" }, Q, tok(one(t, [`.ultima_compra == "2026-09-30"`], "{producte: .producte}")));
  add("Productes comprats aquesta setmana", { productes: "a" }, Q, tok(lst(t, [inr("ultima_compra", "2026-09-28", "2026-10-04")], "producte", "productes")));
  add("Quantes coses vam comprar la setmana passada?", { total: "i" }, Q, tok(cnt(t, [inr("ultima_compra", "2026-09-21", "2026-09-27")])));
  add("Productes comprats els últims 7 dies", { productes: "a" }, Q, tok(lst(t, [inr("ultima_compra", "2026-09-25", "2026-10-01")], "producte", "productes")));
  add("Quants productes hi ha al bany i quantes unitats sumen?", { productes: "i", unitats: "i" }, Q, tok(`{productes: ([@N[] | ${sel(eq("on_es_guarda", "bany"))}] | length), unitats: (([@N[] | ${sel(eq("on_es_guarda", "bany"))} | .unitats] | add) // 0)}`));
  add("Quin és el producte més barat i on és?", { producte: "s", lloc: "s" }, Q, tok("@N | min_by(.preu_unitat) | {producte: .producte, lloc: .on_es_guarda}"));
  add("Quants productes hi ha a la cuina i quantes plantes hi ha a la cuina?", { productes: "i", plantes: "i" }, [N, T], tok(`{productes: ([@N[] | ${sel(eq("on_es_guarda", "cuina"))}] | length), plantes: ([@T[] | ${sel(eq("ubicacio", "cuina"))}] | length)}`));
  add("Quan caduca el suavitzant?", { dia: "d" }, [], null);
}

// ================= Còpies de claus =================
{
  const t = "K", Q = [K];
  add("Quant va costar copiar la clau del traster?", { euros: "n" }, Q, tok(one(t, [has("clau", "traster")], "{euros: .euros}")));
  add("Qui té la clau del garatge?", { persones: "a" }, Q, tok(one(t, [has("clau", "garatge")], "{persones: .qui_les_te}")));
  add("Quantes còpies es van fer de la clau del portal", { copies: "i" }, Q, tok(one(t, [has("clau", "portal")], "{copies: .copies}")));
  add("On vam fer la clau de la bústia?", { lloc: "s" }, Q, tok(one(t, [has("clau", "bústia")], "{lloc: .lloc}")));
  add("Quin dia vam copiar la del cotxe?", { dia: "d" }, Q, tok(one(t, [has("clau", "cotxe")], "{dia: .data_copia}")));
  add("Botiga on es va copiar la clau de la casa del poble", { lloc: "s" }, Q, tok(one(t, [has("clau", "poble")], "{lloc: .lloc}")));
  add("Quant va costar la clau de la casa de la platja?", { euros: "n" }, Q, tok(one(t, [has("clau", "platja")], "{euros: .euros}")));
  add("Quantes claus hem copiat?", { total: "i" }, Q, tok(cnt(t, null).replace("[@K[]]", "@K")));
  add("Nombre de claus que té la Laia", { total: "i" }, Q, tok(cnt(t, [anyp("qui_les_te", "laia")])));
  add("Quantes claus hem fet a Clau Express?", { total: "i" }, Q, tok(cnt(t, [eq("lloc", "clau express")])));
  add("Nombre de claus que només té una persona", { total: "i" }, Q, tok(cnt(t, ["(.qui_les_te | length) == 1"])));
  add("Quantes còpies hem fet en total?", { copies: "i" }, Q, tok(`{copies: (([@K[] | .copies] | add) // 0)}`));
  add("Total d'euros gastats en còpies a Ferreteria Soler", { euros: "n" }, Q, tok(sum(t, [eq("lloc", "ferreteria soler")], "euros", "euros")));
  add("Quant ens ha costat de mitjana cada clau?", { euros_mitjana: "n" }, Q, tok(avg(t, null, "euros", "euros_mitjana")));
  add("Quant hem gastat en les claus que té el Pau?", { euros: "n" }, Q, tok(sum(t, [anyp("qui_les_te", "pau")], "euros", "euros")));
  add("Quines claus té la Marta?", { claus: "a" }, Q, tok(lst(t, [anyp("qui_les_te", "marta")], "clau", "claus")));
  add("Claus copiades a Ferreteria Soler", { claus: "a" }, Q, tok(lst(t, [eq("lloc", "ferreteria soler")], "clau", "claus")));
  add("Quines claus tenim en més de dues còpies?", { claus: "a" }, Q, tok(lst(t, [".copies > 2"], "clau", "claus")));
  add("Claus que han costat més de 8 euros", { claus: "a" }, Q, tok(lst(t, [".euros > 8"], "clau", "claus")));
  add("Quina clau ens va costar més?", { clau: "s", euros: "n" }, Q, tok("@K | max_by(.euros) | {clau: .clau, euros: .euros}"));
  add("Última còpia feta", { clau: "s" }, Q, tok(`[@K[] | select(.data_copia <= "${DATE}")] | max_by(.data_copia) | {clau: .clau}`));
  add("Quina és la clau més barata?", { clau: "s", euros: "n" }, Q, tok("@K | min_by(.euros) | {clau: .clau, euros: .euros}"));
  add("Quina clau vam copiar avui?", { clau: "s" }, Q, tok(one(t, [`.data_copia == "${DATE}"`], "{clau: .clau}")));
  add("Quantes claus vam fer aquesta setmana?", { total: "i" }, Q, tok(cnt(t, [inr("data_copia", "2026-09-28", "2026-10-04")])));
  add("Euros pagats en còpies els últims 7 dies", { euros: "n" }, Q, tok(sum(t, [inr("data_copia", "2026-09-25", "2026-10-01")], "euros", "euros")));
  add("Quines claus vam copiar la setmana passada?", { claus: "a" }, Q, tok(lst(t, [inr("data_copia", "2026-09-21", "2026-09-27")], "clau", "claus")));
  add("Quina clau ens va costar més i on la vam fer?", { clau: "s", lloc: "s" }, Q, tok("@K | max_by(.euros) | {clau: .clau, lloc: .lloc}"));
  add("Quantes claus té el Pau i quantes còpies sumen?", { claus: "i", copies: "i" }, Q, tok(`{claus: ([@K[] | ${sel(anyp("qui_les_te", "pau"))}] | length), copies: (([@K[] | ${sel(anyp("qui_les_te", "pau"))} | .copies] | add) // 0)}`));
  add("Quantes claus té el Pau i a quants pisos va a veure?", { claus: "i", pisos: "i" }, [K, V], tok(`{claus: ([@K[] | ${sel(anyp("qui_les_te", "pau"))}] | length), pisos: ([@V[] | ${sel(anyp("qui_hi_va", "pau"))}] | length)}`));
  add("Qui va perdre la clau del cotxe?", { qui: "s" }, [], null);
}

// ---- assemble
const typeOf = { s: { type: "string" }, n: { type: "number" }, i: { type: "integer" }, b: { type: "boolean" }, a: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" } };
const examples = ex.map(e => ({
  question: e.q,
  schema: { type: "object", properties: Object.fromEntries(Object.entries(e.sch).map(([k, v]) => [k, typeOf[v]])), required: Object.keys(e.sch) },
  queries: e.queries,
  filter: e.filter,
}));

// ---- verify
let dropped = 0; const kept = [];
examples.forEach((x, idx) => {
  if (x.filter === null) { kept.push(x); console.log(`#${idx} UNANSWERABLE ${x.question}`); return; }
  const input = {}; x.queries.forEach(q => input[q] = data[q]);
  const r = spawnSync("jq", ["-c", x.filter], { input: JSON.stringify(input), encoding: "utf8" });
  let ok = r.status === 0;
  let out = r.stdout.trim();
  if (ok) {
    try {
      const o = JSON.parse(out);
      const keys = Object.keys(x.schema.properties).sort().join();
      if (Object.keys(o).sort().join() !== keys) ok = false;
      if (Object.values(o).some(v => v === null || (Array.isArray(v) && false))) ok = false;
    } catch (e) { ok = false; }
  }
  console.log(`#${idx} ${ok ? "OK " : "BAD"} ${x.question} => ${out} ${r.stderr.trim()}`);
  if (ok) kept.push(x); else dropped++;
});
console.log("kept", kept.length, "dropped", dropped);
const out = {
  date: DATE,
  tools: tools.map(([name, q]) => ({ name, queries: [{ name: q, description: desc[q], records: data[q] }] })),
  examples: kept,
};
fs.writeFileSync(__dirname + "/t31.json", JSON.stringify(out, null, 1));
