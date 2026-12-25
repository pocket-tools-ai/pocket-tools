const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const sessions_tanda = rows(["dia","plat","racions","qui_ho_cuina","hores"], [
 ["2026-08-02","Sofregit gran",16,"Jordi",2],
 ["2026-08-09","Albòndegues",30,"Roser",3],
 ["2026-08-16","Llenties estofades",12,"Marta",2],
 ["2026-08-23","Pollastre al forn",8,"Jordi",2],
 ["2026-08-30","Canelons",24,"Roser",4],
 ["2026-09-06","Mandonguilles amb sípia",14,"Roser",3],
 ["2026-09-13","Arròs de verdures",10,"Jordi",2],
 ["2026-09-20","Croquetes",40,"Roser",5],
 ["2026-09-27","Cigrons amb espinacs",12,"Marta",2],
 ["2026-10-04","Lasanya",20,"Jordi",3]]);
const compres_tanda = rows(["dia","botiga","euros","qui_compra"], [
 ["2026-08-22","Bonpreu",38.5,"Marta"],["2026-08-29","Bonpreu",42.5,"Roser"],["2026-09-05","Mercat de Sant Andreu",58,"Jordi"],
 ["2026-09-05","Carnisseria Ferrer",31.5,"Roser"],["2026-09-12","Bonpreu",47,"Marta"],["2026-09-19","Mercat de Sant Andreu",64.5,"Jordi"]]);
const tool = {name:"Cuinar en tanda", queries:[
 {name:"sessions_tanda", description:"Torna les sessions de cuinar en tanda: el dia, el plat, les racions que en surten, qui cuina i les hores que dura.", records:sessions_tanda},
 {name:"compres_tanda", description:"Torna les compres per a les sessions: el dia, la botiga, els euros pagats i qui fa la compra.", records:compres_tanda}]};
const s = "sessions_tanda", k = "compres_tanda";
E("Quantes racions fan els canelons?", [["racions","integer"]], [s], lk(s, eq("plat","canelons"), "racions"));
E("Qui cuina les croquetes?", [["qui","string"]], [s], lk(s, eq("plat","croquetes"), "qui", "qui_ho_cuina"));
E("Quantes hores porta la lasanya?", [["hores","integer"]], [s], lk(s, eq("plat","lasanya"), "hores"));
E("Quin dia fem l'arròs de verdures?", [["data","date"]], [s], lk(s, eq("plat","arròs de verdures"), "data", "dia"));
E("Què va cuinar la Marta el 16 d'agost?", [["plat","string"]], [s], lk(s, `.dia == "2026-08-16" and ${eq("qui_ho_cuina","marta")}`, "plat"));
E("On compra el Jordi el 19 de setembre?", [["botiga","string"]], [k], lk(k, `.dia == "2026-09-19" and ${eq("qui_compra","jordi")}`, "botiga"));
E("Quant vam pagar a la carnisseria?", [["euros","number"]], [k], lk(k, has("botiga","carnisseria"), "euros"));
E("Les croquetes passen de 30 racions?", [["passa","boolean"]], [s], lkv(s, eq("plat","croquetes"), "passa", ".racions > 30"));
E("Quantes sessions de cuina tenim apuntades?", [["total","integer"]], [s], cnt(s));
E("Nombre de sessions que cuina el Jordi", [["total","integer"]], [s], cnt(s, eq("qui_ho_cuina","jordi")));
E("Quantes compres s'han fet al Bonpreu?", [["total","integer"]], [k], cnt(k, eq("botiga","bonpreu")));
E("Quantes sessions duren més de 2 hores?", [["total","integer"]], [s], cnt(s, ".hores > 2"));
E("Total d'euros gastats en compres", [["euros","number"]], [k], sm(k, null, "euros", "euros"));
E("Quant ha pagat el Jordi en total?", [["euros","number"]], [k], sm(k, eq("qui_compra","jordi"), "euros", "euros"));
E("Mitjana de racions per sessió", [["mitjana","number"]], [s], av(s, null, "racions", "mitjana"));
E("Quantes hores cuinarà la Roser en total?", [["hores","number"]], [s], sm(s, eq("qui_ho_cuina","roser"), "hores", "hores"));
E("Quins plats cuina la Marta?", [["plats","strings"]], [s], ls(s, eq("qui_ho_cuina","marta"), "plat", "plats"));
E("Quines sessions passen de 20 racions?", [["plats","strings"]], [s], ls(s, ".racions > 20", "plat", "plats"));
E("En quines botigues ha comprat la Roser?", [["botigues","strings"]], [k], ls(k, eq("qui_compra","roser"), "botiga", "botigues", true));
E("Llista de plats que porten 3 hores", [["plats","strings"]], [s], ls(s, ".hores == 3", "plat", "plats"));
E("Quin plat fa més racions?", [["plat","string"]], [s], mx(s, "max", "racions", ["plat"]));
E("Quin dia vam fer la compra més cara?", [["data","date"]], [k], mx(k, "max", "euros", [["data","dia"]]));
E("Quina és la propera sessió de cuina?", [["plat","string"]], [s], mx(s, "min", "dia", ["plat"], '.dia >= "2026-09-07"'));
E("Què es cuina aquesta setmana?", [["plats","strings"]], [s], ls(s, rng("dia","2026-09-07","2026-09-13"), "plat", "plats"));
E("Què vam cuinar la setmana passada?", [["plats","strings"]], [s], ls(s, rng("dia","2026-08-31","2026-09-06"), "plat", "plats"));
E("Quantes racions farem la setmana que ve?", [["racions","number"]], [s], sm(s, rng("dia","2026-09-14","2026-09-20"), "racions", "racions"));
E("Quant gastem en compres aquesta setmana?", [["euros","number"]], [k], sm(k, rng("dia","2026-09-07","2026-09-13"), "euros", "euros"));
E("Total d'euros gastats en compres aquest mes", [["euros","number"]], [k], sm(k, rng("dia","2026-09-01","2026-09-30"), "euros", "euros"));
E("Quantes compres hi ha hagut els últims 7 dies?", [["total","integer"]], [k], cnt(k, rng("dia","2026-09-01","2026-09-07")));
E("Quantes sessions li queden al Jordi i quantes hores sumen?", [["sessions","integer"],["hores","number"]], [s], `{sessions: ([${L.sel(s, `${eq("qui_ho_cuina","jordi")} and .dia >= "2026-09-07"`)}] | length), hores: (([${L.sel(s, `${eq("qui_ho_cuina","jordi")} and .dia >= "2026-09-07"`)} | .hores] | add) // 0)}`);
E("Quin plat té més racions i qui el cuina?", [["plat","string"],["qui","string"]], [s], mx(s, "max", "racions", ["plat",["qui","qui_ho_cuina"]]));
E("Quant val la compra de dissabte i on anem demà a sopar?", [["euros","number"],["restaurant","string"]], [k,"reserves_restaurant"], `{euros: (first(${L.sel(k, '.dia == "2026-09-12"')}) | .euros), restaurant: (first(${L.sel("reserves_restaurant", '.dia == "2026-09-08"')}) | .restaurant)}`);
E("Quants tupers calen per a la lasanya?", [["tupers","integer"]], [], null);
module.exports = {tool, examples};
