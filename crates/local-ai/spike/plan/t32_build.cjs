const fs = require("fs");
const { execFileSync } = require("child_process");
const DATE = "2027-04-29";

const R = (keys, rows) => rows.map((r) => Object.fromEntries(keys.map((k, i) => [k, r[i]])));

const sessions = R(["assignatura", "tema", "data", "hores", "qui", "amb"], [
  ["Matemàtiques", "Derivades", "2027-04-20", 2, "Laia", ["Pau"]],
  ["Matemàtiques", "Integrals", "2027-04-27", 3, "Laia", ["Pau", "Marta"]],
  ["Història", "Guerra Civil", "2027-04-22", 1.5, "Pau", []],
  ["Història", "Franquisme", "2027-04-28", 2, "Pau", ["Laia"]],
  ["Física", "Cinemàtica", "2027-04-26", 2.5, "Marta", ["Pau"]],
  ["Física", "Òptica", "2027-05-03", 2, "Marta", []],
  ["Anglès", "Phrasal verbs", "2027-04-29", 1, "Laia", []],
  ["Química", "Enllaços", "2027-05-05", 3.5, "Pau", ["Marta", "Laia"]],
  ["Química", "Reaccions àcid-base", "2027-04-15", 2, "Marta", ["Laia"]],
  ["Anglès", "Writing", "2027-05-10", 1.5, "Pau", ["Marta"]],
]);
const tasques = R(["tasca", "responsable", "data_limit", "estat", "hores", "ajuda"], [
  ["Portada de la presentació", "Laia", "2027-04-30", "pendent", 2, ["Pau"]],
  ["Recerca bibliogràfica", "Pau", "2027-04-12", "fet", 5, []],
  ["Entrevistes al barri", "Marta", "2027-05-04", "en curs", 6, ["Laia", "Jordi"]],
  ["Gràfics de l'enquesta", "Jordi", "2027-04-27", "fet", 4, ["Marta"]],
  ["Introducció de l'informe", "Laia", "2027-04-22", "fet", 3, []],
  ["Conclusions", "Pau", "2027-05-07", "pendent", 3, ["Jordi"]],
  ["Bibliografia", "Marta", "2027-04-29", "en curs", 1.5, []],
  ["Assaig de l'exposició", "Jordi", "2027-05-12", "pendent", 2, ["Laia", "Pau", "Marta"]],
  ["Revisió ortogràfica", "Laia", "2027-05-02", "pendent", 1, []],
  ["Maquetació del document", "Jordi", "2027-04-25", "fet", 4, ["Pau"]],
]);
const prestecs = R(["titol", "tipus", "qui_ho_te", "data_retorn", "pagines", "renovat"], [
  ["La plaça del Diamant", "novel·la", "Marta", "2027-05-01", 256, true],
  ["Mecanoscrit del segon origen", "novel·la", "Pau", "2027-05-11", 192, false],
  ["Astèrix i els gots", "còmic", "Jordi", "2027-05-18", 48, false],
  ["Història de Catalunya", "text", "Laia", "2027-04-28", 420, true],
  ["El petit príncep", "infantil", "Marta", "2027-05-19", 96, false],
  ["Tintín al Tibet", "còmic", "Pau", "2027-04-26", 62, false],
  ["Solitud", "novel·la", "Laia", "2027-05-06", 384, false],
  ["Atles del món", "text", "Jordi", "2027-05-13", 320, true],
  ["Mil sols esplèndids", "novel·la", "Núria", "2027-05-20", 400, false],
  ["Matilda", "infantil", "Núria", "2027-04-29", 240, false],
]);
const candidatures = R(["empresa", "ciutat", "qui", "data_enviament", "estat", "sou_mensual"], [
  ["Hospital de Mataró", "Mataró", "Marta", "2027-04-02", "entrevista", 600],
  ["Cooperativa El Rec", "Girona", "Pau", "2027-04-08", "enviada", 450],
  ["Ajuntament de Vic", "Vic", "Laia", "2027-04-15", "acceptada", 700],
  ["Estudi Jardí", "Barcelona", "Jordi", "2027-04-21", "rebutjada", 500],
  ["Caixa del Vallès", "Sabadell", "Marta", "2027-04-26", "enviada", 650],
  ["Museu del Ter", "Manlleu", "Laia", "2027-04-28", "enviada", 400],
  ["Tallers Mas", "Igualada", "Pau", "2027-03-29", "rebutjada", 550],
  ["Agència Mar", "Tarragona", "Jordi", "2027-04-29", "enviada", 500],
  ["Biblioteca Central", "Lleida", "Marta", "2027-04-12", "rebutjada", 450],
  ["Clínica Montseny", "Granollers", "Laia", "2027-04-19", "entrevista", 800],
]);
const classes = R(["data", "alumne", "assistencia", "tema", "minuts_retard"], [
  ["2027-04-06", "Marta", "present", "Pretèrit", 0],
  ["2027-04-06", "Pau", "absent", "Pretèrit", 0],
  ["2027-04-13", "Marta", "present", "Vocabulari de viatges", 10],
  ["2027-04-13", "Pau", "present", "Vocabulari de viatges", 0],
  ["2027-04-20", "Marta", "justificada", "Condicional", 0],
  ["2027-04-20", "Pau", "present", "Condicional", 5],
  ["2027-04-22", "Marta", "present", "Conversa", 0],
  ["2027-04-22", "Pau", "absent", "Conversa", 0],
  ["2027-04-27", "Marta", "present", "Subjuntiu", 15],
  ["2027-04-27", "Pau", "present", "Subjuntiu", 0],
  ["2027-04-29", "Marta", "present", "Lectura", 0],
  ["2027-04-29", "Pau", "justificada", "Lectura", 0],
]);
const beques = R(["nom", "qui", "data_limit", "import_euros", "presentada", "documents"], [
  ["Beca de mobilitat Erasmus", "Marta", "2027-05-14", 1800, false, ["dni", "expedient", "carta"]],
  ["Ajut de llibres", "Pau", "2027-04-30", 300, false, ["dni", "factura"]],
  ["Beca general del Ministeri", "Laia", "2027-04-15", 2500, true, ["dni", "renda", "matrícula"]],
  ["Ajut de menjador", "Jordi", "2027-05-03", 600, false, ["dni", "renda"]],
  ["Beca de la Diputació", "Marta", "2027-04-20", 1200, true, ["dni", "expedient"]],
  ["Ajut de transport", "Pau", "2027-05-31", 450, false, ["targeta", "dni"]],
  ["Beca d'excel·lència", "Laia", "2027-05-07", 3000, false, ["expedient", "carta", "currículum"]],
  ["Ajut d'idiomes", "Pau", "2027-04-10", 700, true, ["dni", "certificat"]],
  ["Beca de recerca", "Jordi", "2027-06-05", 2000, false, ["currículum", "projecte"]],
  ["Ajut d'ordinador", "Núria", "2027-04-29", 800, false, ["factura", "dni"]],
]);

