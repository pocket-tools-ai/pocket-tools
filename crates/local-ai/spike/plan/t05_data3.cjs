const R = String.raw;
const tools = [], examples = [];
const ex = (question, schema, queries, filter) => examples.push({ question, schema, queries, filter });

// ---------- Tool 5: Biblioteca d'eines ----------
tools.push({ name: "Biblioteca d'eines", queries: [
 { name: "prestecs_eines", description: "Llista dels préstecs d'eines de la biblioteca del barri, amb l'eina, qui la té, el dia que va sortir, el dia que s'ha de tornar, si ja s'ha tornat i el dipòsit en euros.",
  records: [
  {eina:"Trepant",qui_ho_te:"Joan Serra",data_prestec:"2026-08-20",data_retorn:"2026-08-27",retornada:true,deposit_euros:10},
  {eina:"Pala i pic",qui_ho_te:"Ramon Gil",data_prestec:"2026-08-24",data_retorn:"2026-08-31",retornada:true,deposit_euros:10},
  {eina:"Escala de tisora",qui_ho_te:"Marta Cases",data_prestec:"2026-08-28",data_retorn:"2026-09-04",retornada:true,deposit_euros:15},
  {eina:"Serra de calar",qui_ho_te:"Pau Vidal",data_prestec:"2026-09-02",data_retorn:"2026-09-09",retornada:true,deposit_euros:10},
  {eina:"Màquina de tallar gespa",qui_ho_te:"Núria Soler",data_prestec:"2026-09-05",data_retorn:"2026-09-12",retornada:false,deposit_euros:20},
  {eina:"Trepant",qui_ho_te:"Anna Mas",data_prestec:"2026-09-10",data_retorn:"2026-09-17",retornada:true,deposit_euros:10},
  {eina:"Carretó",qui_ho_te:"Jordi Ferrer",data_prestec:"2026-09-15",data_retorn:"2026-09-22",retornada:false,deposit_euros:5},
  {eina:"Pistola de silicona",qui_ho_te:"Laia Roca",data_prestec:"2026-09-18",data_retorn:"2026-09-25",retornada:false,deposit_euros:5},
  {eina:"Escala de tisora",qui_ho_te:"Joan Serra",data_prestec:"2026-09-21",data_retorn:"2026-09-28",retornada:false,deposit_euros:15},
  {eina:"Pala i pic",qui_ho_te:"Montserrat Puig",data_prestec:"2026-09-23",data_retorn:"2026-09-30",retornada:false,deposit_euros:10},
  {eina:"Trepant",qui_ho_te:"Carme Pons",data_prestec:"2026-09-24",data_retorn:"2026-10-01",retornada:false,deposit_euros:10}]}]});

