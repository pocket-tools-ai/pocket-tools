const fs = require("fs");
const { execFileSync } = require("child_process");
const DATE = "2027-04-13";
const T = { s: ["string"], i: ["integer"], n: ["number"], b: ["boolean"], l: ["array"], d: ["string"] };
function schema(props) {
  const properties = {};
  for (const [k, t] of Object.entries(props)) {
    if (t === "l") properties[k] = { type: "array", items: { type: "string" } };
    else if (t === "d") properties[k] = { type: "string", description: "AAAA-MM-DD" };
    else properties[k] = { type: { s: "string", i: "integer", n: "number", b: "boolean" }[t] };
  }
  return { type: "object", properties, required: Object.keys(props) };
}
const tools = [];
const examples = [];
function tool(name, qa, qb, ex) {
  tools.push({ name, queries: [qa, qb] });
  for (const [question, props, which, filter] of ex) {
    const names = which === "" ? [] : which === "AB" ? [qa.name, qb.name] : [which === "A" ? qa.name : qb.name];
    const f = filter === null ? null : filter.split("@A").join("." + qa.name).split("@B").join("." + qb.name);
    examples.push({ question, schema: schema(props), queries: names, filter: f, tool: name });
  }
}
const q = (name, description, records) => ({ name, description, records });

// ---------- 1. Club de lectura
tool("Club de lectura",
  q("llibres_proposats", "Torna els llibres proposats que encara no hem llegit: títol, autor, qui el va proposar, pàgines i data de la proposta.", [
    { titol: "El quadern gris", autor: "Josep Pla", qui_ho_proposa: "Núria", pagines: 640, data_proposta: "2027-03-12" },
    { titol: "La plaça del Diamant", autor: "Mercè Rodoreda", qui_ho_proposa: "Èlia", pagines: 240, data_proposta: "2027-03-20" },
    { titol: "Solitud", autor: "Víctor Català", qui_ho_proposa: "Àngel", pagines: 380, data_proposta: "2027-03-28" },
    { titol: "Tirant lo Blanc", autor: "Joanot Martorell", qui_ho_proposa: "Òscar", pagines: 700, data_proposta: "2027-04-02" },
    { titol: "Pedra de tartera", autor: "Maria Barbal", qui_ho_proposa: "Núria", pagines: 150, data_proposta: "2027-04-05" },
    { titol: "Jo confesso", autor: "Jaume Cabré", qui_ho_proposa: "Àngel", pagines: 880, data_proposta: "2027-04-08" },
    { titol: "Canto jo i la muntanya balla", autor: "Irene Solà", qui_ho_proposa: "Úrsula", pagines: 260, data_proposta: "2027-04-10" },
    { titol: "Incerta glòria", autor: "Joan Sales", qui_ho_proposa: "Íngrid", pagines: 780, data_proposta: "2027-04-11" },
  ]),
  q("llibres_llegits", "Torna els llibres que el club ja ha llegit i comentat: títol, autor, nota del grup, data de la trobada i qui el va triar.", [
    { titol: "Mirall trencat", autor: "Mercè Rodoreda", nota: 9, data_trobada: "2027-03-06", qui_ho_va_triar: "Núria" },
    { titol: "Cròniques de la veritat oculta", autor: "Pere Calders", nota: 8, data_trobada: "2027-03-09", qui_ho_va_triar: "Núria" },
    { titol: "Les veus del Pamano", autor: "Jaume Cabré", nota: 8, data_trobada: "2027-03-13", qui_ho_va_triar: "Àngel" },
    { titol: "La pell freda", autor: "Albert Sánchez Piñol", nota: 7, data_trobada: "2027-03-20", qui_ho_va_triar: "Òscar" },
    { titol: "Laia", autor: "Salvador Espriu", nota: 6, data_trobada: "2027-03-27", qui_ho_va_triar: "Èlia" },
    { titol: "Mecanoscrit del segon origen", autor: "Manuel de Pedrolo", nota: 9, data_trobada: "2027-04-03", qui_ho_va_triar: "Íngrid" },
    { titol: "Maletes perdudes", autor: "Jordi Puntí", nota: 7, data_trobada: "2027-04-10", qui_ho_va_triar: "Úrsula" },
  ]),
  [
    ["Quantes pàgines té La plaça del Diamant?", { pagines: "i" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("plaça del diamant"))) | {pagines: .pagines}`],
    ["Qui va proposar Solitud?", { qui: "s" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("solitud"))) | {qui: .qui_ho_proposa}`],
    ["Quina nota va treure Les veus del Pamano?", { nota: "i" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("veus del pamano"))) | {nota: .nota}`],
    ["Què va apuntar la Núria dilluns de la setmana passada?", { titol: "s" }, "A", r`first(@A[] | select((.qui_ho_proposa | ascii_downcase) == "núria" and .data_proposta == "2027-04-05")) | {titol: .titol}`],
    ["Quin dia vam comentar Laia?", { data: "d" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("laia"))) | {data: .data_trobada}`],
    ["Hi ha cap llibre d'en Pla per llegir?", { n_hi_ha: "b" }, "A", r`{n_hi_ha: (([@A[] | select(.autor | ascii_downcase | contains("pla"))] | length) > 0)}`],
    ["Qui va escollir el Mecanoscrit?", { qui: "s" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("mecanoscrit"))) | {qui: .qui_ho_va_triar}`],
    ["Què té pendent l'Úrsula?", { titol: "s" }, "A", r`first(@A[] | select((.qui_ho_proposa | ascii_downcase) == "úrsula")) | {titol: .titol}`],
    ["Quants llibres queden per llegir?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quantes lectures portem fetes?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quants llibres té apuntats l'Àngel que no hem tocat encara?", { total: "i" }, "A", r`{total: ([@A[] | select((.qui_ho_proposa | ascii_downcase) == "àngel")] | length)}`],
    ["Quants llibres pendents passen de 500 pàgines?", { total: "i" }, "A", r`{total: ([@A[] | select(.pagines > 500)] | length)}`],
    ["Quantes pàgines ens esperen en total?", { pagines: "i" }, "A", r`{pagines: (([@A[] | .pagines] | add) // 0)}`],
    ["Quina nota mitjana donem als llibres?", { mitjana: "n" }, "B", r`{mitjana: ([@B[] | .nota] | add / length)}`],
    ["Quantes pàgines sumen els llibres pendents de la Núria?", { pagines: "i" }, "A", r`{pagines: (([@A[] | select((.qui_ho_proposa | ascii_downcase) == "núria") | .pagines] | add) // 0)}`],
    ["Quin llibre ens recomanes per a l'estiu?", { titol: "s" }, "", null],
    ["Quins llibres de més de 700 pàgines falten?", { titols: "l" }, "A", r`{titols: [@A[] | select(.pagines > 700) | .titol]}`],
    ["Quins llibres han tret 9 o més?", { titols: "l" }, "B", r`{titols: [@B[] | select(.nota >= 9) | .titol]}`],
    ["Quins llibres vam comentar al març?", { titols: "l" }, "B", r`{titols: [@B[] | select(.data_trobada >= "2027-03-01" and .data_trobada <= "2027-03-31") | .titol]}`],
    ["Qui ha triat llibres que no han passat del 7?", { noms: "l" }, "B", r`{noms: ([@B[] | select(.nota <= 7) | .qui_ho_va_triar] | unique)}`],
    ["Quin és el llibre més gruixut que queda?", { titol: "s", pagines: "i" }, "A", r`@A | max_by(.pagines) | {titol: .titol, pagines: .pagines}`],
    ["Quin va ser l'últim llibre que vam comentar?", { titol: "s" }, "B", r`[@B[] | select(.data_trobada <= "2027-04-13")] | max_by(.data_trobada) | {titol: .titol}`],
    ["Quin és el llibre que fa més temps que espera?", { titol: "s" }, "A", r`@A | min_by(.data_proposta) | {titol: .titol}`],
    ["Què es va apuntar abans-d'ahir?", { titol: "s" }, "A", r`first(@A[] | select(.data_proposta == "2027-04-11")) | {titol: .titol}`],
    ["Quins llibres vam llegir la setmana passada?", { titols: "l" }, "B", r`{titols: [@B[] | select(.data_trobada >= "2027-04-05" and .data_trobada <= "2027-04-11") | .titol]}`],
    ["Què va entrar a la llista dissabte passat?", { titol: "s" }, "A", r`first(@A[] | select(.data_proposta == "2027-04-10")) | {titol: .titol}`],
    ["Quants llibres s'han apuntat els últims 7 dies?", { total: "i" }, "A", r`{total: ([@A[] | select(.data_proposta >= "2027-04-06" and .data_proposta <= "2027-04-13")] | length)}`],
    ["Ja hem llegit Solitud?", { llegit: "b" }, "B", r`{llegit: (([@B[] | select(.titol | ascii_downcase | contains("solitud"))] | length) > 0)}`],
    ["Quin és el llibre més curt que falta i qui l'ha apuntat?", { titol: "s", qui: "s" }, "A", r`@A | min_by(.pagines) | {titol: .titol, qui: .qui_ho_proposa}`],
    ["Quants llibres ha triat l'Òscar, entre llegits i pendents?", { total: "i" }, "AB", r`{total: ([([@A[] | select((.qui_ho_proposa | ascii_downcase) == "òscar")] | length), ([@B[] | select((.qui_ho_va_triar | ascii_downcase) == "òscar")] | length)] | add)}`],
  ]);