const tools = [
  ["Pla de revisió", "sessions_estudi", "Torna les sessions d'estudi per als exàmens: assignatura, tema, dia, hores, qui l'estudia i amb qui.", sessions],
  ["Treball en grup", "tasques_grup", "Torna les tasques del treball en grup: la tasca, el responsable, el dia límit, l'estat, les hores previstes i qui ajuda.", tasques],
  ["Biblioteca", "prestecs", "Torna els llibres en préstec: títol, tipus, qui el té, el dia de retorn, les pàgines i si s'ha renovat.", prestecs],
  ["Pràctiques", "candidatures", "Torna les candidatures de pràctiques: empresa, ciutat, qui l'ha enviada, el dia d'enviament, l'estat i el sou mensual.", candidatures],
  ["Curs d'idiomes", "classes", "Torna l'assistència a les classes del curs: el dia, l'alumne, si ha vingut, el tema i els minuts de retard.", classes],
  ["Beques", "beques", "Torna les beques i ajuts: nom, qui la demana, el dia límit, l'import en euros, si ja s'ha presentat i els documents que calen.", beques],
].map(([name, q, description, records]) => ({ name, queries: [{ name: q, description, records }] }));

const lo = (f, v) => `(.${f} | ascii_downcase) == "${v}"`;
const has = (f, v) => `(.${f} | ascii_downcase | contains("${v}"))`;
const sc = (props) => {
  const properties = {}, required = [];
  for (const [k, t] of Object.entries(props)) {
    properties[k] = t === "date" ? { type: "string", description: "AAAA-MM-DD" }
      : t === "list" ? { type: "array", items: { type: "string" } } : { type: t };
    required.push(k);
  }
  return { type: "object", properties, required };
};
const E = [];
const ex = (question, props, queries, filter) =>
  E.push({ question, schema: props ? sc(props) : null, queries, filter });
const un = (question, k, t) => E.push({ question, schema: sc({ [k]: t }), queries: [], filter: null });

