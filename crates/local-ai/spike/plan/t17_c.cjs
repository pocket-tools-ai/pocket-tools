const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const congelador = rows(["que","racions","congelat","qui","calaix"], [
 ["Croquetes",20,"2026-08-18","Roser","calaix 1"],
 ["Sofregit",6,"2026-09-02","Jordi","calaix 2"],
 ["Canelons",8,"2026-08-30","Roser","calaix 1"],
 ["Pollastre rostit",4,"2026-08-10","Marta","calaix 3"],
 ["Sopa de verdures",5,"2026-09-04","Marta","calaix 2"],
 ["Pa de pagès",3,"2026-08-22","Jordi","calaix 3"],
 ["Hamburgueses",12,"2026-07-30","Jordi","calaix 3"],
 ["Bacallà",4,"2026-09-06","Marta","calaix 1"],
 ["Salsa de tomàquet",10,"2026-08-25","Roser","calaix 2"],
 ["Pizza casolana",6,"2026-09-01","Jordi","calaix 1"]]);
const per_descongelar = rows(["dia","que","qui_ho_treu"], [
 ["2026-09-07","Bacallà","Marta"],["2026-09-08","Canelons","Roser"],["2026-09-09","Sopa de verdures","Marta"],
 ["2026-09-11","Pollastre rostit","Jordi"],["2026-09-13","Hamburgueses","Jordi"],["2026-09-15","Croquetes","Roser"]]);
const tool = {name:"Contingut del congelador", queries:[
 {name:"congelador", description:"Torna el que hi ha al congelador: el plat, les racions, el dia que es va congelar, qui el va congelar i en quin calaix és.", records:congelador},
 {name:"per_descongelar", description:"Torna el pla de descongelar: el dia, què es treu i qui ho treu.", records:per_descongelar}]};
const c = "congelador", d = "per_descongelar";
E("Quantes racions de croquetes tenim?", [["racions","integer"]], [c], lk(c, eq("que","croquetes"), "racions"));
E("Qui va congelar el bacallà?", [["qui","string"]], [c], lk(c, eq("que","bacallà"), "qui"));
E("A quin calaix és la salsa de tomàquet?", [["calaix","string"]], [c], lk(c, eq("que","salsa de tomàquet"), "calaix"));
E("Quan vam congelar el pollastre rostit?", [["data","date"]], [c], lk(c, eq("que","pollastre rostit"), "data", "congelat"));
E("Quantes hamburgueses queden?", [["racions","integer"]], [c], lk(c, has("que","hamburgueses"), "racions"));
E("On he deixat el pa de pagès?", [["calaix","string"]], [c], lk(c, eq("que","pa de pagès"), "calaix"));
E("Queden 5 racions de sopa de verdures o més?", [["suficients","boolean"]], [c], lkv(c, has("que","sopa"), "suficients", ".racions >= 5"));
E("Qui es treu el pollastre rostit del congelador?", [["qui","string"]], [d], lk(d, eq("que","pollastre rostit"), "qui", "qui_ho_treu"));
E("Quantes coses hi ha al congelador?", [["total","integer"]], [c], cnt(c));
E("Quantes coses va congelar la Marta?", [["total","integer"]], [c], cnt(c, eq("qui","marta")));
E("Nombre de plats al calaix 1", [["total","integer"]], [c], cnt(c, eq("calaix","calaix 1")));
E("Quants plats hem de descongelar?", [["total","integer"]], [d], cnt(d));
E("Total de racions que ha guardat el Jordi", [["racions","number"]], [c], sm(c, eq("qui","jordi"), "racions", "racions"));
E("Quantes racions hi ha en total?", [["racions","number"]], [c], sm(c, null, "racions", "racions"));
E("Quantes racions per plat tenim de mitjana?", [["mitjana","number"]], [c], av(c, null, "racions", "mitjana"));
E("Quantes racions hi ha al calaix 3?", [["racions","number"]], [c], sm(c, eq("calaix","calaix 3"), "racions", "racions"));
E("Què va congelar la Roser?", [["plats","strings"]], [c], ls(c, eq("qui","roser"), "que", "plats"));
E("Quins plats tenen només 4 racions o menys?", [["plats","strings"]], [c], ls(c, ".racions <= 4", "que", "plats"));
E("Llista del que hi ha al calaix 2", [["plats","strings"]], [c], ls(c, eq("calaix","calaix 2"), "que", "plats"));
E("Quins plats passen de 8 racions?", [["plats","strings"]], [c], ls(c, ".racions > 8", "que", "plats"));
E("De què tenim més racions?", [["plat","string"]], [c], mx(c, "max", "racions", [["plat","que"]]));
E("Què fa més temps que és al congelador?", [["plat","string"]], [c], mx(c, "min", "congelat", [["plat","que"]]));
E("Què vam congelar l'últim?", [["plat","string"]], [c], mx(c, "max", "congelat", [["plat","que"]], '.congelat <= "2026-09-07"'));
E("Què vam congelar la setmana passada?", [["plats","strings"]], [c], ls(c, rng("congelat","2026-08-31","2026-09-06"), "que", "plats"));
E("Què vam congelar ahir?", [["plats","strings"]], [c], ls(c, '.congelat == "2026-09-06"', "que", "plats"));
E("Què es treu demà del congelador?", [["plat","string"]], [d], lk(d, '.dia == "2026-09-08"', "plat", "que"));
E("Llista del que es descongela aquesta setmana", [["plats","strings"]], [d], ls(d, rng("dia","2026-09-07","2026-09-13"), "que", "plats"));
E("Quants plats descongelarem la setmana que ve?", [["total","integer"]], [d], cnt(d, rng("dia","2026-09-14","2026-09-20")));
E("Qui va congelar el bacallà i quan?", [["qui","string"],["data","date"]], [c], `first(${L.sel(c, eq("que","bacallà"))}) | {qui: .qui, data: .congelat}`);
E("Quantes racions de canelons hi ha i quan es descongelen?", [["racions","integer"],["dia","date"]], [c,d], `{racions: (first(${L.sel(c, eq("que","canelons"))}) | .racions), dia: (first(${L.sel(d, eq("que","canelons"))}) | .dia)}`);
E("Quantes racions de canelons tenim congelades i quantes en vam cuinar a la sessió?", [["congelades","integer"],["cuinades","integer"]], [c,"sessions_tanda"], `{congelades: (first(${L.sel(c, eq("que","canelons"))}) | .racions), cuinades: (first(${L.sel("sessions_tanda", has("plat","canelons"))}) | .racions)}`);
E("Quantes calories té la pizza casolana?", [["calories","number"]], [], null);
module.exports = {tool, examples};