// ---------- 2. Nits de cinema
tool("Nits de cinema",
  q("pelis_suggerides", "Torna les pel·lícules suggerides que encara no hem vist: títol, qui la suggereix, gènere, durada en minuts i data del suggeriment.", [
    { titol: "Estiu 1993", qui_ho_suggereix: "Èlia", genere: "drama", durada_minuts: 97, data_suggerida: "2027-03-18" },
    { titol: "Pa negre", qui_ho_suggereix: "Àngel", genere: "drama", durada_minuts: 108, data_suggerida: "2027-03-25" },
    { titol: "El Padrí", qui_ho_suggereix: "Òscar", genere: "thriller", durada_minuts: 175, data_suggerida: "2027-04-01" },
    { titol: "Del revés 2", qui_ho_suggereix: "Íngrid", genere: "animació", durada_minuts: 96, data_suggerida: "2027-04-04" },
    { titol: "Alcarràs", qui_ho_suggereix: "Núria", genere: "drama", durada_minuts: 120, data_suggerida: "2027-04-07" },
    { titol: "Ocho apellidos catalanes", qui_ho_suggereix: "Òscar", genere: "comèdia", durada_minuts: 98, data_suggerida: "2027-04-09" },
    { titol: "Dune", qui_ho_suggereix: "Úrsula", genere: "ciència-ficció", durada_minuts: 155, data_suggerida: "2027-04-11" },
    { titol: "Els Aristogats", qui_ho_suggereix: "Èlia", genere: "animació", durada_minuts: 78, data_suggerida: "2027-04-12" },
  ]),
  q("pelis_vistes", "Torna les pel·lícules que ja hem vist: títol, gènere, data en què la vam veure, nota i on la vam veure.", [
    { titol: "La vida de Brian", genere: "comèdia", data_vista: "2027-03-05", nota: 8, lloc: "casa" },
    { titol: "Cinema Paradiso", genere: "drama", data_vista: "2027-03-12", nota: 9, lloc: "cinema" },
    { titol: "Matrix", genere: "ciència-ficció", data_vista: "2027-03-19", nota: 7, lloc: "casa" },
    { titol: "Coco", genere: "animació", data_vista: "2027-03-26", nota: 8, lloc: "cinema" },
    { titol: "Tadeo Jones", genere: "animació", data_vista: "2027-04-02", nota: 6, lloc: "casa" },
    { titol: "Parásitos", genere: "thriller", data_vista: "2027-04-09", nota: 9, lloc: "cinema" },
    { titol: "Titànic", genere: "drama", data_vista: "2027-04-10", nota: 5, lloc: "casa" },
  ]),
  [
    ["Quant dura Alcarràs?", { minuts: "i" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("alcarràs"))) | {minuts: .durada_minuts}`],
    ["Qui va proposar Dune?", { qui: "s" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("dune"))) | {qui: .qui_ho_suggereix}`],
    ["Quina nota va treure Coco?", { nota: "i" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("coco"))) | {nota: .nota}`],
    ["On vam veure Matrix?", { lloc: "s" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("matrix"))) | {lloc: .lloc}`],
    ["Quin dia vam veure Parásitos?", { data: "d" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("parásitos"))) | {data: .data_vista}`],
    ["Hi ha alguna cosa de ciència-ficció per veure?", { n_hi_ha: "b" }, "A", r`{n_hi_ha: (([@A[] | select(.genere | ascii_downcase | contains("ciència-ficció"))] | length) > 0)}`],
    ["Qui s'ha quedat amb ganes de veure Els Aristogats?", { qui: "s" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("aristogats"))) | {qui: .qui_ho_suggereix}`],
    ["Quina peli va suggerir l'Íngrid?", { titol: "s" }, "A", r`first(@A[] | select((.qui_ho_suggereix | ascii_downcase) == "íngrid")) | {titol: .titol}`],
    ["Quantes pelis queden per veure?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quantes pelis hem vist?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quantes pelis d'animació hi ha pendents?", { total: "i" }, "A", r`{total: ([@A[] | select(.genere | ascii_downcase | contains("animació"))] | length)}`],
    ["Quantes pelis ha suggerit l'Òscar?", { total: "i" }, "A", r`{total: ([@A[] | select((.qui_ho_suggereix | ascii_downcase) == "òscar")] | length)}`],
    ["Quants minuts de peli ens esperen en total?", { minuts: "i" }, "A", r`{minuts: (([@A[] | .durada_minuts] | add) // 0)}`],
    ["Quina és la nota mitjana de les que hem vist?", { mitjana: "n" }, "B", r`{mitjana: ([@B[] | .nota] | add / length)}`],
    ["Quants minuts sumen les pelis que ha suggerit l'Èlia?", { minuts: "i" }, "A", r`{minuts: (([@A[] | select((.qui_ho_suggereix | ascii_downcase) == "èlia") | .durada_minuts] | add) // 0)}`],
    ["Quines pelis de drama queden?", { titols: "l" }, "A", r`{titols: [@A[] | select(.genere | ascii_downcase | contains("drama")) | .titol]}`],
    ["Quines pelis hem vist a casa?", { titols: "l" }, "B", r`{titols: [@B[] | select((.lloc | ascii_downcase) == "casa") | .titol]}`],
    ["Quines pelis han passat del 7?", { titols: "l" }, "B", r`{titols: [@B[] | select(.nota > 7) | .titol]}`],
    ["Quines pelis han sortit a la llista aquest mes?", { titols: "l" }, "A", r`{titols: [@A[] | select(.data_suggerida >= "2027-04-01" and .data_suggerida <= "2027-04-30") | .titol]}`],
    ["Quina és la peli més llarga que falta?", { titol: "s", minuts: "i" }, "A", r`@A | max_by(.durada_minuts) | {titol: .titol, minuts: .durada_minuts}`],
    ["Quina va ser l'última peli que vam veure?", { titol: "s" }, "B", r`[@B[] | select(.data_vista <= "2027-04-13")] | max_by(.data_vista) | {titol: .titol}`],
    ["Quina és la que menys ens va agradar?", { titol: "s" }, "B", r`@B | min_by(.nota) | {titol: .titol}`],
    ["Què es va afegir ahir?", { titol: "s" }, "A", r`first(@A[] | select(.data_suggerida == "2027-04-12")) | {titol: .titol}`],
    ["Quines pelis vam veure la setmana passada?", { titols: "l" }, "B", r`{titols: [@B[] | select(.data_vista >= "2027-04-05" and .data_vista <= "2027-04-11") | .titol]}`],
    ["Quina peli vam veure dissabte passat?", { titol: "s" }, "B", r`first(@B[] | select(.data_vista == "2027-04-10")) | {titol: .titol}`],
    ["Quantes pelis vam veure al març?", { total: "i" }, "B", r`{total: ([@B[] | select(.data_vista >= "2027-03-01" and .data_vista <= "2027-03-31")] | length)}`],
    ["Encara falta veure Dune?", { falta: "b" }, "A", r`{falta: (([@A[] | select(.titol | ascii_downcase | contains("dune"))] | length) > 0)}`],
    ["Quina és la peli més curta i quant dura?", { titol: "s", minuts: "i" }, "A", r`@A | min_by(.durada_minuts) | {titol: .titol, minuts: .durada_minuts}`],
    ["Quantes pelis de drama hem vist i quantes en queden?", { vistes: "i", pendents: "i" }, "AB", r`{vistes: ([@B[] | select(.genere | ascii_downcase | contains("drama"))] | length), pendents: ([@A[] | select(.genere | ascii_downcase | contains("drama"))] | length)}`],
    ["Quina peli guanyarà l'Oscar?", { titol: "s" }, "", null],
  ]);