// ---------- sessions_estudi
let q = ".sessions_estudi", Q = ["sessions_estudi"];
ex("Quantes hores va dedicar la Laia a Integrals?", { hores: "number" }, Q, `first(${q}[] | select(${has("tema", "integrals")})) | {hores: .hores}`);
ex("Qui s'estudia l'òptica?", { qui: "string" }, Q, `first(${q}[] | select(${has("tema", "ptica")})) | {qui: .qui}`);
ex("Quin dia toca el tema dels enllaços?", { data: "date" }, Q, `first(${q}[] | select(${has("tema", "enlla")})) | {data: .data}`);
ex("Amb qui va estudiar la Marta la cinemàtica?", { companys: "list" }, Q, `first(${q}[] | select(${has("tema", "cinem")})) | {companys: .amb}`);
ex("La Guerra Civil de quina assignatura és?", { assignatura: "string" }, Q, `first(${q}[] | select(${has("tema", "guerra civil")})) | {assignatura: .assignatura}`);
ex("Els phrasal verbs, quanta estona hi dediquem?", { hores: "number" }, Q, `first(${q}[] | select(${has("tema", "phrasal")})) | {hores: .hores}`);
ex("Quin dia va fer la Marta els àcid-base?", { dia: "date" }, Q, `first(${q}[] | select(${has("tema", "reaccions")})) | {dia: .data}`);
ex("Nombre de sessions d'estudi registrades", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Quantes sessions de Física tenim?", { sessions: "integer" }, Q, `{sessions: ([${q}[] | select(${lo("assignatura", "física")})] | length)}`);
ex("quantes vegades ha estudiat el Pau pel seu compte?", { vegades: "integer" }, Q, `{vegades: ([${q}[] | select(${lo("qui", "pau")})] | length)}`);
ex("En quantes sessions hi és el Pau acompanyant?", { sessions: "integer" }, Q, `{sessions: ([${q}[] | select(any(.amb[]; ascii_downcase == "pau"))] | length)}`);
ex("Total d'hores d'estudi de la Laia", { hores: "number" }, Q, `{hores: (([${q}[] | select(${lo("qui", "laia")}) | .hores] | add) // 0)}`);
ex("Quantes hores d'Història portem en total?", { hores: "number" }, Q, `{hores: (([${q}[] | select(${lo("assignatura", "història")}) | .hores] | add) // 0)}`);
ex("Mitjana d'hores per sessió", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | .hores] | add / length)}`);
ex("Hores de Química previstes a partir d'avui", { hores: "number" }, Q, `{hores: (([${q}[] | select(${lo("assignatura", "química")} and .data >= "${DATE}") | .hores] | add) // 0)}`);
ex("Quines assignatures estudia la Marta?", { assignatures: "list" }, Q, `{assignatures: ([${q}[] | select(${lo("qui", "marta")}) | .assignatura] | unique)}`);
ex("Temes de més de 2 hores", { temes: "list" }, Q, `{temes: [${q}[] | select(.hores > 2) | .tema]}`);
ex("Digues-me què ha estudiat el Pau", { temes: "list" }, Q, `{temes: [${q}[] | select(${lo("qui", "pau")}) | .tema]}`);
ex("quins dies toca anglès?", { dies: "list" }, Q, `{dies: [${q}[] | select(${lo("assignatura", "anglès")}) | .data]}`);
ex("Quina és la sessió més llarga i quant dura?", { tema: "string", hores: "number" }, Q, `${q} | max_by(.hores) | {tema: .tema, hores: .hores}`);
ex("quin tema ens ha portat menys temps?", { tema: "string" }, Q, `${q} | min_by(.hores) | {tema: .tema}`);
ex("Propera sessió d'estudi", { tema: "string", data: "date" }, Q, `[${q}[] | select(.data >= "${DATE}")] | min_by(.data) | {tema: .tema, data: .data}`);
ex("Què vam estudiar ahir?", { temes: "list" }, Q, `{temes: [${q}[] | select(.data == "2027-04-28") | .tema]}`);
ex("Hores d'estudi d'aquesta setmana", { hores: "number" }, Q, `{hores: (([${q}[] | select(.data >= "2027-04-26" and .data <= "2027-05-02") | .hores] | add) // 0)}`);
ex("Què tenim apuntat per la setmana que ve?", { temes: "list" }, Q, `{temes: [${q}[] | select(.data >= "2027-05-03" and .data <= "2027-05-09") | .tema]}`);
ex("Quantes sessions vam fer la setmana passada?", { sessions: "integer" }, Q, `{sessions: ([${q}[] | select(.data >= "2027-04-19" and .data <= "2027-04-25")] | length)}`);
ex("Quantes sessions té la Laia i quantes hores sumen?", { sessions: "integer", hores: "number" }, Q, `{sessions: ([${q}[] | select(${lo("qui", "laia")})] | length), hores: (([${q}[] | select(${lo("qui", "laia")}) | .hores] | add) // 0)}`);
ex("Qui porta els enllaços i quantes hores hi dediquem?", { qui: "string", hores: "number" }, Q, `first(${q}[] | select(${has("tema", "enlla")})) | {qui: .qui, hores: .hores}`);
ex("Quantes hores estudia la Laia i quantes tasques del treball li toquen?", { hores_estudi: "number", tasques: "integer" }, ["sessions_estudi", "tasques_grup"],
  `{hores_estudi: (([.sessions_estudi[] | select(${lo("qui", "laia")}) | .hores] | add) // 0), tasques: ([.tasques_grup[] | select(${lo("responsable", "laia")})] | length)}`);
un("Quina nota va treure la Laia a Matemàtiques?", "nota", "number");

// ---------- tasques_grup
q = ".tasques_grup"; Q = ["tasques_grup"];
ex("Responsable de la tasca d'entrevistes", { responsable: "string" }, Q, `first(${q}[] | select(${has("tasca", "entrevistes")})) | {responsable: .responsable}`);
ex("Per quan ha d'estar la bibliografia?", { data: "date" }, Q, `first(${q}[] | select(${has("tasca", "bibliografia")} and .estat == "en curs")) | {data: .data_limit}`);
ex("En quin punt està la portada?", { estat: "string" }, Q, `first(${q}[] | select(${has("tasca", "portada")})) | {estat: .estat}`);
ex("Qui ajuda amb l'assaig de l'exposició?", { ajudants: "list" }, Q, `first(${q}[] | select(${has("tasca", "assaig")})) | {ajudants: .ajuda}`);
ex("Quantes hores té previstes la maquetació?", { hores: "number" }, Q, `first(${q}[] | select(${has("tasca", "maquet")})) | {hores: .hores}`);
ex("Qui s'ocupa dels gràfics de l'enquesta?", { qui: "string" }, Q, `first(${q}[] | select(${has("tasca", "enquesta")})) | {qui: .responsable}`);
ex("La revisió ortogràfica ja està feta?", { feta: "boolean" }, Q, `first(${q}[] | select(${has("tasca", "revisi")})) | {feta: (.estat == "fet")}`);
ex("Quantes tasques té el treball?", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Nombre de tasques pendents", { pendents: "integer" }, Q, `{pendents: ([${q}[] | select(.estat == "pendent")] | length)}`);
ex("quantes tasques porta el Jordi?", { tasques: "integer" }, Q, `{tasques: ([${q}[] | select(${lo("responsable", "jordi")})] | length)}`);
ex("En quantes tasques dóna un cop de mà la Laia?", { tasques: "integer" }, Q, `{tasques: ([${q}[] | select(any(.ajuda[]; ascii_downcase == "laia"))] | length)}`);
ex("Hores totals de les tasques de la Marta", { hores: "number" }, Q, `{hores: (([${q}[] | select(${lo("responsable", "marta")}) | .hores] | add) // 0)}`);
ex("Quantes hores de feina ens queden encara?", { hores: "number" }, Q, `{hores: (([${q}[] | select(.estat != "fet") | .hores] | add) // 0)}`);
ex("Mitjana d'hores per tasca", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | .hores] | add / length)}`);
ex("Quantes hores sumen les tasques ja fetes?", { hores: "number" }, Q, `{hores: (([${q}[] | select(.estat == "fet") | .hores] | add) // 0)}`);
ex("Quines tasques té la Laia?", { tasques: "list" }, Q, `{tasques: [${q}[] | select(${lo("responsable", "laia")}) | .tasca]}`);
ex("Tasques en curs", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.estat == "en curs") | .tasca]}`);
ex("Qui té alguna tasca assignada?", { persones: "list" }, Q, `{persones: ([${q}[] | .responsable] | unique)}`);
ex("Tasques de més de 3 hores", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.hores > 3) | .tasca]}`);
ex("Quina és la tasca més pesada?", { tasca: "string", hores: "number" }, Q, `${q} | max_by(.hores) | {tasca: .tasca, hores: .hores}`);
ex("i la més curta, quina és?", { tasca: "string" }, Q, `${q} | min_by(.hores) | {tasca: .tasca}`);
ex("Quina és la propera data límit?", { tasca: "string", data: "date" }, Q, `[${q}[] | select(.data_limit >= "${DATE}")] | min_by(.data_limit) | {tasca: .tasca, data: .data_limit}`);
ex("Què s'ha d'entregar demà?", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.data_limit == "2027-04-30") | .tasca]}`);
ex("Tasques amb termini aquesta setmana", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.data_limit >= "2027-04-26" and .data_limit <= "2027-05-02") | .tasca]}`);
ex("Què s'havia d'entregar la setmana passada?", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.data_limit >= "2027-04-19" and .data_limit <= "2027-04-25") | .tasca]}`);
ex("Quines tasques han acabat el termini els últims 7 dies?", { tasques: "list" }, Q, `{tasques: [${q}[] | select(.data_limit >= "2027-04-23" and .data_limit <= "${DATE}") | .tasca]}`);
ex("Quantes tasques ha acabat la Laia i quantes li'n falten?", { fetes: "integer", per_fer: "integer" }, Q, `{fetes: ([${q}[] | select(${lo("responsable", "laia")} and .estat == "fet")] | length), per_fer: ([${q}[] | select(${lo("responsable", "laia")} and .estat != "fet")] | length)}`);
ex("Qui porta la bibliografia i per quan és?", { qui: "string", data: "date" }, Q, `first(${q}[] | select(${has("tasca", "bibliografia")})) | {qui: .responsable, data: .data_limit}`);
ex("Quantes tasques té el Pau i quants llibres té en préstec?", { tasques: "integer", llibres: "integer" }, ["tasques_grup", "prestecs"],
  `{tasques: ([.tasques_grup[] | select(${lo("responsable", "pau")})] | length), llibres: ([.prestecs[] | select(${lo("qui_ho_te", "pau")})] | length)}`);
un("Quant ens van costar els impresos del treball?", "euros", "number");

// ---------- prestecs
q = ".prestecs"; Q = ["prestecs"];
ex("Quan he de tornar Solitud?", { data: "date" }, Q, `first(${q}[] | select(${has("titol", "solitud")})) | {data: .data_retorn}`);
ex("Qui té el Tintín al Tibet?", { qui: "string" }, Q, `first(${q}[] | select(${has("titol", "tintín")})) | {qui: .qui_ho_te}`);
ex("El petit príncep, quantes pàgines fa?", { pagines: "integer" }, Q, `first(${q}[] | select(${has("titol", "petit pr")})) | {pagines: .pagines}`);
ex("L'atles l'han renovat?", { renovat: "boolean" }, Q, `first(${q}[] | select(${has("titol", "atles")})) | {renovat: .renovat}`);
ex("Matilda de quin tipus és?", { tipus: "string" }, Q, `first(${q}[] | select(${has("titol", "matilda")})) | {tipus: .tipus}`);
ex("Qui s'ha endut Mil sols esplèndids?", { qui: "string" }, Q, `first(${q}[] | select(${has("titol", "mil sols")})) | {qui: .qui_ho_te}`);
ex("Fins quan té el Jordi l'Astèrix?", { data: "date" }, Q, `first(${q}[] | select(${has("titol", "astèrix")})) | {data: .data_retorn}`);
ex("Quants llibres hi ha en préstec?", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Quants còmics tenim fora?", { comics: "integer" }, Q, `{comics: ([${q}[] | select(.tipus == "còmic")] | length)}`);
ex("Nombre de llibres de la Marta", { llibres: "integer" }, Q, `{llibres: ([${q}[] | select(${lo("qui_ho_te", "marta")})] | length)}`);
ex("quants llibres s'han renovat?", { llibres: "integer" }, Q, `{llibres: ([${q}[] | select(.renovat)] | length)}`);
ex("Total de pàgines dels llibres de la Marta", { pagines: "integer" }, Q, `{pagines: (([${q}[] | select(${lo("qui_ho_te", "marta")}) | .pagines] | add) // 0)}`);
ex("Quantes pàgines sumen els còmics?", { pagines: "integer" }, Q, `{pagines: (([${q}[] | select(.tipus == "còmic") | .pagines] | add) // 0)}`);
ex("Mitjana de pàgines de les novel·les", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | select(.tipus == "novel·la") | .pagines] | add / length)}`);
ex("Quantes pàgines ha de llegir la Laia?", { pagines: "integer" }, Q, `{pagines: (([${q}[] | select(${lo("qui_ho_te", "laia")}) | .pagines] | add) // 0)}`);
ex("Quins llibres té el Pau?", { llibres: "list" }, Q, `{llibres: [${q}[] | select(${lo("qui_ho_te", "pau")}) | .titol]}`);
ex("Llibres de més de 300 pàgines", { llibres: "list" }, Q, `{llibres: [${q}[] | select(.pagines > 300) | .titol]}`);
ex("Qui s'ha endut llibres infantils?", { persones: "list" }, Q, `{persones: ([${q}[] | select(.tipus == "infantil") | .qui_ho_te] | unique)}`);
ex("Quins llibres són renovats?", { llibres: "list" }, Q, `{llibres: [${q}[] | select(.renovat) | .titol]}`);
ex("Quin és el llibre més gruixut?", { titol: "string", pagines: "integer" }, Q, `${q} | max_by(.pagines) | {titol: .titol, pagines: .pagines}`);
ex("i el més prim?", { titol: "string" }, Q, `${q} | min_by(.pagines) | {titol: .titol}`);
ex("Quin és el proper llibre que s'ha de tornar?", { titol: "string", data: "date" }, Q, `[${q}[] | select(.data_retorn >= "${DATE}")] | min_by(.data_retorn) | {titol: .titol, data: .data_retorn}`);
ex("Què s'ha de tornar avui?", { llibres: "list" }, Q, `{llibres: [${q}[] | select(.data_retorn == "${DATE}") | .titol]}`);
ex("Llibres a tornar aquesta setmana", { llibres: "list" }, Q, `{llibres: [${q}[] | select(.data_retorn >= "2027-04-26" and .data_retorn <= "2027-05-02") | .titol]}`);
ex("Quants llibres hem de tornar la setmana que ve?", { llibres: "integer" }, Q, `{llibres: ([${q}[] | select(.data_retorn >= "2027-05-03" and .data_retorn <= "2027-05-09")] | length)}`);
ex("Què s'havia de tornar ahir?", { llibres: "list" }, Q, `{llibres: [${q}[] | select(.data_retorn == "2027-04-28") | .titol]}`);
ex("Quants llibres té la Laia i quantes pàgines fan?", { llibres: "integer", pagines: "integer" }, Q, `{llibres: ([${q}[] | select(${lo("qui_ho_te", "laia")})] | length), pagines: (([${q}[] | select(${lo("qui_ho_te", "laia")}) | .pagines] | add) // 0)}`);
ex("Del Jordi, quin és el llibre més gran i quantes pàgines té?", { titol: "string", pagines: "integer" }, Q, `[${q}[] | select(${lo("qui_ho_te", "jordi")})] | max_by(.pagines) | {titol: .titol, pagines: .pagines}`);
ex("Quants llibres té la Marta i quantes candidatures ha enviat?", { llibres: "integer", candidatures: "integer" }, ["prestecs", "candidatures"],
  `{llibres: ([.prestecs[] | select(${lo("qui_ho_te", "marta")})] | length), candidatures: ([.candidatures[] | select(${lo("qui", "marta")})] | length)}`);
un("Quant val la multa si el torno tard?", "euros", "number");

// ---------- candidatures
q = ".candidatures"; Q = ["candidatures"];
ex("A quina ciutat és la feina del Museu del Ter?", { ciutat: "string" }, Q, `first(${q}[] | select(${has("empresa", "museu")})) | {ciutat: .ciutat}`);
ex("Quant paguen a l'Agència Mar?", { euros: "number" }, Q, `first(${q}[] | select(${has("empresa", "agència")})) | {euros: .sou_mensual}`);
ex("Com va lo de la Clínica Montseny?", { estat: "string" }, Q, `first(${q}[] | select(${has("empresa", "montseny")})) | {estat: .estat}`);
ex("Quin dia vam enviar la de la Cooperativa El Rec?", { data: "date" }, Q, `first(${q}[] | select(${has("empresa", "cooperativa")})) | {data: .data_enviament}`);
ex("Qui ha enviat la de l'Ajuntament de Vic?", { qui: "string" }, Q, `first(${q}[] | select(${has("empresa", "vic")})) | {qui: .qui}`);
ex("Ens han dit que no a l'Estudi Jardí?", { rebutjada: "boolean" }, Q, `first(${q}[] | select(${has("empresa", "jard")})) | {rebutjada: (.estat == "rebutjada")}`);
ex("Quin sou ofereix l'Ajuntament de Vic?", { euros: "number" }, Q, `first(${q}[] | select(${has("empresa", "ajuntament")})) | {euros: .sou_mensual}`);
ex("Quantes candidatures hi ha?", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Quantes ens han rebutjat?", { rebutjades: "integer" }, Q, `{rebutjades: ([${q}[] | select(.estat == "rebutjada")] | length)}`);
ex("Candidatures enviades per la Laia", { total: "integer" }, Q, `{total: ([${q}[] | select(${lo("qui", "laia")})] | length)}`);
ex("quantes encara no han contestat?", { sense_resposta: "integer" }, Q, `{sense_resposta: ([${q}[] | select(.estat == "enviada")] | length)}`);
ex("Quin sou mitjà tenen les ofertes de la Marta?", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | select(${lo("qui", "marta")}) | .sou_mensual] | add / length)}`);
ex("Mitjana de sou de totes les ofertes", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | .sou_mensual] | add / length)}`);
ex("Quant sumen els sous de les ofertes que encara estan vives?", { euros: "number" }, Q, `{euros: (([${q}[] | select(.estat == "enviada" or .estat == "entrevista") | .sou_mensual] | add) // 0)}`);
ex("Total d'euros de sou de les ofertes del Pau", { euros: "number" }, Q, `{euros: (([${q}[] | select(${lo("qui", "pau")}) | .sou_mensual] | add) // 0)}`);
ex("A quines empreses ha escrit la Laia?", { empreses: "list" }, Q, `{empreses: [${q}[] | select(${lo("qui", "laia")}) | .empresa]}`);
ex("Ofertes que paguen més de 600 euros", { empreses: "list" }, Q, `{empreses: [${q}[] | select(.sou_mensual > 600) | .empresa]}`);
ex("En quines ciutats tenim entrevista?", { ciutats: "list" }, Q, `{ciutats: [${q}[] | select(.estat == "entrevista") | .ciutat]}`);
ex("Qui ha rebut alguna negativa?", { persones: "list" }, Q, `{persones: ([${q}[] | select(.estat == "rebutjada") | .qui] | unique)}`);
ex("Quina feina paga més?", { empresa: "string", euros: "number" }, Q, `${q} | max_by(.sou_mensual) | {empresa: .empresa, euros: .sou_mensual}`);
ex("Quina oferta té el sou més baix?", { empresa: "string" }, Q, `${q} | min_by(.sou_mensual) | {empresa: .empresa}`);
ex("Quina va ser l'última que vam enviar?", { empresa: "string", data: "date" }, Q, `[${q}[] | select(.data_enviament <= "${DATE}")] | max_by(.data_enviament) | {empresa: .empresa, data: .data_enviament}`);
ex("Què vam enviar ahir?", { empreses: "list" }, Q, `{empreses: [${q}[] | select(.data_enviament == "2027-04-28") | .empresa]}`);
ex("Quantes candidatures hem enviat aquesta setmana?", { total: "integer" }, Q, `{total: ([${q}[] | select(.data_enviament >= "2027-04-26" and .data_enviament <= "2027-05-02")] | length)}`);
ex("Quines vam enviar la setmana passada?", { empreses: "list" }, Q, `{empreses: [${q}[] | select(.data_enviament >= "2027-04-19" and .data_enviament <= "2027-04-25") | .empresa]}`);
ex("Candidatures enviades aquest mes", { total: "integer" }, Q, `{total: ([${q}[] | select(.data_enviament >= "2027-04-01" and .data_enviament <= "2027-04-30")] | length)}`);
ex("Quantes ha enviat el Jordi i quin sou mitjà tenen?", { candidatures: "integer", mitjana: "number" }, Q, `{candidatures: ([${q}[] | select(${lo("qui", "jordi")})] | length), mitjana: ([${q}[] | select(${lo("qui", "jordi")}) | .sou_mensual] | add / length)}`);
ex("Qui va enviar la de Tallers Mas i quin dia?", { qui: "string", data: "date" }, Q, `first(${q}[] | select(${has("empresa", "tallers")})) | {qui: .qui, data: .data_enviament}`);
ex("Quantes candidatures ha enviat la Marta i quantes classes ha faltat?", { candidatures: "integer", faltes: "integer" }, ["candidatures", "classes"],
  `{candidatures: ([.candidatures[] | select(${lo("qui", "marta")})] | length), faltes: ([.classes[] | select(${lo("alumne", "marta")} and .assistencia == "absent")] | length)}`);