ex("Qui té la pistola de silicona?","qui:s",["prestecs_eines"],R`first(.prestecs_eines[] | select(.eina | ascii_downcase | contains("silicona"))) | {qui: .qui_ho_te}`);
ex("Quan ha de tornar l'escala en Joan?","data_retorn:d",["prestecs_eines"],R`first(.prestecs_eines[] | select((.qui_ho_te | ascii_downcase | contains("joan")) and (.eina | ascii_downcase | contains("escala")))) | {data_retorn: .data_retorn}`);
ex("Quant va deixar de fiança la Núria?","euros:i",["prestecs_eines"],R`first(.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("núria"))) | {euros: .deposit_euros}`);
ex("Què es va endur en Jordi?","eina:s",["prestecs_eines"],R`first(.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("jordi"))) | {eina: .eina}`);
ex("L'Anna ja ha tornat el trepant?","retornada:b",["prestecs_eines"],R`first(.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("anna"))) | {retornada: .retornada}`);
ex("Quin dia es va endur la pala la Montserrat?","data_prestec:d",["prestecs_eines"],R`first(.prestecs_eines[] | select((.qui_ho_te | ascii_downcase | contains("montserrat")) and (.eina | ascii_downcase | contains("pala")))) | {data_prestec: .data_prestec}`);
ex("Què té la Carme?","eina:s",["prestecs_eines"],R`first(.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("carme"))) | {eina: .eina}`);
ex("Quantes eines tenim fora ara mateix?","total:i",["prestecs_eines"],R`{total: ([.prestecs_eines[] | select(.retornada == false)] | length)}`);
ex("Quants préstecs hem fet en total?","total:i",["prestecs_eines"],R`{total: (.prestecs_eines | length)}`);
ex("Quantes vegades s'ha demanat el trepant?","total:i",["prestecs_eines"],R`{total: ([.prestecs_eines[] | select(.eina | ascii_downcase | contains("trepant"))] | length)}`);
ex("Quantes coses s'ha endut en Joan?","total:i",["prestecs_eines"],R`{total: ([.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("joan"))] | length)}`);
ex("Quants diners de fiança tenim guardats de les eines que no han tornat?","euros:i",["prestecs_eines"],R`{euros: (([.prestecs_eines[] | select(.retornada == false) | .deposit_euros] | add) // 0)}`);
ex("Quant deixen de fiança de mitjana per una escala?","mitjana:n",["prestecs_eines"],R`{mitjana: ([.prestecs_eines[] | select(.eina | ascii_downcase | contains("escala")) | .deposit_euros] | add / length)}`);
ex("Quants euros de fiança hem cobrat aquest mes?","euros:i",["prestecs_eines"],R`{euros: (([.prestecs_eines[] | select(.data_prestec >= "2026-09-01" and .data_prestec <= "2026-09-30") | .deposit_euros] | add) // 0)}`);
ex("Quants euros de fiança ha deixat en Joan en total?","euros:i",["prestecs_eines"],R`{euros: (([.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("joan")) | .deposit_euros] | add) // 0)}`);
ex("Qui ha de tornar alguna eina?","noms:a",["prestecs_eines"],R`{noms: [.prestecs_eines[] | select(.retornada == false) | .qui_ho_te]}`);
ex("Quines eines estan sortides?","eines:a",["prestecs_eines"],R`{eines: [.prestecs_eines[] | select(.retornada == false) | .eina]}`);
ex("Quines eines ha agafat en Joan?","eines:a",["prestecs_eines"],R`{eines: [.prestecs_eines[] | select(.qui_ho_te | ascii_downcase | contains("joan")) | .eina]}`);
ex("Quines eines demanen més de 10 euros de fiança?","eines:a",["prestecs_eines"],R`{eines: ([.prestecs_eines[] | select(.deposit_euros > 10) | .eina] | unique)}`);
ex("Quina eina té la fiança més alta?","eina:s,euros:i",["prestecs_eines"],R`.prestecs_eines | max_by(.deposit_euros) | {eina: .eina, euros: .deposit_euros}`);
ex("Quin va ser l'últim préstec?","eina:s,qui:s",["prestecs_eines"],R`[.prestecs_eines[] | select(.data_prestec <= "2026-09-24")] | max_by(.data_prestec) | {eina: .eina, qui: .qui_ho_te}`);
ex("Qui és el següent que ha de tornar alguna cosa?","qui:s,eina:s",["prestecs_eines"],R`[.prestecs_eines[] | select(.retornada == false and .data_retorn >= "2026-09-24")] | min_by(.data_retorn) | {qui: .qui_ho_te, eina: .eina}`);
ex("Què s'ha prestat aquesta setmana?","eines:a",["prestecs_eines"],R`{eines: [.prestecs_eines[] | select(.data_prestec >= "2026-09-21" and .data_prestec <= "2026-09-27") | .eina]}`);
ex("Quines eines s'han de tornar demà?","eines:a",["prestecs_eines"],R`{eines: [.prestecs_eines[] | select(.data_retorn == "2026-09-25") | .eina]}`);
ex("Quantes eines han sortit els últims 7 dies?","total:i",["prestecs_eines"],R`{total: ([.prestecs_eines[] | select(.data_prestec >= "2026-09-18" and .data_prestec <= "2026-09-24")] | length)}`);
ex("Qui es va endur alguna eina ahir?","noms:a",["prestecs_eines"],R`{noms: [.prestecs_eines[] | select(.data_prestec == "2026-09-23") | .qui_ho_te]}`);
ex("Quantes eines estan fora i quants diners de fiança fan?","total:i,euros:i",["prestecs_eines"],R`{total: ([.prestecs_eines[] | select(.retornada == false)] | length), euros: (([.prestecs_eines[] | select(.retornada == false) | .deposit_euros] | add) // 0)}`);
ex("Qui té el carretó i quan l'ha de tornar?","qui:s,data_retorn:d",["prestecs_eines"],R`first(.prestecs_eines[] | select(.eina | ascii_downcase | contains("carretó"))) | {qui: .qui_ho_te, data_retorn: .data_retorn}`);
ex("Quantes eines no han tornat i quantes coses perdudes ningú no ha reclamat?","eines_fora:i,objectes_sense_reclamar:i",["prestecs_eines","objectes_perduts"],R`{eines_fora: ([.prestecs_eines[] | select(.retornada == false)] | length), objectes_sense_reclamar: ([.objectes_perduts[] | select(.reclamat == false)] | length)}`);
ex("Quin és el model del trepant que tenim?","model:s",[],null);

