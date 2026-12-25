const fs = require("fs");
const { spawnSync } = require("child_process");
const DATE = "2026-11-04";
const OUT = __dirname + "/t51.json";

const Q = {};
const descr = {};
const tools = [];
function tool(name, queries) {
  tools.push({ name, queries: queries.map(([n, d, r]) => { Q[n] = r; return { name: n, description: d, records: r }; }) });
}
const rec = (keys, rows) => rows.map(r => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

// ---------- tools ----------
tool("Animals de la granja", [["animals",
  "Torna els animals de la granja amb el nom, l'espècie, el pes en quilos, l'edat en mesos, si tenen les vacunes al dia i la data de l'última desparasitació.",
  rec(["nom", "especie", "pes_kg", "edat_mesos", "vacunat", "ultima_desparasitacio"], [
    ["Moreneta", "cabra", 47.5, 60, false, "2026-09-28"],
    ["Cuca", "gallina", 2.1, 18, true, "2026-10-12"],
    ["Pepa", "gallina", 1.9, 30, true, "2026-10-12"],
    ["Grisa", "gallina", 2.3, 12, false, "2026-10-19"],
    ["Nuvolet", "ovella", 61.0, 36, true, "2026-10-21"],
    ["Pipo", "conill", 3.2, 10, false, "2026-10-30"],
    ["Tona", "ovella", 58.5, 72, true, "2026-11-01"],
    ["Ramon", "gall", 3.4, 24, true, "2026-11-02"],
    ["Blanca", "cabra", 52.0, 48, true, "2026-11-03"],
    ["Floquet", "conill", 2.8, 8, true, "2026-11-04"],
  ])]]);

tool("Compres de pinso", [["compres_pinso",
  "Torna les compres de pinso amb la data de lliurament (algunes encara són futures), el proveïdor, el tipus de pinso, els sacs, els euros i si ja s'ha pagat.",
  rec(["data", "proveidor", "tipus", "sacs", "euros", "pagat"], [
    ["2026-09-29", "Cooperativa d'Agramunt", "gallines", 10, 112.5, true],
    ["2026-10-03", "Pinsos Sala", "conills", 6, 51.0, true],
    ["2026-10-08", "Cooperativa d'Agramunt", "cabres", 8, 128.0, true],
    ["2026-10-15", "Pinsos Sala", "ovelles", 12, 168.0, true],
    ["2026-10-22", "Agroteca Vic", "gallines", 8, 94.4, true],
    ["2026-10-28", "Pinsos Sala", "conills", 5, 44.5, false],
    ["2026-11-02", "Cooperativa d'Agramunt", "cabres", 10, 160.0, false],
    ["2026-11-04", "Agroteca Vic", "gallines", 6, 72.0, true],
    ["2026-11-06", "Pinsos Sala", "ovelles", 10, 145.0, false],
    ["2026-11-11", "Agroteca Vic", "conills", 4, 38.0, false],
    ["2026-11-25", "Cooperativa d'Agramunt", "gallines", 12, 135.0, false],
  ])]]);

tool("Ous i llet", [
  ["ous", "Torna les recollides d'ous amb la data, el galliner, els ous recollits, els ous trencats i qui els ha recollit.",
    rec(["data", "galliner", "ous", "trencats", "recollit_per"], [
      ["2026-10-07", "Galliner gran", 22, 2, "Jordi"],
      ["2026-10-12", "Galliner petit", 6, 0, "Jordi"],
      ["2026-10-19", "Galliner gran", 20, 1, "Marta"],
      ["2026-10-26", "Galliner gran", 18, 1, "Jordi"],
      ["2026-10-28", "Galliner petit", 7, 0, "Marta"],
      ["2026-10-30", "Galliner gran", 21, 2, "Jordi"],
      ["2026-11-01", "Galliner gran", 16, 0, "Sílvia"],
      ["2026-11-02", "Galliner petit", 9, 1, "Marta"],
      ["2026-11-03", "Galliner gran", 19, 3, "Jordi"],
      ["2026-11-04", "Galliner petit", 8, 0, "Sílvia"],
    ])],
  ["llet", "Torna les munyides amb la data, la cabra, els litres de llet i qui l'ha munyida.",
    rec(["data", "cabra", "litres", "munyit_per"], [
      ["2026-10-14", "Blanca", 2.8, "Jordi"],
      ["2026-10-20", "Moreneta", 2.0, "Sílvia"],
      ["2026-10-28", "Blanca", 2.5, "Jordi"],
      ["2026-10-28", "Moreneta", 1.8, "Jordi"],
      ["2026-10-31", "Blanca", 2.6, "Núria"],
      ["2026-11-02", "Blanca", 2.5, "Jordi"],
      ["2026-11-02", "Moreneta", 1.7, "Sílvia"],
      ["2026-11-03", "Blanca", 2.7, "Núria"],
      ["2026-11-03", "Moreneta", 1.9, "Núria"],
      ["2026-11-04", "Blanca", 2.2, "Jordi"],
    ])]]);

tool("Visites al veterinari", [["visites_vet",
  "Torna les visites al veterinari, fetes i previstes, amb la data, l'animal, el motiu, els euros que costen, els minuts que duren i si són urgents.",
  rec(["data", "animal", "motiu", "euros", "minuts", "urgent"], [
    ["2026-09-30", "Moreneta", "Cop a la pota", 65.0, 40, true],
    ["2026-10-06", "Cuca", "Vacuna", 12.0, 15, false],
    ["2026-10-06", "Pepa", "Vacuna", 12.0, 10, false],
    ["2026-10-14", "Nuvolet", "Revisió de peülles", 30.0, 25, false],
    ["2026-10-23", "Pipo", "Diarrea", 48.5, 35, true],
    ["2026-10-25", "Pepa", "Ou travat", 38.0, 25, true],
    ["2026-10-29", "Grisa", "Ull inflamat", 55.0, 30, true],
    ["2026-11-03", "Blanca", "Revisió de mamelles", 40.0, 45, false],
    ["2026-11-04", "Pipo", "Revisió de la diarrea", 20.0, 20, false],
    ["2026-11-05", "Floquet", "Vacuna", 15.0, 20, false],
    ["2026-11-10", "Tona", "Esquilada i revisió", 70.0, 90, false],
    ["2026-11-20", "Ramon", "Control d'esperó", 52.0, 30, false],
  ])]]);

tool("Vendes al mercat", [["vendes_mercat",
  "Torna les parades al mercat, fetes i previstes, amb la data, el mercat, el producte, les unitats venudes, els euros i si ja s'han cobrat.",
  rec(["data", "mercat", "producte", "unitats", "euros", "cobrat"], [
    ["2026-09-26", "Vic", "Dotzenes d'ous", 12, 42.0, true],
    ["2026-10-03", "Manresa", "Formatges tendres", 8, 64.0, true],
    ["2026-10-10", "Vic", "Dotzenes d'ous", 15, 52.5, true],
    ["2026-10-17", "Solsona", "Pots de mel", 10, 80.0, true],
    ["2026-10-24", "Vic", "Formatges tendres", 9, 72.0, true],
    ["2026-10-31", "Manresa", "Dotzenes d'ous", 14, 49.0, false],
    ["2026-11-02", "Vic", "Pots de mel", 6, 48.0, true],
    ["2026-11-03", "Solsona", "Formatges tendres", 7, 56.0, false],
    ["2026-11-04", "Vic", "Dotzenes d'ous", 10, 35.0, true],
    ["2026-11-07", "Manresa", "Formatges tendres", 10, 80.0, false],
    ["2026-11-14", "Vic", "Pots de mel", 12, 96.0, false],
    ["2026-11-21", "Solsona", "Dotzenes d'ous", 16, 56.0, false],
  ])]]);

tool("Tanques i reparacions", [["reparacions",
  "Torna les feines de tanques i reparacions, fetes i previstes, amb la data, la tasca, qui hi participa, les hores, els euros de material i si ja estan acabades.",
  rec(["data", "tasca", "qui", "hores", "euros", "acabada"], [
    ["2026-09-28", "Canviar pals de la tanca de les ovelles", ["Jordi", "Núria"], 6, 84.0, true],
    ["2026-10-05", "Arreglar la porta del galliner", ["Marta"], 2.5, 18.5, true],
    ["2026-10-11", "Posar filferro nou a la tanca dels conills", ["Jordi", "Sílvia"], 4, 63.0, true],
    ["2026-10-18", "Reparar el sostre del corral", ["Jordi", "Marta", "Núria"], 8, 210.0, true],
    ["2026-10-25", "Tapar forats de la tanca del prat", ["Núria"], 3, 22.0, true],
    ["2026-10-31", "Canviar el pany de la cleda", ["Marta"], 1.5, 27.5, true],
    ["2026-11-02", "Pintar els pals de la tanca del prat", ["Sílvia", "Núria"], 5, 38.0, true],
    ["2026-11-04", "Reforçar la tanca de les cabres", ["Jordi"], 3.5, 45.0, false],
    ["2026-11-07", "Posar pastor elèctric al prat", ["Jordi", "Marta"], 6, 140.0, false],
    ["2026-11-12", "Reparar l'abeurador de les ovelles", ["Núria"], 2, 35.0, false],
    ["2026-11-15", "Canviar la xarxa del galliner", ["Sílvia", "Marta", "Jordi"], 7, 120.0, false],
  ])]]);

// ---------- examples ----------
const examples = [];
const ex = (question, props, queries, filter) => examples.push({ question, props, queries, filter });
const no = (question, props) => examples.push({ question, props, queries: [], filter: null });

const WEEK = 'and .data >= "2026-11-02" and .data <= "2026-11-08"';
const NEXTWEEK = 'and .data >= "2026-11-09" and .data <= "2026-11-15"';
const LASTWEEK = 'and .data >= "2026-10-26" and .data <= "2026-11-01"';
const MONTH = 'and .data >= "2026-11-01" and .data <= "2026-11-30"';
const LASTMONTH = 'and .data >= "2026-10-01" and .data <= "2026-10-31"';
const L7 = 'and .data >= "2026-10-29" and .data <= "2026-11-04"';

// ===== Tool 1: animals =====
{
  const A = ["animals"];
  const D = "ultima_desparasitacio";
  const sp = (e) => `(.especie | ascii_downcase) == "${e}"`;
  ex("Quant pesa la Blanca?", { pes_kg: "n" }, A, 'first(.animals[] | select((.nom | ascii_downcase) == "blanca")) | {pes_kg: .pes_kg}');
  ex("De quina espècie és el Pipo?", { especie: "s" }, A, 'first(.animals[] | select((.nom | ascii_downcase) == "pipo")) | {especie: .especie}');
  ex("Quants mesos té la Tona?", { edat_mesos: "i" }, A, 'first(.animals[] | select((.nom | ascii_downcase) == "tona")) | {edat_mesos: .edat_mesos}');
  ex("La Moreneta està vacunada?", { vacunat: "b" }, A, 'first(.animals[] | select((.nom | ascii_downcase) == "moreneta")) | {vacunat: .vacunat}');
  ex("Quan vam desparasitar el Ramon l'última vegada?", { data: "d" }, A, 'first(.animals[] | select((.nom | ascii_downcase) == "ramon")) | {data: .ultima_desparasitacio}');
  ex("Quants animals tenim?", { total: "i" }, A, '{total: (.animals | length)}');
  ex("Quantes cabres hi ha?", { total: "i" }, A, `{total: ([.animals[] | select(${sp("cabra")})] | length)}`);
  ex("Quants animals encara no estan vacunats?", { total: "i" }, A, '{total: ([.animals[] | select(.vacunat | not)] | length)}');
  ex("Quants animals no són gallines?", { total: "i" }, A, `{total: ([.animals[] | select(${sp("gallina")} | not)] | length)}`);
  ex("Quants quilos fan els conills tots junts?", { quilos: "n" }, A, `{quilos: (([.animals[] | select(${sp("conill")}) | .pes_kg] | add) // 0)}`);
  ex("Quant pesen les cabres plegades?", { quilos: "n" }, A, `{quilos: (([.animals[] | select(${sp("cabra")}) | .pes_kg] | add) // 0)}`);
  ex("Quina edat mitjana en mesos tenen les gallines?", { mesos: "n" }, A, `{mesos: ([.animals[] | select(${sp("gallina")}) | .edat_mesos] | add / length)}`);
  ex("Quants quilos sumen les ovelles?", { quilos: "n" }, A, `{quilos: (([.animals[] | select(${sp("ovella")}) | .pes_kg] | add) // 0)}`);
  ex("Quins animals no estan vacunats?", { noms: "l" }, A, '{noms: [.animals[] | select(.vacunat | not) | .nom]}');
  ex("Com es diuen les gallines?", { noms: "l" }, A, `{noms: [.animals[] | select(${sp("gallina")}) | .nom]}`);
  ex("Quins animals passen dels 50 quilos?", { noms: "l" }, A, '{noms: [.animals[] | select(.pes_kg > 50) | .nom]}');
  ex("Quines classes d'animals tenim?", { especies: "l" }, A, '{especies: ([.animals[] | .especie] | unique)}');
  ex("Quin és l'animal més pesat i quant pesa?", { nom: "s", pes_kg: "n" }, A, '.animals | max_by(.pes_kg) | {nom: .nom, pes_kg: .pes_kg}');
  ex("Qui és el més jove de la colla?", { nom: "s" }, A, '.animals | min_by(.edat_mesos) | {nom: .nom}');
  ex("Quin animal fa més temps que no el desparasitem?", { nom: "s" }, A, '.animals | min_by(.ultima_desparasitacio) | {nom: .nom}');
  ex("Quants animals hem desparasitat aquesta setmana?", { total: "i" }, A, `{total: ([.animals[] | select(.${D} >= "2026-11-02" and .${D} <= "2026-11-08")] | length)}`);
  ex("Quants en vam desparasitar la setmana passada?", { total: "i" }, A, `{total: ([.animals[] | select(.${D} >= "2026-10-26" and .${D} <= "2026-11-01")] | length)}`);
  ex("Quants quilos pesen els animals que hem desparasitat aquest mes?", { quilos: "n" }, A, `{quilos: (([.animals[] | select(.${D} >= "2026-11-01" and .${D} <= "2026-11-30") | .pes_kg] | add) // 0)}`);
  ex("Quin animal vam desparasitar ahir?", { nom: "s" }, A, `first(.animals[] | select(.${D} == "2026-11-03")) | {nom: .nom}`);
  ex("Quants animals hem desparasitat els últims 7 dies?", { total: "i" }, A, `{total: ([.animals[] | select(.${D} >= "2026-10-29" and .${D} <= "2026-11-04")] | length)}`);
  ex("Quin animal fa més temps que no es desparasita i de quin dia és?", { nom: "s", data: "d" }, A, '.animals | min_by(.ultima_desparasitacio) | {nom: .nom, data: .ultima_desparasitacio}');
  ex("Quants animals hi ha i quants estan vacunats?", { total: "i", vacunats: "i" }, A, '{total: (.animals | length), vacunats: ([.animals[] | select(.vacunat)] | length)}');
  ex("Quantes gallines tenim i quants sacs de pinso de gallines hem comprat?", { gallines: "i", sacs: "i" }, ["animals", "compres_pinso"],
    `{gallines: ([.animals[] | select(${sp("gallina")})] | length), sacs: (([.compres_pinso[] | select((.tipus | ascii_downcase) == "gallines") | .sacs] | add) // 0)}`);
  no("De quin color és la Pepa?", { color: "s" });
  no("Quant val la Blanca?", { euros: "n" });
}

// ===== Tool 2: compres_pinso =====
{
  const C = ["compres_pinso"];
  const pr = (p) => `(.proveidor | ascii_downcase) == "${p}"`;
  const ti = (t) => `(.tipus | ascii_downcase) == "${t}"`;
  ex("Quant va costar la compra del 2 de novembre?", { euros: "n" }, C, 'first(.compres_pinso[] | select(.data == "2026-11-02")) | {euros: .euros}');
  ex("Qui ens ven el pinso de les cabres?", { proveidor: "s" }, C, `first(.compres_pinso[] | select(${ti("cabres")})) | {proveidor: .proveidor}`);
  ex("Quants sacs ens arriben l'11 de novembre?", { sacs: "i" }, C, 'first(.compres_pinso[] | select(.data == "2026-11-11")) | {sacs: .sacs}');
  ex("Ja hem pagat el pinso d'ovelles del dia 6?", { pagat: "b" }, C, 'first(.compres_pinso[] | select(.data == "2026-11-06")) | {pagat: .pagat}');
  no("Quants quilos pesa cada sac de pinso?", { quilos: "n" });
  ex("Qui ens porta el pinso el 25 de novembre?", { proveidor: "s" }, C, 'first(.compres_pinso[] | select(.data == "2026-11-25")) | {proveidor: .proveidor}');
  ex("Quantes compres de pinso tenim apuntades?", { total: "i" }, C, '{total: (.compres_pinso | length)}');
  ex("Quantes compres encara no s'han pagat?", { total: "i" }, C, '{total: ([.compres_pinso[] | select(.pagat | not)] | length)}');
  ex("Quantes vegades hem comprat a Pinsos Sala?", { total: "i" }, C, `{total: ([.compres_pinso[] | select(${pr("pinsos sala")})] | length)}`);
  ex("Quantes compres no són de gallines?", { total: "i" }, C, `{total: ([.compres_pinso[] | select(${ti("gallines")} | not)] | length)}`);
  ex("Quant devem encara de pinso?", { euros: "n" }, C, '{euros: (([.compres_pinso[] | select(.pagat | not) | .euros] | add) // 0)}');
  ex("Quants sacs de conill hem demanat?", { sacs: "i" }, C, `{sacs: (([.compres_pinso[] | select(${ti("conills")}) | .sacs] | add) // 0)}`);
  ex("Quant ens han cobrat els de Pinsos Sala plegats?", { euros: "n" }, C, `{euros: (([.compres_pinso[] | select(${pr("pinsos sala")}) | .euros] | add) // 0)}`);
  ex("Quant ens costa de mitjana una compra de pinso de cabres?", { euros: "n" }, C, `{euros: ([.compres_pinso[] | select(${ti("cabres")}) | .euros] | add / length)}`);
  ex("Quines compres falten per pagar?", { dies: "l" }, C, '{dies: [.compres_pinso[] | select(.pagat | not) | .data]}');
  ex("A qui comprem el pinso?", { proveidors: "l" }, C, '{proveidors: ([.compres_pinso[] | .proveidor] | unique)}');
  ex("Què comprem a l'Agroteca?", { tipus: "l" }, C, '{tipus: ([.compres_pinso[] | select(.proveidor | ascii_downcase | contains("agroteca")) | .tipus] | unique)}');
  ex("Quines compres passen dels 100 euros?", { dies: "l" }, C, '{dies: [.compres_pinso[] | select(.euros > 100) | .data]}');
  ex("Quina és la compra més cara i amb quin proveïdor?", { proveidor: "s", euros: "n" }, C, '.compres_pinso | max_by(.euros) | {proveidor: .proveidor, euros: .euros}');
  ex("Quan vam comprar pinso de cabres l'última vegada?", { data: "d" }, C, `[.compres_pinso[] | select(${ti("cabres")} and .data <= "2026-11-04")] | max_by(.data) | {data: .data}`);
  ex("Quina és la propera comanda que encara no hem pagat?", { data: "d", proveidor: "s" }, C, '[.compres_pinso[] | select((.pagat | not) and .data >= "2026-11-04")] | min_by(.data) | {data: .data, proveidor: .proveidor}');
  ex("Quants sacs vam comprar la setmana passada?", { sacs: "i" }, C, `{sacs: (([.compres_pinso[] | select(true ${LASTWEEK}) | .sacs] | add) // 0)}`);
  ex("Quant sumen les compres d'aquesta setmana?", { euros: "n" }, C, `{euros: (([.compres_pinso[] | select(true ${WEEK}) | .euros] | add) // 0)}`);
  ex("Quantes compres arriben la setmana que ve?", { total: "i" }, C, `{total: ([.compres_pinso[] | select(true ${NEXTWEEK})] | length)}`);
  ex("Quant ens costarà el pinso d'aquest mes?", { euros: "n" }, C, `{euros: (([.compres_pinso[] | select(true ${MONTH}) | .euros] | add) // 0)}`);
  ex("Quants euros vam gastar en pinso el mes passat?", { euros: "n" }, C, `{euros: (([.compres_pinso[] | select(true ${LASTMONTH}) | .euros] | add) // 0)}`);
  ex("Quantes compres tenim i a quant puja tot plegat?", { total: "i", euros: "n" }, C, '{total: (.compres_pinso | length), euros: ([.compres_pinso[] | .euros] | add)}');
  ex("Quina compra va costar menys i de quin dia és?", { euros: "n", data: "d" }, C, '.compres_pinso | min_by(.euros) | {euros: .euros, data: .data}');
  ex("Quant hem pagat en pinso i quant hem cobrat al mercat?", { pagat: "n", cobrat: "n" }, ["compres_pinso", "vendes_mercat"],
    '{pagat: (([.compres_pinso[] | select(.pagat) | .euros] | add) // 0), cobrat: (([.vendes_mercat[] | select(.cobrat) | .euros] | add) // 0)}');
  no("Quin pinso és el que més agrada a les cabres?", { tipus: "s" });
}

// ===== Tool 3: ous + llet =====
{
  const O = ["ous"], Lq = ["llet"];
  const qui = (n) => `(.recollit_per | ascii_downcase) == "${n}"`;
  const mun = (n) => `(.munyit_per | ascii_downcase) == "${n}"`;
  const cab = (n) => `(.cabra | ascii_downcase) == "${n}"`;
  ex("Quants ous va recollir el Jordi ahir?", { ous: "i" }, O, `first(.ous[] | select(.data == "2026-11-03" and ${qui("jordi")})) | {ous: .ous}`);
  ex("Quants litres va donar la Moreneta el 2 de novembre?", { litres: "n" }, Lq, `first(.llet[] | select(.data == "2026-11-02" and ${cab("moreneta")})) | {litres: .litres}`);
  ex("Qui va munyir la Blanca el 31 d'octubre?", { qui: "s" }, Lq, `first(.llet[] | select(.data == "2026-10-31" and ${cab("blanca")})) | {qui: .munyit_per}`);
  ex("Quants ous es van trencar el 3 de novembre?", { trencats: "i" }, O, 'first(.ous[] | select(.data == "2026-11-03")) | {trencats: .trencats}');
  ex("De quin galliner eren els 16 ous de l'1 de novembre?", { galliner: "s" }, O, 'first(.ous[] | select(.data == "2026-11-01")) | {galliner: .galliner}');
  ex("Quantes vegades hem munyit la Blanca?", { total: "i" }, Lq, `{total: ([.llet[] | select(${cab("blanca")})] | length)}`);
  ex("Quants dies hem apuntat ous?", { total: "i" }, O, '{total: (.ous | length)}');
  ex("Quants dies no s'ha trencat cap ou?", { total: "i" }, O, '{total: ([.ous[] | select(.trencats == 0)] | length)}');
  ex("Quantes vegades ha munyit algú que no sigui en Jordi?", { total: "i" }, Lq, `{total: ([.llet[] | select(${mun("jordi")} | not)] | length)}`);
  ex("Quants litres de llet n'hem tret de la Blanca?", { litres: "n" }, Lq, `{litres: (([.llet[] | select(${cab("blanca")}) | .litres] | add) // 0)}`);
  ex("Quants ous n'hem recollit en total?", { ous: "i" }, O, '{ous: ([.ous[] | .ous] | add)}');
  ex("Quants ous han recollit entre la Marta i la Sílvia?", { ous: "i" }, O, `{ous: (([.ous[] | select(${qui("marta")} or ${qui("sílvia")}) | .ous] | add) // 0)}`);
  ex("Quants ous s'han trencat en total?", { trencats: "i" }, O, '{trencats: ([.ous[] | .trencats] | add)}');
  ex("Qui ha munyit les cabres?", { persones: "l" }, Lq, '{persones: ([.llet[] | .munyit_per] | unique)}');
  ex("Quines cabres tenim?", { noms: "l" }, Lq, '{noms: ([.llet[] | .cabra] | unique)}');
  ex("Quins dies hem recollit més de 18 ous?", { dies: "l" }, O, '{dies: [.ous[] | select(.ous > 18) | .data]}');
  ex("Quins dies no s'ha trencat cap ou?", { dies: "l" }, O, '{dies: [.ous[] | select(.trencats == 0) | .data]}');
  ex("Quin dia vam recollir menys ous?", { data: "d" }, O, '.ous | min_by(.ous) | {data: .data}');
  ex("Quina és la munyida més fluixa?", { data: "d" }, Lq, '.llet | min_by(.litres) | {data: .data}');
  ex("En quin galliner es van trencar ous per última vegada?", { galliner: "s" }, O, '[.ous[] | select(.trencats > 0 and .data <= "2026-11-04")] | max_by(.data) | {galliner: .galliner}');
  ex("Quants ous hem recollit aquesta setmana?", { ous: "i" }, O, `{ous: (([.ous[] | select(true ${WEEK}) | .ous] | add) // 0)}`);
  ex("Quants litres de llet vam treure la setmana passada?", { litres: "n" }, Lq, `{litres: (([.llet[] | select(true ${LASTWEEK}) | .litres] | add) // 0)}`);
  ex("Quantes munyides hem fet els últims 7 dies?", { total: "i" }, Lq, `{total: ([.llet[] | select(true ${L7})] | length)}`);
  ex("Quants ous es van trencar el mes passat?", { trencats: "i" }, O, `{trencats: (([.ous[] | select(true ${LASTMONTH}) | .trencats] | add) // 0)}`);
  ex("Quants ous hem recollit avui?", { ous: "i" }, O, '{ous: (([.ous[] | select(.data == "2026-11-04") | .ous] | add) // 0)}');
  ex("Quants ous hem recollit i quants se n'han trencat?", { recollits: "i", trencats: "i" }, O, '{recollits: ([.ous[] | .ous] | add), trencats: ([.ous[] | .trencats] | add)}');
  ex("Quina és la millor recollida d'ous i qui la va fer?", { ous: "i", qui: "s" }, O, '.ous | max_by(.ous) | {ous: .ous, qui: .recollit_per}');
  ex("Quants ous i quants litres de llet hem tret aquesta setmana?", { ous: "i", litres: "n" }, ["ous", "llet"],
    `{ous: (([.ous[] | select(true ${WEEK}) | .ous] | add) // 0), litres: (([.llet[] | select(true ${WEEK}) | .litres] | add) // 0)}`);
  no("Quant val la dotzena d'ous?", { euros: "n" });
  no("Quants pollets han nascut?", { pollets: "i" });
}

// ===== Tool 4: visites_vet =====
{
  const V = ["visites_vet"];
  const an = (n) => `(.animal | ascii_downcase) == "${n}"`;
  const vac = '(.motiu | ascii_downcase | contains("vacuna"))';
  ex("Quant va costar la visita de la Moreneta?", { euros: "n" }, V, `first(.visites_vet[] | select(${an("moreneta")})) | {euros: .euros}`);
  ex("Què li passava a la Grisa?", { motiu: "s" }, V, `first(.visites_vet[] | select(${an("grisa")})) | {motiu: .motiu}`);
  ex("Quan toca vacunar el Floquet?", { data: "d" }, V, `first(.visites_vet[] | select(${an("floquet")})) | {data: .data}`);
  ex("Quant dura la visita de la Tona?", { minuts: "i" }, V, `first(.visites_vet[] | select(${an("tona")})) | {minuts: .minuts}`);
  no("Quina medicina li van receptar a la Grisa?", { medicina: "s" });
  ex("Quant va costar la visita del Nuvolet?", { euros: "n" }, V, `first(.visites_vet[] | select(${an("nuvolet")})) | {euros: .euros}`);
  ex("Quantes visites tenim apuntades?", { total: "i" }, V, '{total: (.visites_vet | length)}');
  ex("Quantes visites han estat urgents?", { total: "i" }, V, '{total: ([.visites_vet[] | select(.urgent)] | length)}');
  ex("Quantes visites no eren urgents?", { total: "i" }, V, '{total: ([.visites_vet[] | select(.urgent | not)] | length)}');
  ex("Quantes visites no són de vacuna?", { total: "i" }, V, `{total: ([.visites_vet[] | select(${vac} | not)] | length)}`);
  ex("Quants euros sumen els urgents?", { euros: "n" }, V, '{euros: (([.visites_vet[] | select(.urgent) | .euros] | add) // 0)}');
  ex("Quant ens costen les vacunes?", { euros: "n" }, V, `{euros: (([.visites_vet[] | select(${vac}) | .euros] | add) // 0)}`);
  ex("Quants minuts hem passat al veterinari en total?", { minuts: "i" }, V, '{minuts: ([.visites_vet[] | .minuts] | add)}');
  ex("Quants euros costa de mitjana una visita urgent?", { euros: "n" }, V, '{euros: ([.visites_vet[] | select(.urgent) | .euros] | add / length)}');
  ex("Quins animals han anat d'urgència?", { animals: "l" }, V, '{animals: [.visites_vet[] | select(.urgent) | .animal]}');
  ex("Quins animals tenen visites que no són urgents?", { animals: "l" }, V, '{animals: [.visites_vet[] | select(.urgent | not) | .animal]}');
  ex("Quines visites duren més de mitja hora?", { animals: "l" }, V, '{animals: [.visites_vet[] | select(.minuts > 30) | .animal]}');
  ex("A quins animals els toca vacuna?", { animals: "l" }, V, `{animals: [.visites_vet[] | select(${vac}) | .animal]}`);
  ex("Quina visita ens ha sortit més cara?", { animal: "s" }, V, '.visites_vet | max_by(.euros) | {animal: .animal}');
  ex("Quin animal va tenir la visita més curta?", { animal: "s" }, V, '.visites_vet | min_by(.minuts) | {animal: .animal}');
  ex("A qui toca anar al veterinari després d'avui?", { animal: "s" }, V, '[.visites_vet[] | select(.data > "2026-11-04")] | min_by(.data) | {animal: .animal}');
  ex("Quantes visites tenim aquesta setmana?", { total: "i" }, V, `{total: ([.visites_vet[] | select(true ${WEEK})] | length)}`);
  ex("Quant ens costarà el veterinari la setmana que ve?", { euros: "n" }, V, `{euros: (([.visites_vet[] | select(true ${NEXTWEEK}) | .euros] | add) // 0)}`);
  ex("Quantes visites urgents hi va haver la setmana passada?", { total: "i" }, V, `{total: ([.visites_vet[] | select(.urgent ${LASTWEEK})] | length)}`);
  ex("Quants euros ens ha costat el veterinari el mes passat?", { euros: "n" }, V, `{euros: (([.visites_vet[] | select(true ${LASTMONTH}) | .euros] | add) // 0)}`);
  ex("Ha anat algú al veterinari avui?", { ha_anat: "b" }, V, '{ha_anat: any(.visites_vet[]; .data == "2026-11-04")}');
  ex("Quina és la visita més llarga i de quin animal?", { animal: "s", minuts: "i" }, V, '.visites_vet | max_by(.minuts) | {animal: .animal, minuts: .minuts}');
  ex("Quantes visites tenim i quant sumen en euros?", { total: "i", euros: "n" }, V, '{total: (.visites_vet | length), euros: ([.visites_vet[] | .euros] | add)}');
  ex("Quantes visites tenim aquesta setmana i quants animals no estan vacunats?", { visites: "i", animals: "i" }, ["visites_vet", "animals"],
    `{visites: ([.visites_vet[] | select(true ${WEEK})] | length), animals: ([.animals[] | select(.vacunat | not)] | length)}`);
  no("Com es diu el veterinari?", { nom: "s" });
}

// ===== Tool 5: vendes_mercat =====
{
  const M = ["vendes_mercat"];
  const me = (m) => `(.mercat | ascii_downcase) == "${m}"`;
  const ous = '(.producte | ascii_downcase | contains("ous"))';
  ex("Quant vam fer a Solsona el 17 d'octubre?", { euros: "n" }, M, 'first(.vendes_mercat[] | select(.data == "2026-10-17")) | {euros: .euros}');
  ex("Què vam vendre a Manresa el 31 d'octubre?", { producte: "s" }, M, 'first(.vendes_mercat[] | select(.data == "2026-10-31")) | {producte: .producte}');
  ex("Ja ens han pagat el que vam portar el 3 de novembre?", { cobrat: "b" }, M, 'first(.vendes_mercat[] | select(.data == "2026-11-03")) | {cobrat: .cobrat}');
  ex("On anem el 14 de novembre?", { mercat: "s" }, M, 'first(.vendes_mercat[] | select(.data == "2026-11-14")) | {mercat: .mercat}');
  ex("Quants pots de mel vam vendre el 2 de novembre?", { unitats: "i" }, M, 'first(.vendes_mercat[] | select(.data == "2026-11-02")) | {unitats: .unitats}');
  ex("Quants dies de mercat tenim apuntats?", { total: "i" }, M, '{total: (.vendes_mercat | length)}');
  ex("En quantes vendes encara no ens han pagat?", { total: "i" }, M, '{total: ([.vendes_mercat[] | select(.cobrat | not)] | length)}');
  ex("Quantes vegades hem anat a Vic?", { total: "i" }, M, `{total: ([.vendes_mercat[] | select(${me("vic")} and .data <= "2026-11-04")] | length)}`);
  ex("Quantes vendes no són d'ous?", { total: "i" }, M, `{total: ([.vendes_mercat[] | select(${ous} | not)] | length)}`);
  ex("Quants diners ens deuen encara?", { euros: "n" }, M, '{euros: (([.vendes_mercat[] | select(.cobrat | not) | .euros] | add) // 0)}');
  ex("Quants formatges hem venut?", { unitats: "i" }, M, '{unitats: (([.vendes_mercat[] | select(.producte | ascii_downcase | contains("formatge")) | select(.data <= "2026-11-04") | .unitats] | add) // 0)}');
  ex("Quants euros hem cobrat a Vic?", { euros: "n" }, M, `{euros: (([.vendes_mercat[] | select(${me("vic")} and .cobrat) | .euros] | add) // 0)}`);
  ex("Quants euros fem de mitjana cada vegada?", { euros: "n" }, M, '{euros: ([.vendes_mercat[] | .euros] | add / length)}');
  ex("En quins mercats venem?", { mercats: "l" }, M, '{mercats: ([.vendes_mercat[] | .mercat] | unique)}');
  ex("Quines vendes falten per cobrar?", { dies: "l" }, M, '{dies: [.vendes_mercat[] | select(.cobrat | not) | .data]}');
  ex("Què hem venut que no siguin ous?", { productes: "l" }, M, `{productes: ([.vendes_mercat[] | select(${ous} | not) | .producte] | unique)}`);
  ex("Quins dies hem fet més de 70 euros?", { dies: "l" }, M, '{dies: [.vendes_mercat[] | select(.euros > 70) | .data]}');
  ex("Quin mercat ens ha donat la venda més grossa?", { mercat: "s" }, M, '.vendes_mercat | max_by(.euros) | {mercat: .mercat}');
  ex("Quin dia vam fer menys diners?", { data: "d" }, M, '.vendes_mercat | min_by(.euros) | {data: .data}');
  ex("Quin va ser l'últim dia que vam vendre mel?", { data: "d" }, M, '[.vendes_mercat[] | select(.producte | ascii_downcase | contains("mel")) | select(.data <= "2026-11-04")] | max_by(.data) | {data: .data}');
  ex("Quant hem cobrat aquesta setmana?", { euros: "n" }, M, `{euros: (([.vendes_mercat[] | select(.cobrat ${WEEK}) | .euros] | add) // 0)}`);
  ex("Quantes parades tenim la setmana que ve?", { total: "i" }, M, `{total: ([.vendes_mercat[] | select(true ${NEXTWEEK})] | length)}`);
  ex("Quants euros vam fer la setmana passada?", { euros: "n" }, M, `{euros: (([.vendes_mercat[] | select(true ${LASTWEEK}) | .euros] | add) // 0)}`);
  ex("Quants diners ens han de pagar aquest mes?", { euros: "n" }, M, `{euros: (([.vendes_mercat[] | select((.cobrat | not) ${MONTH}) | .euros] | add) // 0)}`);
  ex("Quantes vendes vam fer el mes passat?", { total: "i" }, M, `{total: ([.vendes_mercat[] | select(true ${LASTMONTH})] | length)}`);
  ex("Quina és la venda més gran i de quin dia?", { euros: "n", data: "d" }, M, '.vendes_mercat | max_by(.euros) | {euros: .euros, data: .data}');
  ex("Quina és la propera parada després d'avui i a quin mercat?", { data: "d", mercat: "s" }, M, '[.vendes_mercat[] | select(.data > "2026-11-04")] | min_by(.data) | {data: .data, mercat: .mercat}');
  ex("Quantes dotzenes d'ous hem venut aquest mes i quants ous hem recollit?", { dotzenes: "i", ous: "i" }, ["vendes_mercat", "ous"],
    `{dotzenes: (([.vendes_mercat[] | select(${ous} and .data >= "2026-11-01" and .data <= "2026-11-04") | .unitats] | add) // 0), ous: (([.ous[] | select(true ${MONTH}) | .ous] | add) // 0)}`);
  no("Quants clients ens han comprat?", { clients: "i" });
  no("Quant ens costa llogar la parada?", { euros: "n" });
}

// ===== Tool 6: reparacions =====
{
  const R = ["reparacions"];
  const ta = (w) => `(.tasca | ascii_downcase | contains("${w}"))`;
  const pe = (n) => `any(.qui[]; ascii_downcase == "${n}")`;
  ex("Quant va costar el material del sostre del corral?", { euros: "n" }, R, `first(.reparacions[] | select(${ta("sostre")})) | {euros: .euros}`);
  ex("Qui va canviar el pany?", { qui: "l" }, R, `first(.reparacions[] | select(${ta("pany")})) | {qui: .qui}`);
  ex("Quantes hores van fer falta per la porta del galliner?", { hores: "n" }, R, `first(.reparacions[] | select(${ta("porta")})) | {hores: .hores}`);
  ex("Quan toca posar el pastor elèctric?", { data: "d" }, R, `first(.reparacions[] | select(${ta("pastor")})) | {data: .data}`);
  no("Quants metres de tanca hem arreglat?", { metres: "n" });
  ex("Qui anirà a reforçar la tanca de les cabres?", { qui: "l" }, R, `first(.reparacions[] | select(${ta("cabres")})) | {qui: .qui}`);
  ex("Quantes feines hi ha apuntades?", { total: "i" }, R, '{total: (.reparacions | length)}');
  ex("Quantes feines falten per fer?", { total: "i" }, R, '{total: ([.reparacions[] | select(.acabada | not)] | length)}');
  ex("En quantes feines ha participat la Núria?", { total: "i" }, R, `{total: ([.reparacions[] | select(${pe("núria")})] | length)}`);
  ex("Quantes feines no tenen res a veure amb el prat?", { total: "i" }, R, `{total: ([.reparacions[] | select(${ta("prat")} | not)] | length)}`);
  ex("Quantes hores portem treballades?", { hores: "n" }, R, '{hores: (([.reparacions[] | select(.acabada) | .hores] | add) // 0)}');
  ex("Quant ens costarà el que queda per fer?", { euros: "n" }, R, '{euros: (([.reparacions[] | select(.acabada | not) | .euros] | add) // 0)}');
  ex("Quantes hores de feina té apuntades en Jordi?", { hores: "n" }, R, `{hores: (([.reparacions[] | select(${pe("jordi")}) | .hores] | add) // 0)}`);
  ex("Quant val tot el material de les tanques?", { euros: "n" }, R, `{euros: (([.reparacions[] | select(${ta("tanca")}) | .euros] | add) // 0)}`);
  ex("Què em queda per fer?", { tasques: "l" }, R, '{tasques: [.reparacions[] | select(.acabada | not) | .tasca]}');
  ex("Qui ha participat en les feines del galliner?", { persones: "l" }, R, `{persones: ([.reparacions[] | select(${ta("galliner")}) | .qui] | add | unique)}`);
  ex("Quines feines duren menys de 3 hores?", { tasques: "l" }, R, '{tasques: [.reparacions[] | select(.hores < 3) | .tasca]}');
  ex("Quines feines no porta en Jordi?", { tasques: "l" }, R, `{tasques: [.reparacions[] | select(${pe("jordi")} | not) | .tasca]}`);
  ex("Quina feina ha gastat més material?", { tasca: "s" }, R, '.reparacions | max_by(.euros) | {tasca: .tasca}');
  ex("Quina és la feina més curta?", { tasca: "s" }, R, '.reparacions | min_by(.hores) | {tasca: .tasca}');
  ex("Quina va ser l'última feina acabada?", { tasca: "s" }, R, '[.reparacions[] | select(.acabada and .data <= "2026-11-04")] | max_by(.data) | {tasca: .tasca}');
  ex("Quantes hores treballarem aquesta setmana?", { hores: "n" }, R, `{hores: (([.reparacions[] | select(true ${WEEK}) | .hores] | add) // 0)}`);
  ex("Quantes feines tenim la setmana que ve?", { total: "i" }, R, `{total: ([.reparacions[] | select(true ${NEXTWEEK})] | length)}`);
  ex("Quants euros vam gastar la setmana passada?", { euros: "n" }, R, `{euros: (([.reparacions[] | select(true ${LASTWEEK}) | .euros] | add) // 0)}`);
  ex("Quantes hores de feina tenim aquest mes?", { hores: "n" }, R, `{hores: (([.reparacions[] | select(true ${MONTH}) | .hores] | add) // 0)}`);
  ex("Què fem avui?", { tasca: "s" }, R, 'first(.reparacions[] | select(.data == "2026-11-04")) | {tasca: .tasca}');
  ex("Quina és la feina més cara i quant ha costat?", { tasca: "s", euros: "n" }, R, '.reparacions | max_by(.euros) | {tasca: .tasca, euros: .euros}');
  ex("Quina feina ve després d'avui i qui hi anirà?", { tasca: "s", qui: "l" }, R, '[.reparacions[] | select(.data > "2026-11-04")] | min_by(.data) | {tasca: .tasca, qui: .qui}');
  ex("Quant hem gastat el mes passat en reparacions i en veterinari?", { reparacions: "n", veterinari: "n" }, ["reparacions", "visites_vet"],
    `{reparacions: (([.reparacions[] | select(true ${LASTMONTH}) | .euros] | add) // 0), veterinari: (([.visites_vet[] | select(true ${LASTMONTH}) | .euros] | add) // 0)}`);
  no("Quant cobra el paleta per hora?", { euros: "n" });
}

// ---------- build + verify ----------
const typeSchema = (t) => ({
  n: { type: "number" }, i: { type: "integer" }, s: { type: "string" }, b: { type: "boolean" },
  l: { type: "array", items: { type: "string" } }, d: { type: "string", description: "AAAA-MM-DD" },
}[t]);
let dropped = 0;
const kept = [];
const perTool = [];
for (const e of examples) {
  const schema = { type: "object", properties: Object.fromEntries(Object.entries(e.props).map(([k, t]) => [k, typeSchema(t)])), required: Object.keys(e.props) };
  const item = { question: e.question, schema, queries: e.queries, filter: e.filter };
  let status = "ok", out = "";
  if (e.filter !== null) {
    const input = Object.fromEntries(e.queries.map(q => [q, Q[q]]));
    const r = spawnSync("jq", ["-c", e.filter], { input: JSON.stringify(input), encoding: "utf8" });
    if (r.status !== 0) status = "FAIL " + r.stderr;
    else {
      out = r.stdout.trim();
      try {
        const o = JSON.parse(out);
        const keys = Object.keys(o).sort().join(), want = Object.keys(e.props).sort().join();
        if (typeof o !== "object" || Array.isArray(o) || keys !== want) status = "KEYS " + out;
        for (const [k, t] of Object.entries(e.props)) {
          const v = o[k];
          const okType = v !== null && ({ n: typeof v === "number", i: Number.isInteger(v), s: typeof v === "string", b: typeof v === "boolean", l: Array.isArray(v) && v.every(x => typeof x === "string"), d: typeof v === "string" && /^\d{4}-\d\d-\d\d$/.test(v) }[t]);
          if (!okType) status = "TYPE " + k + " " + out;
        }
      } catch (err) { status = "PARSE " + out; }
    }
  }
  console.log(`${status === "ok" ? "" : "!! "}${e.question} => ${e.filter === null ? "null" : out}${status === "ok" ? "" : " [" + status + "]"}`);
  if (status === "ok") kept.push(item); else dropped++;
}
fs.writeFileSync(OUT, JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log(`done ${kept.length} dropped ${dropped}`);