un("Quin dia és l'entrevista de la Clínica Montseny?", "data", "date");

// ---------- classes
q = ".classes"; Q = ["classes"];
ex("La Marta va venir el 22 d'abril?", { va_venir: "boolean" }, Q, `first(${q}[] | select(.data == "2027-04-22" and ${lo("alumne", "marta")})) | {va_venir: (.assistencia == "present")}`);
ex("Quin tema vam fer el 27 d'abril?", { tema: "string" }, Q, `first(${q}[] | select(.data == "2027-04-27")) | {tema: .tema}`);
ex("Quants minuts tard va arribar la Marta el 13?", { minuts: "number" }, Q, `first(${q}[] | select(.data == "2027-04-13" and ${lo("alumne", "marta")})) | {minuts: .minuts_retard}`);
ex("El Pau va faltar el 6 d'abril?", { va_faltar: "boolean" }, Q, `first(${q}[] | select(.data == "2027-04-06" and ${lo("alumne", "pau")})) | {va_faltar: (.assistencia == "absent")}`);
ex("Com va quedar l'assistència de la Marta el 20 d'abril?", { assistencia: "string" }, Q, `first(${q}[] | select(.data == "2027-04-20" and ${lo("alumne", "marta")})) | {assistencia: .assistencia}`);
ex("Quin dia vam fer el condicional?", { data: "date" }, Q, `first(${q}[] | select(${has("tema", "condicional")})) | {data: .data}`);
ex("Qui va arribar tard el dia del subjuntiu?", { alumne: "string" }, Q, `first(${q}[] | select(${has("tema", "subjuntiu")} and .minuts_retard > 0)) | {alumne: .alumne}`);
ex("Nombre de registres d'assistència", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Quantes faltes sense justificar té el Pau?", { faltes: "integer" }, Q, `{faltes: ([${q}[] | select(${lo("alumne", "pau")} and .assistencia == "absent")] | length)}`);
ex("Quantes classes ha vingut la Marta?", { classes: "integer" }, Q, `{classes: ([${q}[] | select(${lo("alumne", "marta")} and .assistencia == "present")] | length)}`);
ex("quants cops s'ha arribat tard?", { cops: "integer" }, Q, `{cops: ([${q}[] | select(.minuts_retard > 0)] | length)}`);
ex("Total de minuts de retard de la Marta", { minuts: "number" }, Q, `{minuts: (([${q}[] | select(${lo("alumne", "marta")}) | .minuts_retard] | add) // 0)}`);
ex("Mitjana de minuts de retard de tots els registres", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | .minuts_retard] | add / length)}`);
ex("Quants minuts ha acumulat de retard el Pau?", { minuts: "number" }, Q, `{minuts: (([${q}[] | select(${lo("alumne", "pau")}) | .minuts_retard] | add) // 0)}`);
ex("Minuts de retard a partir del 20 d'abril", { minuts: "number" }, Q, `{minuts: (([${q}[] | select(.data >= "2027-04-20") | .minuts_retard] | add) // 0)}`);
ex("Quins temes hem fet?", { temes: "list" }, Q, `{temes: ([${q}[] | .tema] | unique)}`);
ex("Quins dies ha faltat el Pau?", { dies: "list" }, Q, `{dies: [${q}[] | select(${lo("alumne", "pau")} and .assistencia == "absent") | .data]}`);
ex("Qui ha arribat tard alguna vegada?", { alumnes: "list" }, Q, `{alumnes: ([${q}[] | select(.minuts_retard > 0) | .alumne] | unique)}`);
ex("Temes de les classes on algú no ha vingut", { temes: "list" }, Q, `{temes: [${q}[] | select(.assistencia != "present") | .tema]}`);
ex("Quin és el retard més gran i de qui?", { alumne: "string", minuts: "number" }, Q, `${q} | max_by(.minuts_retard) | {alumne: .alumne, minuts: .minuts_retard}`);
ex("Quin va ser l'últim dia que va faltar algú?", { data: "date" }, Q, `[${q}[] | select(.assistencia == "absent" and .data <= "${DATE}")] | max_by(.data) | {data: .data}`);
ex("Quan va venir el Pau per última vegada?", { data: "date" }, Q, `[${q}[] | select(${lo("alumne", "pau")} and .assistencia == "present")] | max_by(.data) | {data: .data}`);
ex("Ha vingut tothom avui?", { tothom: "boolean" }, Q, `{tothom: ([${q}[] | select(.data == "${DATE}")] | all(.assistencia == "present"))}`);
ex("Quantes assistències hi ha aquesta setmana?", { total: "integer" }, Q, `{total: ([${q}[] | select(.data >= "2027-04-26" and .data <= "2027-05-02" and .assistencia == "present")] | length)}`);
ex("Quantes faltes sense justificar va haver-hi la setmana passada?", { faltes: "integer" }, Q, `{faltes: ([${q}[] | select(.data >= "2027-04-19" and .data <= "2027-04-25" and .assistencia == "absent")] | length)}`);
ex("Quants minuts de retard sumem aquest mes?", { minuts: "number" }, Q, `{minuts: (([${q}[] | select(.data >= "2027-04-01" and .data <= "2027-04-30") | .minuts_retard] | add) // 0)}`);
ex("Quantes classes ha vingut el Pau i quants minuts de retard té?", { classes: "integer", minuts: "number" }, Q, `{classes: ([${q}[] | select(${lo("alumne", "pau")} and .assistencia == "present")] | length), minuts: (([${q}[] | select(${lo("alumne", "pau")}) | .minuts_retard] | add) // 0)}`);
ex("Quin tema vam fer el 13 i quant va tardar la Marta?", { tema: "string", minuts: "number" }, Q, `first(${q}[] | select(.data == "2027-04-13" and ${lo("alumne", "marta")})) | {tema: .tema, minuts: .minuts_retard}`);
ex("Quantes faltes té el Pau i quantes beques ha demanat?", { faltes: "integer", beques: "integer" }, ["classes", "beques"],
  `{faltes: ([.classes[] | select(${lo("alumne", "pau")} and .assistencia == "absent")] | length), beques: ([.beques[] | select(${lo("qui", "pau")})] | length)}`);
un("Quina nota ha tret el Pau a l'examen de francès?", "nota", "number");

// ---------- beques
q = ".beques"; Q = ["beques"];
ex("Quan s'acaba el termini de l'ajut de transport?", { data: "date" }, Q, `first(${q}[] | select(${has("nom", "transport")})) | {data: .data_limit}`);
ex("Quants diners dona la beca d'excel·lència?", { euros: "number" }, Q, `first(${q}[] | select(${has("nom", "excel")})) | {euros: .import_euros}`);
ex("Què hem de portar per l'ajut de llibres?", { documents: "list" }, Q, `first(${q}[] | select(${has("nom", "llibres")})) | {documents: .documents}`);
ex("Qui demana l'ajut d'ordinador?", { qui: "string" }, Q, `first(${q}[] | select(${has("nom", "ordinador")})) | {qui: .qui}`);
ex("Ja hem presentat la beca de la Diputació?", { presentada: "boolean" }, Q, `first(${q}[] | select(${has("nom", "diputaci")})) | {presentada: .presentada}`);
ex("Fins quan puc entregar la beca de recerca?", { data: "date" }, Q, `first(${q}[] | select(${has("nom", "recerca")})) | {data: .data_limit}`);
ex("L'ajut d'idiomes de quants euros és?", { euros: "number" }, Q, `first(${q}[] | select(${has("nom", "idiomes")})) | {euros: .import_euros}`);
ex("Quantes beques tenim apuntades?", { total: "integer" }, Q, `{total: (${q} | length)}`);
ex("Quantes beques falten per presentar?", { per_presentar: "integer" }, Q, `{per_presentar: ([${q}[] | select(.presentada | not)] | length)}`);
ex("Nombre de beques que demana el Pau", { beques: "integer" }, Q, `{beques: ([${q}[] | select(${lo("qui", "pau")})] | length)}`);
ex("En quantes beques demanen el DNI?", { beques: "integer" }, Q, `{beques: ([${q}[] | select(any(.documents[]; ascii_downcase == "dni"))] | length)}`);
ex("Total d'euros de les beques de la Marta", { euros: "number" }, Q, `{euros: (([${q}[] | select(${lo("qui", "marta")}) | .import_euros] | add) // 0)}`);
ex("Quin és l'import mitjà de les beques?", { mitjana: "number" }, Q, `{mitjana: ([${q}[] | .import_euros] | add / length)}`);
ex("Quants diners sumen les beques que encara no hem presentat?", { euros: "number" }, Q, `{euros: (([${q}[] | select(.presentada | not) | .import_euros] | add) // 0)}`);
ex("Total d'euros de les beques del Pau", { euros: "number" }, Q, `{euros: (([${q}[] | select(${lo("qui", "pau")}) | .import_euros] | add) // 0)}`);
ex("Quines beques porta la Laia?", { beques: "list" }, Q, `{beques: [${q}[] | select(${lo("qui", "laia")}) | .nom]}`);
ex("Beques de més de 1000 euros", { beques: "list" }, Q, `{beques: [${q}[] | select(.import_euros > 1000) | .nom]}`);
ex("Quines beques demanen el currículum?", { beques: "list" }, Q, `{beques: [${q}[] | select(any(.documents[]; ascii_downcase == "currículum")) | .nom]}`);
ex("Qui té alguna beca per presentar?", { persones: "list" }, Q, `{persones: ([${q}[] | select(.presentada | not) | .qui] | unique)}`);
ex("Quina beca dona més diners?", { beca: "string", euros: "number" }, Q, `${q} | max_by(.import_euros) | {beca: .nom, euros: .import_euros}`);
ex("i la que dona menys?", { beca: "string" }, Q, `${q} | min_by(.import_euros) | {beca: .nom}`);
ex("Quina és la propera beca que s'ha de presentar?", { beca: "string", data: "date" }, Q, `[${q}[] | select((.presentada | not) and .data_limit >= "${DATE}")] | min_by(.data_limit) | {beca: .nom, data: .data_limit}`);
ex("Què caduca demà?", { beques: "list" }, Q, `{beques: [${q}[] | select(.data_limit == "2027-04-30") | .nom]}`);
ex("Beques amb termini aquesta setmana", { beques: "list" }, Q, `{beques: [${q}[] | select(.data_limit >= "2027-04-26" and .data_limit <= "2027-05-02") | .nom]}`);
ex("Quantes beques vencen la setmana que ve?", { beques: "integer" }, Q, `{beques: ([${q}[] | select(.data_limit >= "2027-05-03" and .data_limit <= "2027-05-09")] | length)}`);
ex("Total d'euros de les beques que es tanquen aquest mes", { euros: "number" }, Q, `{euros: (([${q}[] | select(.data_limit >= "2027-04-01" and .data_limit <= "2027-04-30") | .import_euros] | add) // 0)}`);
ex("Quantes beques ha presentat la Marta i quants euros sumen?", { presentades: "integer", euros: "number" }, Q, `{presentades: ([${q}[] | select(${lo("qui", "marta")} and .presentada)] | length), euros: (([${q}[] | select(${lo("qui", "marta")} and .presentada) | .import_euros] | add) // 0)}`);
ex("Quin és l'import de l'ajut d'ordinador i fins quan es pot demanar?", { euros: "number", data: "date" }, Q, `first(${q}[] | select(${has("nom", "ordinador")})) | {euros: .import_euros, data: .data_limit}`);
ex("Quantes beques demana la Laia i quantes hores d'estudi té?", { beques: "integer", hores: "number" }, ["beques", "sessions_estudi"],
  `{beques: ([.beques[] | select(${lo("qui", "laia")})] | length), hores: (([.sessions_estudi[] | select(${lo("qui", "laia")}) | .hores] | add) // 0)}`);
un("Quan sabrem si ens donen la beca de la Diputació?", "data", "date");

// ---------- verify
const byName = {};
for (const t of tools) for (const qq of t.queries) byName[qq.name] = qq.records;
const OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t32.json";
const kept = [], dropped = [];
const hasNull = (v) => v === null || (Array.isArray(v) && v.some(hasNull)) || (typeof v === "object" && v && Object.values(v).some(hasNull));
for (const e of E) {
  if (e.filter === null) { kept.push(e); continue; }
  try {
    const input = Object.fromEntries(e.queries.map((n) => [n, byName[n]]));
    const out = JSON.parse(execFileSync("jq", ["-c", e.filter], { input: JSON.stringify(input) }).toString());
    const want = Object.keys(e.schema.properties).sort().join();
    const got = Object.keys(out).sort().join();
    if (want !== got || hasNull(out)) throw new Error("shape " + JSON.stringify(out));
    for (const [k, p] of Object.entries(e.schema.properties)) {
      const v = out[k];
      const ok = p.type === "array" ? Array.isArray(v) : p.type === "integer" ? Number.isInteger(v) : typeof v === p.type;
      if (!ok) throw new Error("type " + k + " " + JSON.stringify(v));
    }
    console.log(e.question, "=>", JSON.stringify(out));
    kept.push(e);
  } catch (err) { dropped.push(e.question); console.log("DROP", e.question, String(err.message).slice(0, 200)); }
}
fs.writeFileSync(OUT, JSON.stringify({ date: DATE, tools, examples: kept }, null, 1));
console.log("kept", kept.length, "dropped", dropped.length);