// ---------- 3. Jocs de taula
tool("Jocs de taula",
  q("jocs_desitjats", "Torna els jocs de taula que volem comprar: nom del joc, qui el vol, preu en euros, botiga i màxim de jugadors.", [
    { joc: "Catan", qui_el_vol: "Núria", preu: 42, botiga: "Jugamés", jugadors: 4 },
    { joc: "Carcassonne", qui_el_vol: "Àngel", preu: 28, botiga: "Jugamés", jugadors: 5 },
    { joc: "Azul", qui_el_vol: "Íngrid", preu: 35, botiga: "El Rei del Joc", jugadors: 4 },
    { joc: "Wingspan", qui_el_vol: "Òscar", preu: 55, botiga: "El Rei del Joc", jugadors: 5 },
    { joc: "Dixit", qui_el_vol: "Èlia", preu: 30, botiga: "Jugamés", jugadors: 6 },
    { joc: "Pandèmia", qui_el_vol: "Úrsula", preu: 38, botiga: "Amazon", jugadors: 4 },
    { joc: "Ticket to Ride", qui_el_vol: "Núria", preu: 45, botiga: "Amazon", jugadors: 5 },
    { joc: "Splendor", qui_el_vol: "Àngel", preu: 32, botiga: "El Rei del Joc", jugadors: 4 },
  ]),
  q("jocs_tinguts", "Torna els jocs de taula que ja tenim: nom del joc, de qui és, euros que va costar, data de compra i màxim de jugadors.", [
    { joc: "Uno", qui_el_te: "Èlia", euros: 8, data_compra: "2027-03-08", jugadors: 10 },
    { joc: "Jungle Speed", qui_el_te: "Òscar", euros: 18, data_compra: "2027-03-15", jugadors: 8 },
    { joc: "Dobble", qui_el_te: "Núria", euros: 14, data_compra: "2027-03-22", jugadors: 8 },
    { joc: "Monopoly", qui_el_te: "Àngel", euros: 30, data_compra: "2027-03-29", jugadors: 6 },
    { joc: "Risk", qui_el_te: "Òscar", euros: 36, data_compra: "2027-04-05", jugadors: 5 },
    { joc: "Cluedo", qui_el_te: "Úrsula", euros: 25, data_compra: "2027-04-10", jugadors: 6 },
    { joc: "Trivial", qui_el_te: "Íngrid", euros: 22, data_compra: "2027-04-11", jugadors: 6 },
  ]),
  [
    ["Quant val el Wingspan?", { euros: "n" }, "A", r`first(@A[] | select(.joc | ascii_downcase | contains("wingspan"))) | {euros: .preu}`],
    ["Qui vol el Dixit?", { qui: "s" }, "A", r`first(@A[] | select(.joc | ascii_downcase | contains("dixit"))) | {qui: .qui_el_vol}`],
    ["Què hi ha d'Amazon?", { jocs: "l" }, "A", r`{jocs: [@A[] | select(.botiga | ascii_downcase | contains("amazon")) | .joc]}`],
    ["Qui té el Risk?", { qui: "s" }, "B", r`first(@B[] | select(.joc | ascii_downcase | contains("risk"))) | {qui: .qui_el_te}`],
    ["Quan es va comprar el Cluedo?", { data: "d" }, "B", r`first(@B[] | select(.joc | ascii_downcase | contains("cluedo"))) | {data: .data_compra}`],
    ["A quants es pot jugar al Carcassonne?", { jugadors: "i" }, "A", r`first(@A[] | select(.joc | ascii_downcase | contains("carcassonne"))) | {jugadors: .jugadors}`],
    ["Quant va costar el Monopoly?", { euros: "n" }, "B", r`first(@B[] | select(.joc | ascii_downcase | contains("monopoly"))) | {euros: .euros}`],
    ["Quin joc d'Amazon vol la Núria?", { joc: "s" }, "A", r`first(@A[] | select((.qui_el_vol | ascii_downcase) == "núria" and (.botiga | ascii_downcase) == "amazon")) | {joc: .joc}`],
    ["Quants jocs hi ha a la llista de desitjos?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quants jocs tenim?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quants jocs vol l'Àngel?", { total: "i" }, "A", r`{total: ([@A[] | select((.qui_el_vol | ascii_downcase) == "àngel")] | length)}`],
    ["Quants jocs de la llista passen dels 40 euros?", { total: "i" }, "A", r`{total: ([@A[] | select(.preu > 40)] | length)}`],
    ["Quant ens costaria comprar-ho tot?", { euros: "n" }, "A", r`{euros: (([@A[] | .preu] | add) // 0)}`],
    ["Quant ens hem gastat en jocs?", { euros: "n" }, "B", r`{euros: (([@B[] | .euros] | add) // 0)}`],
    ["Quin és el preu mitjà dels jocs que volem?", { mitjana: "n" }, "A", r`{mitjana: ([@A[] | .preu] | add / length)}`],
    ["Quants diners ha posat l'Òscar en jocs?", { euros: "n" }, "B", r`{euros: (([@B[] | select((.qui_el_te | ascii_downcase) == "òscar") | .euros] | add) // 0)}`],
    ["Quins jocs es compren a Jugamés?", { jocs: "l" }, "A", r`{jocs: [@A[] | select(.botiga | ascii_downcase | contains("jugamés")) | .joc]}`],
    ["Quins jocs tenim per a 8 jugadors o més?", { jocs: "l" }, "B", r`{jocs: [@B[] | select(.jugadors >= 8) | .joc]}`],
    ["Quins jocs vam comprar al març?", { jocs: "l" }, "B", r`{jocs: [@B[] | select(.data_compra >= "2027-03-01" and .data_compra <= "2027-03-31") | .joc]}`],
    ["Quins jocs de la llista surten per menys de 35 euros?", { jocs: "l" }, "A", r`{jocs: [@A[] | select(.preu < 35) | .joc]}`],
    ["Quin és el joc més car que volem?", { joc: "s", euros: "n" }, "A", r`@A | max_by(.preu) | {joc: .joc, euros: .preu}`],
    ["Quin és l'últim joc que hem comprat?", { joc: "s" }, "B", r`[@B[] | select(.data_compra <= "2027-04-13")] | max_by(.data_compra) | {joc: .joc}`],
    ["Quin és el joc més barat que tenim?", { joc: "s" }, "B", r`@B | min_by(.euros) | {joc: .joc}`],
    ["Què vam comprar dissabte passat?", { joc: "s" }, "B", r`first(@B[] | select(.data_compra == "2027-04-10")) | {joc: .joc}`],
    ["Què hem comprat els últims 7 dies?", { jocs: "l" }, "B", r`{jocs: [@B[] | select(.data_compra >= "2027-04-06" and .data_compra <= "2027-04-13") | .joc]}`],
    ["Quants jocs vam comprar la setmana passada?", { total: "i" }, "B", r`{total: ([@B[] | select(.data_compra >= "2027-04-05" and .data_compra <= "2027-04-11")] | length)}`],
    ["Ja tenim el Catan?", { ho_tenim: "b" }, "B", r`{ho_tenim: (([@B[] | select(.joc | ascii_downcase | contains("catan"))] | length) > 0)}`],
    ["Quin és el joc més car que tenim i de qui és?", { joc: "s", qui: "s" }, "B", r`@B | max_by(.euros) | {joc: .joc, qui: .qui_el_te}`],
    ["Quant hem gastat i quant ens costaria el que falta?", { gastat: "n", falta: "n" }, "AB", r`{gastat: (([@B[] | .euros] | add) // 0), falta: (([@A[] | .preu] | add) // 0)}`],
    ["Quant triga una partida de Risk?", { minuts: "i" }, "", null],
  ]);