// ---------- Tool 6: Objectes perduts ----------
tools.push({ name: "Objectes perduts", queries: [
 { name: "objectes_perduts", description: "Llista d'objectes perduts i trobats al barri, amb l'objecte, on es va trobar, el dia, qui el va trobar, si ja l'han reclamat i el valor aproximat en euros.",
  records: [
  {objecte:"Paraigües negre",trobat_a:"Plaça Major",data_troballa:"2026-08-18",qui_el_va_trobar:"Marta Cases",reclamat:true,valor_euros:12},
  {objecte:"Claus amb clauer blau",trobat_a:"Portal del carrer Sant Pere",data_troballa:"2026-08-26",qui_el_va_trobar:"Joan Serra",reclamat:true,valor_euros:5},
  {objecte:"Ulleres de sol",trobat_a:"Parc de la Sínia",data_troballa:"2026-09-02",qui_el_va_trobar:"Anna Mas",reclamat:false,valor_euros:40},
  {objecte:"Jaqueta de nena",trobat_a:"Pati de l'escola",data_troballa:"2026-09-06",qui_el_va_trobar:"Núria Soler",reclamat:true,valor_euros:15},
  {objecte:"Guants de feina",trobat_a:"Hort comunitari",data_troballa:"2026-09-12",qui_el_va_trobar:"Pau Vidal",reclamat:false,valor_euros:8},
  {objecte:"Cartera marró",trobat_a:"Local del barri",data_troballa:"2026-09-16",qui_el_va_trobar:"Jordi Ferrer",reclamat:true,valor_euros:30},
  {objecte:"Mòbil amb funda verda",trobat_a:"Plaça Major",data_troballa:"2026-09-19",qui_el_va_trobar:"Laia Roca",reclamat:false,valor_euros:150},
  {objecte:"Bufanda de llana",trobat_a:"Parc de la Sínia",data_troballa:"2026-09-22",qui_el_va_trobar:"Montserrat Puig",reclamat:false,valor_euros:20},
  {objecte:"Claus de bicicleta",trobat_a:"Hort comunitari",data_troballa:"2026-09-23",qui_el_va_trobar:"Ramon Gil",reclamat:false,valor_euros:10},
  {objecte:"Paraigües blau",trobat_a:"Local del barri",data_troballa:"2026-09-24",qui_el_va_trobar:"Carme Pons",reclamat:false,valor_euros:12}]}]});

