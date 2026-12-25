const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const receptes = rows(["nom","categoria","qui_la_fa","minuts","darrera_vegada","nota"], [
 ["Canelons de la Roser","pasta","Roser",90,"2026-08-30",5],
 ["Escudella","cullera","Jordi",150,"2026-08-16",4],
 ["Truita de patates","ous","Marta",30,"2026-09-05",4],
 ["Crema de carbassa","sopes","Marta",45,"2026-09-01",3],
 ["Fideuà","arrossos","Jordi",60,"2026-08-23",5],
 ["Mongetes amb botifarra","cullera","Roser",75,"2026-08-09",4],
 ["Croquetes de pollastre","fregits","Roser",80,"2026-08-02",5],
 ["Amanida de cigrons","amanides","Marta",15,"2026-09-06",3],
 ["Arròs negre","arrossos","Jordi",70,"2026-07-31",4],
 ["Crema catalana","postres","Roser",40,"2026-08-29",5]]);
const menu_setmana = rows(["dia","plat","qui_cuina"], [
 ["2026-09-07","Amanida de cigrons","Marta"],["2026-09-08","Fideuà","Jordi"],["2026-09-09","Crema de carbassa","Marta"],
 ["2026-09-10","Canelons de la Roser","Roser"],["2026-09-11","Truita de patates","Marta"],["2026-09-12","Arròs negre","Jordi"],["2026-09-13","Escudella","Jordi"]]);
const tool = {name:"Capsa de receptes", queries:[
 {name:"receptes", description:"Torna les receptes guardades: nom, categoria, qui la fa, minuts que triga, data de la darrera vegada que es va fer i nota de l'1 al 5.", records:receptes},
 {name:"menu_setmana", description:"Torna el menú d'aquesta setmana: el dia, el plat i qui cuina.", records:menu_setmana}]};
const r = "receptes", m = "menu_setmana";
E("Quants minuts porta la fideuà?", [["minuts","integer"]], [r], lk(r, eq("nom","fideuà"), "minuts"));
E("Qui fa l'escudella normalment?", [["qui","string"]], [r], lk(r, eq("nom","escudella"), "qui", "qui_la_fa"));
E("Quan vam fer per última vegada les croquetes?", [["data","date"]], [r], lk(r, has("nom","croquetes"), "data", "darrera_vegada"));
E("Quina nota té l'arròs negre?", [["nota","number"]], [r], lk(r, eq("nom","arròs negre"), "nota"));
E("De quina categoria és la crema catalana?", [["categoria","string"]], [r], lk(r, eq("nom","crema catalana"), "categoria"));
E("Temps de preparació de la crema de carbassa", [["minuts","integer"]], [r], lk(r, eq("nom","crema de carbassa"), "minuts"));
E("Quan vam menjar per última vegada les mongetes amb botifarra?", [["data","date"]], [r], lk(r, has("nom","mongetes"), "data", "darrera_vegada"));
E("L'amanida de cigrons es fa en menys de 20 minuts?", [["rapida","boolean"]], [r], lkv(r, has("nom","amanida"), "rapida", ".minuts < 20"));
E("Quantes receptes tenim guardades?", [["total","integer"]], [r], cnt(r));
E("Nombre de receptes d'arrossos", [["total","integer"]], [r], cnt(r, eq("categoria","arrossos")));
E("Quantes en fa la Roser?", [["total","integer"]], [r], cnt(r, eq("qui_la_fa","roser")));
E("Quantes receptes tenen cinc estrelles?", [["total","integer"]], [r], cnt(r, ".nota == 5"));
E("Quin temps total em porten les receptes del Jordi?", [["minuts","number"]], [r], sm(r, eq("qui_la_fa","jordi"), "minuts", "minuts"));
E("De mitjana, quant triga una recepte de la Marta?", [["minuts_mitjans","number"]], [r], av(r, eq("qui_la_fa","marta"), "minuts", "minuts_mitjans"));
E("Nota mitjana de totes les receptes", [["nota_mitjana","number"]], [r], av(r, null, "nota", "nota_mitjana"));
E("Si cuino tots els plats de cullera, quants minuts són?", [["minuts","number"]], [r], sm(r, eq("categoria","cullera"), "minuts", "minuts"));
E("Quines receptes són d'arrossos?", [["receptes","strings"]], [r], ls(r, eq("categoria","arrossos"), "nom", "receptes"));
E("Què puc fer en menys de 35 minuts?", [["plats","strings"]], [r], ls(r, ".minuts < 35", "nom", "plats"));
E("Llista de plats que prepara la Roser", [["plats","strings"]], [r], ls(r, eq("qui_la_fa","roser"), "nom", "plats"));
E("Quins plats tenen només un 3 de nota?", [["plats","strings"]], [r], ls(r, ".nota == 3", "nom", "plats"));
E("Quina és la recepte més llarga?", [["nom","string"]], [r], mx(r, "max", "minuts", ["nom"]));
E("Quin plat es fa més de pressa?", [["nom","string"]], [r], mx(r, "min", "minuts", ["nom"]));
E("Quin plat vam fer més recentment?", [["nom","string"]], [r], mx(r, "max", "darrera_vegada", ["nom"], '.darrera_vegada <= "2026-09-07"'));
E("Total de receptes fetes durant aquest mes", [["total","integer"]], [r], cnt(r, rng("darrera_vegada","2026-09-01","2026-09-30")));
E("Què cuinem demà?", [["plat","string"]], [m], lk(m, '.dia == "2026-09-08"', "plat"));
E("Quins plats vam fer els últims 7 dies?", [["plats","strings"]], [r], ls(r, rng("darrera_vegada","2026-09-01","2026-09-07"), "nom", "plats"));
E("Qui s'encarrega de cuinar avui?", [["qui","string"]], [m], lk(m, '.dia == "2026-09-07"', "qui", "qui_cuina"));
E("Què farem de menjar aquesta setmana?", [["plats","strings"]], [m], ls(m, rng("dia","2026-09-07","2026-09-13"), "plat", "plats"));
E("Quin és el plat més ràpid i quants minuts porta?", [["nom","string"],["minuts","integer"]], [r], mx(r, "min", "minuts", ["nom","minuts"]));
E("Quantes receptes té el Jordi i quant de temps sumen?", [["total","integer"],["minuts","number"]], [r], `{total: ([${L.sel(r, eq("qui_la_fa","jordi"))}] | length), minuts: (([${L.sel(r, eq("qui_la_fa","jordi"))} | .minuts] | add) // 0)}`);
E("Què cuinem demà i quants kg d'arròs ens queden?", [["plat","string"],["quantitat","number"]], [m,"existencies"], `{plat: (first(${L.sel(m, '.dia == "2026-09-08"')}) | .plat), quantitat: (first(${L.sel("existencies", has("producte","arròs"))}) | .quantitat)}`);
E("Quant costa fer les croquetes?", [["euros","number"]], [], null);
module.exports = {tool, examples};