// ---------- 4. Lliga de futbol sala
tool("Lliga de futbol sala",
  q("partits_programats", "Torna els partits que encara hem de jugar: data, hora, rival i camp.", [
    { data: "2027-04-13", hora: "21:30", rival: "Els Tigres", camp: "Poliesportiu Nord" },
    { data: "2027-04-16", hora: "20:00", rival: "Racó FC", camp: "Pavelló Vell" },
    { data: "2027-04-17", hora: "11:00", rival: "Sant Pere FC", camp: "Camp de la Mar" },
    { data: "2027-04-21", hora: "21:00", rival: "Els Tigres", camp: "Pavelló Vell" },
    { data: "2027-04-24", hora: "18:30", rival: "Gràcia Futsal", camp: "Poliesportiu Nord" },
    { data: "2027-04-28", hora: "20:30", rival: "Racó FC", camp: "Camp de la Mar" },
    { data: "2027-05-05", hora: "21:00", rival: "Sant Pere FC", camp: "Pavelló Vell" },
  ]),
  q("resultats_partits", "Torna els partits ja jugats: data, rival, gols nostres, gols del rival i la llista de qui va marcar.", [
    { data: "2027-03-06", rival: "Racó FC", gols_nostres: 3, gols_rival: 1, golejadors: ["Òscar", "Àngel", "Òscar"] },
    { data: "2027-03-13", rival: "Gràcia Futsal", gols_nostres: 2, gols_rival: 2, golejadors: ["Núria", "Èlia"] },
    { data: "2027-03-20", rival: "Els Tigres", gols_nostres: 0, gols_rival: 4, golejadors: [] },
    { data: "2027-03-27", rival: "Sant Pere FC", gols_nostres: 5, gols_rival: 2, golejadors: ["Òscar", "Òscar", "Íngrid", "Núria", "Àngel"] },
    { data: "2027-04-03", rival: "Racó FC", gols_nostres: 1, gols_rival: 0, golejadors: ["Úrsula"] },
    { data: "2027-04-07", rival: "Els Tigres", gols_nostres: 2, gols_rival: 3, golejadors: ["Èlia", "Òscar"] },
    { data: "2027-04-10", rival: "Gràcia Futsal", gols_nostres: 4, gols_rival: 4, golejadors: ["Àngel", "Àngel", "Núria", "Íngrid"] },
  ]),
  [
    ["A quina hora juguem divendres que ve?", { hora: "s" }, "A", r`first(@A[] | select(.data == "2027-04-16")) | {hora: .hora}`],
    ["Amb qui juguem dissabte?", { rival: "s" }, "A", r`first(@A[] | select(.data == "2027-04-17")) | {rival: .rival}`],
    ["Hi ha algun partit al Camp de la Mar la setmana que ve?", { n_hi_ha: "b" }, "A", r`{n_hi_ha: (([@A[] | select(.data >= "2027-04-19" and .data <= "2027-04-25" and (.camp | ascii_downcase | contains("camp de la mar")))] | length) > 0)}`],
    ["Quants gols vam marcar el 27 de març?", { gols: "i" }, "B", r`first(@B[] | select(.data == "2027-03-27")) | {gols: .gols_nostres}`],
    ["Qui va marcar contra el Racó FC el 3 d'abril?", { golejadors: "l" }, "B", r`first(@B[] | select((.rival | ascii_downcase) == "racó fc" and .data == "2027-04-03")) | {golejadors: .golejadors}`],
    ["Contra qui vam jugar el 10 d'abril?", { rival: "s" }, "B", r`first(@B[] | select(.data == "2027-04-10")) | {rival: .rival}`],
    ["A quin camp juguem el 28 d'abril?", { camp: "s" }, "A", r`first(@A[] | select(.data == "2027-04-28")) | {camp: .camp}`],
    ["A quina hora és el partit d'avui?", { hora: "s" }, "A", r`first(@A[] | select(.data == "2027-04-13")) | {hora: .hora}`],
    ["Quants partits ens queden?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quants partits hem jugat?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quants partits hem guanyat?", { total: "i" }, "B", r`{total: ([@B[] | select(.gols_nostres > .gols_rival)] | length)}`],
    ["Quants empats portem?", { total: "i" }, "B", r`{total: ([@B[] | select(.gols_nostres == .gols_rival)] | length)}`],
    ["Quants gols hem marcat en total?", { gols: "i" }, "B", r`{gols: (([@B[] | .gols_nostres] | add) // 0)}`],
    ["Quants gols ens han fet?", { gols: "i" }, "B", r`{gols: (([@B[] | .gols_rival] | add) // 0)}`],
    ["Qui guanyarà el partit de divendres?", { guanyador: "s" }, "", null],
    ["Quants gols ha marcat l'Òscar?", { gols: "i" }, "B", r`{gols: ([@B[] | .golejadors[] | select(ascii_downcase == "òscar")] | length)}`],
    ["Quins dies juguem al Pavelló Vell?", { dates: "l" }, "A", r`{dates: [@A[] | select(.camp | ascii_downcase | contains("pavelló vell")) | .data]}`],
    ["Contra quins equips hem perdut?", { rivals: "l" }, "B", r`{rivals: ([@B[] | select(.gols_nostres < .gols_rival) | .rival] | unique)}`],
    ["Contra qui juguem aquesta setmana?", { rivals: "l" }, "A", r`{rivals: [@A[] | select(.data >= "2027-04-12" and .data <= "2027-04-18") | .rival]}`],
    ["Quins partits tenim a finals de mes?", { dates: "l" }, "A", r`{dates: [@A[] | select(.data >= "2027-04-24" and .data <= "2027-04-30") | .data]}`],
    ["Contra qui vam jugar l'última vegada?", { rival: "s" }, "B", r`[@B[] | select(.data <= "2027-04-13")] | max_by(.data) | {rival: .rival}`],
    ["Contra qui juguem el pròxim cop?", { rival: "s" }, "A", r`[@A[] | select(.data >= "2027-04-13")] | min_by(.data) | {rival: .rival}`],
    ["Quina va ser la nostra golejada més gran?", { rival: "s", gols: "i" }, "B", r`@B | max_by(.gols_nostres) | {rival: .rival, gols: .gols_nostres}`],
    ["Quin dia vam marcar menys gols?", { data: "d" }, "B", r`@B | min_by(.gols_nostres) | {data: .data}`],
    ["Quants partits juguem aquesta setmana?", { total: "i" }, "A", r`{total: ([@A[] | select(.data >= "2027-04-12" and .data <= "2027-04-18")] | length)}`],
    ["Amb qui vam jugar dissabte passat?", { rival: "s" }, "B", r`first(@B[] | select(.data == "2027-04-10")) | {rival: .rival}`],
    ["Amb qui juguem d'aquí a tres dies?", { rival: "s" }, "A", r`first(@A[] | select(.data == "2027-04-16")) | {rival: .rival}`],
    ["Vam guanyar el partit del 3 d'abril?", { guanyat: "b" }, "B", r`first(@B[] | select(.data == "2027-04-03")) | {guanyat: (.gols_nostres > .gols_rival)}`],
    ["Quan jugarem la propera vegada contra el Racó FC i a quina hora?", { data: "d", hora: "s" }, "A", r`[@A[] | select((.rival | ascii_downcase) == "racó fc" and .data >= "2027-04-13")] | min_by(.data) | {data: .data, hora: .hora}`],
    ["Quants gols hem marcat i quants partits ens queden?", { gols: "i", partits: "i" }, "AB", r`{gols: (([@B[] | .gols_nostres] | add) // 0), partits: (@A | length)}`],
  ]);

