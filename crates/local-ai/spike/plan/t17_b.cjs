const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const existencies = rows(["producte","quantitat","unitat","caduca","lloc"], [
 ["Arròs bomba",2,"kg","2026-10-10","prestatge alt"],
 ["Llentilles",3,"bosses","2026-09-30","prestatge alt"],
 ["Oli d'oliva",4,"litres","2026-10-15","armari de baix"],
 ["Tomàquet triturat",6,"pots","2026-09-12","armari de baix"],
 ["Llet",8,"litres","2026-09-05","armari de baix"],
 ["Macarrons",5,"paquets","2026-09-20","prestatge alt"],
 ["Galetes maria",3,"paquets","2026-08-28","prestatge mig"],
 ["Cigrons cuits",7,"pots","2026-10-02","armari de baix"],
 ["Cafè mòlt",2,"paquets","2026-09-09","prestatge mig"],
 ["Mel",1,"pots","2026-10-17","prestatge mig"]]);
const per_comprar = rows(["producte","qui_ho_demana","urgent"], [
 ["Llet","Anna",true],["Cafè mòlt","Pere",true],["Iogurts","Anna",false],["Pa de motlle","Pere",false],["Plàtans","Laia",false],["Sucre","Anna",true]]);
const tool = {name:"Rebost de casa", queries:[
 {name:"existencies", description:"Torna els productes del rebost: nom del producte, quantitat, unitat, data de caducitat i on es guarda.", records:existencies},
 {name:"per_comprar", description:"Torna la llista de la compra: el producte, qui el demana i si és urgent.", records:per_comprar}]};
const x = "existencies", p = "per_comprar";
E("Quantes bosses de llentilles ens queden?", [["bosses","integer"]], [x], lk(x, eq("producte","llentilles"), "bosses", "quantitat"));
E("On guardem el cafè?", [["lloc","string"]], [x], lk(x, has("producte","cafè"), "lloc"));
E("Quan caduca la mel?", [["data","date"]], [x], lk(x, eq("producte","mel"), "data", "caduca"));
E("Quin dia es fa malbé el tomàquet triturat?", [["data","date"]], [x], lk(x, eq("producte","tomàquet triturat"), "data", "caduca"));
E("Ja ha caducat la llet?", [["caducada","boolean"]], [x], lkv(x, eq("producte","llet"), "caducada", '.caduca < "2026-09-07"'));
E("Quina unitat fem servir per comptar l'oli?", [["unitat","string"]], [x], lk(x, has("producte","oli"), "unitat"));
E("Quants pots de cigrons hi ha?", [["pots","integer"]], [x], lk(x, has("producte","cigrons"), "pots", "quantitat"));
E("Qui va demanar els iogurts?", [["qui","string"]], [p], lk(p, eq("producte","iogurts"), "qui", "qui_ho_demana"));
E("Quants productes diferents hi ha al rebost?", [["total","integer"]], [x], cnt(x));
E("Nombre de productes a l'armari de baix", [["total","integer"]], [x], cnt(x, eq("lloc","armari de baix")));
E("Quantes coses hem de comprar?", [["total","integer"]], [p], cnt(p));
E("Quantes de les coses per comprar són urgents?", [["total","integer"]], [p], cnt(p, ".urgent == true"));
E("Quants litres de líquid tenim en total?", [["litres","number"]], [x], sm(x, eq("unitat","litres"), "quantitat", "litres"));
E("Total de paquets al rebost", [["paquets","number"]], [x], sm(x, eq("unitat","paquets"), "quantitat", "paquets"));
E("De mitjana, quantes unitats tenim de cada cosa?", [["mitjana","number"]], [x], av(x, null, "quantitat", "mitjana"));
E("Quants pots tenim en total?", [["pots","number"]], [x], sm(x, eq("unitat","pots"), "quantitat", "pots"));
E("Què hi ha al prestatge alt?", [["productes","strings"]], [x], ls(x, eq("lloc","prestatge alt"), "producte", "productes"));
E("Què ha demanat l'Anna?", [["productes","strings"]], [p], ls(p, eq("qui_ho_demana","anna"), "producte", "productes"));
E("Llista de coses urgents per comprar", [["productes","strings"]], [p], ls(p, ".urgent == true", "producte", "productes"));
E("Quins productes tenim en menys de 3 unitats?", [["productes","strings"]], [x], ls(x, ".quantitat < 3", "producte", "productes"));
E("De què en tenim més?", [["producte","string"]], [x], mx(x, "max", "quantitat", ["producte"]));
E("Què és el següent que caduca?", [["producte","string"]], [x], mx(x, "min", "caduca", ["producte"], '.caduca >= "2026-09-07"'));
E("Quin és l'últim producte que ha caducat?", [["producte","string"]], [x], mx(x, "max", "caduca", ["producte"], '.caduca <= "2026-09-07"'));
E("Què caduca aquesta setmana?", [["productes","strings"]], [x], ls(x, rng("caduca","2026-09-07","2026-09-13"), "producte", "productes"));
E("Quants productes caduquen la setmana que ve?", [["total","integer"]], [x], cnt(x, rng("caduca","2026-09-14","2026-09-20")));
E("Què va caducar la setmana passada?", [["productes","strings"]], [x], ls(x, rng("caduca","2026-08-31","2026-09-06"), "producte", "productes"));
E("Llista de productes que caduquen durant aquest mes", [["productes","strings"]], [x], ls(x, rng("caduca","2026-09-01","2026-09-30"), "producte", "productes"));
E("Quants productes hi ha i quants paquets sumen?", [["productes","integer"],["paquets","number"]], [x], `{productes: (.${x} | length), paquets: (([${L.sel(x, eq("unitat","paquets"))} | .quantitat] | add) // 0)}`);
E("De què en tenim més i quant?", [["producte","string"],["quantitat","number"]], [x], mx(x, "max", "quantitat", ["producte","quantitat"]));
E("Quantes racions de croquetes hi ha al congelador i quants litres de llet queden?", [["racions","integer"],["litres","number"]], ["congelador",x], `{racions: (first(${L.sel("congelador", has("que","croquetes"))}) | .racions), litres: (first(${L.sel(x, eq("producte","llet"))}) | .quantitat)}`);
E("Quant ens va costar l'oli?", [["euros","number"]], [], null);
module.exports = {tool, examples};