ex("On van trobar les ulleres de sol?","lloc:s",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("ulleres"))) | {lloc: .trobat_a}`);
ex("Qui va trobar el mòbil?","qui:s",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("mòbil"))) | {qui: .qui_el_va_trobar}`);
ex("Ja han vingut a buscar la cartera?","reclamat:b",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("cartera"))) | {reclamat: .reclamat}`);
ex("Quin dia va aparèixer la bufanda?","data:d",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("bufanda"))) | {data: .data_troballa}`);
ex("Què van trobar al pati de l'escola?","objecte:s",["objectes_perduts"],R`first(.objectes_perduts[] | select((.trobat_a | ascii_downcase) == "pati de l'escola")) | {objecte: .objecte}`);
ex("On van trobar el paraigües negre?","lloc:s",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("paraigües negre"))) | {lloc: .trobat_a}`);
ex("Qui va trobar les claus de la bici?","qui:s",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("bicicleta"))) | {qui: .qui_el_va_trobar}`);
ex("Quantes coses ningú no ha reclamat?","total:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select(.reclamat == false)] | length)}`);
ex("Quantes coses hi ha a la llista de perduts?","total:i",["objectes_perduts"],R`{total: (.objectes_perduts | length)}`);
ex("Quantes coses han trobat a la plaça major?","total:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select((.trobat_a | ascii_downcase) == "plaça major")] | length)}`);
ex("Quants paraigües tenim?","total:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select(.objecte | ascii_downcase | contains("paraigües"))] | length)}`);
ex("Quant valen les coses que encara no ha reclamat ningú?","euros:i",["objectes_perduts"],R`{euros: (([.objectes_perduts[] | select(.reclamat == false) | .valor_euros] | add) // 0)}`);
ex("Quin valor tenen de mitjana les coses perdudes?","mitjana:n",["objectes_perduts"],R`{mitjana: ([.objectes_perduts[] | .valor_euros] | add / length)}`);
ex("Quants euros valen les coses trobades aquest mes?","euros:i",["objectes_perduts"],R`{euros: (([.objectes_perduts[] | select(.data_troballa >= "2026-09-01" and .data_troballa <= "2026-09-30") | .valor_euros] | add) // 0)}`);
ex("Quant val tot el que s'ha trobat al parc?","euros:i",["objectes_perduts"],R`{euros: (([.objectes_perduts[] | select(.trobat_a | ascii_downcase | contains("parc")) | .valor_euros] | add) // 0)}`);
ex("Què hi ha encara per reclamar?","objectes:a",["objectes_perduts"],R`{objectes: [.objectes_perduts[] | select(.reclamat == false) | .objecte]}`);
ex("Què han trobat a l'hort?","objectes:a",["objectes_perduts"],R`{objectes: [.objectes_perduts[] | select((.trobat_a | ascii_downcase) | contains("hort")) | .objecte]}`);
ex("On s'ha trobat coses?","llocs:a",["objectes_perduts"],R`{llocs: ([.objectes_perduts[] | .trobat_a] | unique)}`);
ex("Quines coses valen més de 25 euros?","objectes:a",["objectes_perduts"],R`{objectes: [.objectes_perduts[] | select(.valor_euros > 25) | .objecte]}`);
ex("Quin és l'objecte més valuós?","objecte:s,euros:i",["objectes_perduts"],R`.objectes_perduts | max_by(.valor_euros) | {objecte: .objecte, euros: .valor_euros}`);
ex("Què és el darrer que han trobat i on?","objecte:s,lloc:s",["objectes_perduts"],R`[.objectes_perduts[] | select(.data_troballa <= "2026-09-24")] | max_by(.data_troballa) | {objecte: .objecte, lloc: .trobat_a}`);
ex("Quina és la cosa més antiga que encara no ha reclamat ningú?","objecte:s,data:d",["objectes_perduts"],R`[.objectes_perduts[] | select(.reclamat == false)] | min_by(.data_troballa) | {objecte: .objecte, data: .data_troballa}`);
ex("Què han trobat aquesta setmana?","objectes:a",["objectes_perduts"],R`{objectes: [.objectes_perduts[] | select(.data_troballa >= "2026-09-21" and .data_troballa <= "2026-09-27") | .objecte]}`);
ex("Què van trobar ahir?","objectes:a",["objectes_perduts"],R`{objectes: [.objectes_perduts[] | select(.data_troballa == "2026-09-23") | .objecte]}`);
ex("Quantes coses hem trobat els últims 7 dies?","total:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select(.data_troballa >= "2026-09-18" and .data_troballa <= "2026-09-24")] | length)}`);
ex("Quantes coses van trobar la setmana passada?","total:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select(.data_troballa >= "2026-09-14" and .data_troballa <= "2026-09-20")] | length)}`);
ex("Quantes coses estan sense reclamar i quant valen?","total:i,euros:i",["objectes_perduts"],R`{total: ([.objectes_perduts[] | select(.reclamat == false)] | length), euros: (([.objectes_perduts[] | select(.reclamat == false) | .valor_euros] | add) // 0)}`);
ex("On van trobar el mòbil i qui el va trobar?","lloc:s,qui:s",["objectes_perduts"],R`first(.objectes_perduts[] | select(.objecte | ascii_downcase | contains("mòbil"))) | {lloc: .trobat_a, qui: .qui_el_va_trobar}`);
ex("Quantes coses han trobat a l'hort i quantes parcel·les hi ha?","objectes_a_l_hort:i,parceles:i",["objectes_perduts","parceles_hort"],R`{objectes_a_l_hort: ([.objectes_perduts[] | select((.trobat_a | ascii_downcase) | contains("hort"))] | length), parceles: (.parceles_hort | length)}`);
ex("De qui són les ulleres de sol?","propietari:s",[],null);

module.exports = { tools, examples };