// ---------- 5. Podcasts
tool("Podcasts",
  q("podcasts_pendents", "Torna els episodis de podcast que encara no hem escoltat: títol, programa, minuts, qui ho recomana i data en què es va afegir.", [
    { titol: "La nit dels llops", programa: "Misteris del Pirineu", minuts: 52, qui_ho_recomana: "Núria", data_afegit: "2027-03-22" },
    { titol: "El gat que parlava", programa: "Contes de nit", minuts: 25, qui_ho_recomana: "Àngel", data_afegit: "2027-03-30" },
    { titol: "Per què dormim", programa: "Ciència en curt", minuts: 38, qui_ho_recomana: "Èlia", data_afegit: "2027-04-02" },
    { titol: "Eleccions al barri", programa: "Ràdio Veïns", minuts: 65, qui_ho_recomana: "Òscar", data_afegit: "2027-04-06" },
    { titol: "La història del pa", programa: "Ciència en curt", minuts: 33, qui_ho_recomana: "Úrsula", data_afegit: "2027-04-09" },
    { titol: "El crim de la masia", programa: "Misteris del Pirineu", minuts: 48, qui_ho_recomana: "Íngrid", data_afegit: "2027-04-11" },
    { titol: "Entrevista a un fuster", programa: "Ràdio Veïns", minuts: 41, qui_ho_recomana: "Núria", data_afegit: "2027-04-12" },
  ]),
  q("podcasts_escoltats", "Torna els episodis que ja hem escoltat: títol, programa, minuts, data en què els vam escoltar i què en vam pensar.", [
    { titol: "Els estels", programa: "Ciència en curt", minuts: 30, data_escoltat: "2027-03-08", opinio: "molt bo" },
    { titol: "Una nit a la torre", programa: "Misteris del Pirineu", minuts: 55, data_escoltat: "2027-03-15", opinio: "bo" },
    { titol: "El drac dormilega", programa: "Contes de nit", minuts: 20, data_escoltat: "2027-03-29", opinio: "normal" },
    { titol: "Pressupostos", programa: "Ràdio Veïns", minuts: 70, data_escoltat: "2027-04-03", opinio: "avorrit" },
    { titol: "El mar profund", programa: "Ciència en curt", minuts: 36, data_escoltat: "2027-04-08", opinio: "molt bo" },
    { titol: "Les fades del bosc", programa: "Contes de nit", minuts: 22, data_escoltat: "2027-04-11", opinio: "bo" },
    { titol: "Veus del pou", programa: "Misteris del Pirineu", minuts: 50, data_escoltat: "2027-04-12", opinio: "normal" },
  ]),
  [
    ["Quant dura La nit dels llops?", { minuts: "i" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("nit dels llops"))) | {minuts: .minuts}`],
    ["Qui va recomanar La història del pa?", { qui: "s" }, "A", r`first(@A[] | select(.titol | ascii_downcase | contains("història del pa"))) | {qui: .qui_ho_recomana}`],
    ["Hi ha res de misteri per escoltar?", { n_hi_ha: "b" }, "A", r`{n_hi_ha: (([@A[] | select(.programa | ascii_downcase | contains("misteri"))] | length) > 0)}`],
    ["Què en vam pensar de Pressupostos?", { opinio: "s" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("pressupostos"))) | {opinio: .opinio}`],
    ["Quan vam escoltar El mar profund?", { data: "d" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("mar profund"))) | {data: .data_escoltat}`],
    ["Quin podcast ha recomanat l'Èlia?", { titol: "s" }, "A", r`first(@A[] | select((.qui_ho_recomana | ascii_downcase) == "èlia")) | {titol: .titol}`],
    ["Quant va durar Veus del pou?", { minuts: "i" }, "B", r`first(@B[] | select(.titol | ascii_downcase | contains("veus del pou"))) | {minuts: .minuts}`],
    ["Quin episodi ha recomanat l'Àngel?", { titol: "s" }, "A", r`first(@A[] | select((.qui_ho_recomana | ascii_downcase) == "àngel")) | {titol: .titol}`],
    ["Quants podcasts queden?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quants n'hem escoltat?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quants episodis de Ciència en curt tenim pendents?", { total: "i" }, "A", r`{total: ([@A[] | select(.programa | ascii_downcase | contains("ciència en curt"))] | length)}`],
    ["Quants ens han semblat molt bons?", { total: "i" }, "B", r`{total: ([@B[] | select((.opinio | ascii_downcase) == "molt bo")] | length)}`],
    ["Quants minuts ens queden per escoltar?", { minuts: "i" }, "A", r`{minuts: (([@A[] | .minuts] | add) // 0)}`],
    ["Quant de temps hem passat escoltant?", { minuts: "i" }, "B", r`{minuts: (([@B[] | .minuts] | add) // 0)}`],
    ["Quin podcast és el més popular del país?", { titol: "s" }, "", null],
    ["Quants minuts duen els episodis que ha recomanat la Núria?", { minuts: "i" }, "A", r`{minuts: (([@A[] | select((.qui_ho_recomana | ascii_downcase) == "núria") | .minuts] | add) // 0)}`],
    ["Quins episodis de Misteris del Pirineu falten?", { titols: "l" }, "A", r`{titols: [@A[] | select(.programa | ascii_downcase | contains("misteris del pirineu")) | .titol]}`],
    ["Quins episodis ens han agradat?", { titols: "l" }, "B", r`{titols: [@B[] | select(.opinio | ascii_downcase | contains("bo")) | .titol]}`],
    ["Quins episodis vam escoltar al març?", { titols: "l" }, "B", r`{titols: [@B[] | select(.data_escoltat >= "2027-03-01" and .data_escoltat <= "2027-03-31") | .titol]}`],
    ["Quins episodis curts, de menys de 35 minuts, ens falten?", { titols: "l" }, "A", r`{titols: [@A[] | select(.minuts < 35) | .titol]}`],
    ["Quin és l'episodi més llarg que queda?", { titol: "s", minuts: "i" }, "A", r`@A | max_by(.minuts) | {titol: .titol, minuts: .minuts}`],
    ["Quin va ser l'últim que vam escoltar?", { titol: "s" }, "B", r`[@B[] | select(.data_escoltat <= "2027-04-13")] | max_by(.data_escoltat) | {titol: .titol}`],
    ["Quin és el que fa més temps que espera?", { titol: "s" }, "A", r`@A | min_by(.data_afegit) | {titol: .titol}`],
    ["Què vam escoltar ahir?", { titol: "s" }, "B", r`first(@B[] | select(.data_escoltat == "2027-04-12")) | {titol: .titol}`],
    ["Què hem escoltat aquesta setmana?", { titols: "l" }, "B", r`{titols: [@B[] | select(.data_escoltat >= "2027-04-12" and .data_escoltat <= "2027-04-18") | .titol]}`],
    ["Què es va afegir abans-d'ahir?", { titol: "s" }, "A", r`first(@A[] | select(.data_afegit == "2027-04-11")) | {titol: .titol}`],
    ["Quants episodis s'han afegit els últims 7 dies?", { total: "i" }, "A", r`{total: ([@A[] | select(.data_afegit >= "2027-04-06" and .data_afegit <= "2027-04-13")] | length)}`],
    ["Ja hem escoltat Pressupostos?", { escoltat: "b" }, "B", r`{escoltat: (([@B[] | select(.titol | ascii_downcase | contains("pressupostos"))] | length) > 0)}`],
    ["Quin és l'episodi pendent més curt i qui el va recomanar?", { titol: "s", qui: "s" }, "A", r`@A | min_by(.minuts) | {titol: .titol, qui: .qui_ho_recomana}`],
    ["Quants minuts hem escoltat i quants en queden?", { escoltats: "i", pendents: "i" }, "AB", r`{escoltats: (([@B[] | .minuts] | add) // 0), pendents: (([@A[] | .minuts] | add) // 0)}`],
  ]);

// ---------- 6. Receptes
tool("Receptes",
  q("receptes_per_provar", "Torna les receptes que encara volem provar: plat, qui l'ha proposat, dificultat, minuts de preparació i data en què es va apuntar.", [
    { plat: "Cargols a la llauna", qui_ho_proposa: "Òscar", dificultat: "difícil", minuts: 90, data_apuntada: "2027-03-16" },
    { plat: "Escudella", qui_ho_proposa: "Núria", dificultat: "mitjana", minuts: 150, data_apuntada: "2027-03-24" },
    { plat: "Crema catalana", qui_ho_proposa: "Èlia", dificultat: "fàcil", minuts: 40, data_apuntada: "2027-04-01" },
    { plat: "Mongetes amb botifarra", qui_ho_proposa: "Àngel", dificultat: "fàcil", minuts: 45, data_apuntada: "2027-04-03" },
    { plat: "Fideuà", qui_ho_proposa: "Úrsula", dificultat: "mitjana", minuts: 70, data_apuntada: "2027-04-07" },
    { plat: "Canelons", qui_ho_proposa: "Íngrid", dificultat: "difícil", minuts: 120, data_apuntada: "2027-04-10" },
    { plat: "Coca de recapte", qui_ho_proposa: "Núria", dificultat: "mitjana", minuts: 60, data_apuntada: "2027-04-12" },
  ]),
  q("receptes_cuinades", "Torna els plats que ja hem cuinat: plat, qui l'ha cuinat, data, nombre de comensals i nota.", [
    { plat: "Paella", qui_ha_cuinat: "Àngel", data: "2027-03-07", comensals: 6, nota: 8 },
    { plat: "Truita de patates", qui_ha_cuinat: "Èlia", data: "2027-03-14", comensals: 4, nota: 9 },
    { plat: "Xató", qui_ha_cuinat: "Núria", data: "2027-03-21", comensals: 8, nota: 7 },
    { plat: "Suquet de peix", qui_ha_cuinat: "Òscar", data: "2027-03-28", comensals: 5, nota: 6 },
    { plat: "Escalivada", qui_ha_cuinat: "Úrsula", data: "2027-04-04", comensals: 3, nota: 8 },
    { plat: "Arròs negre", qui_ha_cuinat: "Òscar", data: "2027-04-09", comensals: 6, nota: 9 },
    { plat: "Flam", qui_ha_cuinat: "Íngrid", data: "2027-04-11", comensals: 4, nota: 7 },
  ]),
  [
    ["Quant es triga a fer l'escudella?", { minuts: "i" }, "A", r`first(@A[] | select(.plat | ascii_downcase | contains("escudella"))) | {minuts: .minuts}`],
    ["Quina dificultat té la fideuà?", { dificultat: "s" }, "A", r`first(@A[] | select(.plat | ascii_downcase | contains("fideuà"))) | {dificultat: .dificultat}`],
    ["Qui va proposar els canelons?", { qui: "s" }, "A", r`first(@A[] | select(.plat | ascii_downcase | contains("canelons"))) | {qui: .qui_ho_proposa}`],
    ["Qui va fer la paella?", { qui: "s" }, "B", r`first(@B[] | select(.plat | ascii_downcase | contains("paella"))) | {qui: .qui_ha_cuinat}`],
    ["Quants comensals vam ser al xató?", { comensals: "i" }, "B", r`first(@B[] | select(.plat | ascii_downcase | contains("xató"))) | {comensals: .comensals}`],
    ["Hem cuinat alguna cosa amb arròs?", { n_hi_ha: "b" }, "B", r`{n_hi_ha: (([@B[] | select(.plat | ascii_downcase | contains("arròs"))] | length) > 0)}`],
    ["Quina nota va treure la truita de patates?", { nota: "i" }, "B", r`first(@B[] | select(.plat | ascii_downcase | contains("truita"))) | {nota: .nota}`],
    ["Quin plat va apuntar l'Èlia?", { plat: "s" }, "A", r`first(@A[] | select((.qui_ho_proposa | ascii_downcase) == "èlia")) | {plat: .plat}`],
    ["Quantes receptes ens falten per provar?", { total: "i" }, "A", r`{total: (@A | length)}`],
    ["Quants plats hem cuinat?", { total: "i" }, "B", r`{total: (@B | length)}`],
    ["Quantes receptes difícils queden?", { total: "i" }, "A", r`{total: ([@A[] | select((.dificultat | ascii_downcase) == "difícil")] | length)}`],
    ["Quants plats ha fet l'Òscar?", { total: "i" }, "B", r`{total: ([@B[] | select((.qui_ha_cuinat | ascii_downcase) == "òscar")] | length)}`],
    ["Quants minuts de cuina ens esperen en total?", { minuts: "i" }, "A", r`{minuts: (([@A[] | .minuts] | add) // 0)}`],
    ["Quanta gent ha menjat en total als nostres plats?", { comensals: "i" }, "B", r`{comensals: (([@B[] | .comensals] | add) // 0)}`],
    ["Quina nota mitjana tenen els plats que hem fet?", { mitjana: "n" }, "B", r`{mitjana: ([@B[] | .nota] | add / length)}`],
    ["Quant val un quilo de gambes?", { euros: "n" }, "", null],
    ["Quines receptes són fàcils?", { plats: "l" }, "A", r`{plats: [@A[] | select((.dificultat | ascii_downcase) == "fàcil") | .plat]}`],
    ["Quins plats han tret un 8 o més?", { plats: "l" }, "B", r`{plats: [@B[] | select(.nota >= 8) | .plat]}`],
    ["Quins plats vam cuinar al març?", { plats: "l" }, "B", r`{plats: [@B[] | select(.data >= "2027-03-01" and .data <= "2027-03-31") | .plat]}`],
    ["Quines receptes es fan en menys d'una hora?", { plats: "l" }, "A", r`{plats: [@A[] | select(.minuts < 60) | .plat]}`],
    ["Quina és la recepta que més temps porta?", { plat: "s", minuts: "i" }, "A", r`@A | max_by(.minuts) | {plat: .plat, minuts: .minuts}`],
    ["Quin va ser l'últim plat que vam fer?", { plat: "s" }, "B", r`[@B[] | select(.data <= "2027-04-13")] | max_by(.data) | {plat: .plat}`],
    ["Quin plat va tenir la nota més baixa?", { plat: "s", nota: "i" }, "B", r`@B | min_by(.nota) | {plat: .plat, nota: .nota}`],
    ["Què vam cuinar abans-d'ahir?", { plat: "s" }, "B", r`first(@B[] | select(.data == "2027-04-11")) | {plat: .plat}`],
    ["Què vam cuinar divendres passat?", { plat: "s" }, "B", r`first(@B[] | select(.data == "2027-04-09")) | {plat: .plat}`],
    ["Quins plats hem fet la setmana passada?", { plats: "l" }, "B", r`{plats: [@B[] | select(.data >= "2027-04-05" and .data <= "2027-04-11") | .plat]}`],
    ["Quantes receptes s'han apuntat els últims 7 dies?", { total: "i" }, "A", r`{total: ([@A[] | select(.data_apuntada >= "2027-04-06" and .data_apuntada <= "2027-04-13")] | length)}`],
    ["Ja hem fet la crema catalana?", { feta: "b" }, "B", r`{feta: (([@B[] | select(.plat | ascii_downcase | contains("crema catalana"))] | length) > 0)}`],
    ["Quin plat va tenir més comensals i quants?", { plat: "s", comensals: "i" }, "B", r`@B | max_by(.comensals) | {plat: .plat, comensals: .comensals}`],
    ["Quants plats hem cuinat i quants en falten per provar?", { fets: "i", per_provar: "i" }, "AB", r`{fets: (@B | length), per_provar: (@A | length)}`],
  ]);

// ---------- write + verify
function r(s) { return s.raw[0]; }
const PRE = "def ascii_downcase: explode | map(if (. >= 65 and . <= 90) or (. >= 192 and . <= 222 and . != 215) then . + 32 else . end) | implode; ";
const recs = {};
for (const t of tools) for (const qq of t.queries) recs[qq.name] = qq.records;
let kept = [], dropped = 0, n = 0;
for (const ex of examples) {
  const tag = ++n;
  if (ex.filter === null) { kept.push(ex); console.log(tag, ex.question, "=> UNANSWERABLE"); continue; }
  const input = {}; for (const nm of ex.queries) input[nm] = recs[nm];
  let ok = true, out = "";
  try {
    out = execFileSync("jq", ["-c", PRE + ex.filter], { input: JSON.stringify(input), encoding: "utf8", stdio: ["pipe", "pipe", "pipe"] }).trim();
    const o = JSON.parse(out);
    const ks = Object.keys(o).sort().join(), ps = Object.keys(ex.schema.properties).sort().join();
    if (ks !== ps || Object.values(o).some(v => v === null)) ok = false;
  } catch (e) { ok = false; out = "ERR " + (e.stderr || e.message); }
  console.log(tag, ex.tool.slice(0, 4), ok ? "" : "FAIL", ex.question, "=>", out);
  if (ok) kept.push(ex); else dropped++;
}
const outEx = kept.map(({ tool, ...rest }) => rest);
fs.writeFileSync("t42.json", JSON.stringify({ date: DATE, tools, examples: outEx }, null, 1));
console.log("done", kept.length, "dropped", dropped);
