const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const carmanyoles = rows(["dia","nen","entrepa","fruita","s_ho_ha_acabat"], [
 ["2026-08-31","Pau","truita","poma",true],["2026-08-31","Mia","formatge","plàtan",false],
 ["2026-09-01","Pau","pernil dolç","taronja",true],["2026-09-01","Mia","hummus","poma",true],
 ["2026-09-02","Pau","llom","plàtan",false],["2026-09-02","Mia","truita","raïm",true],
 ["2026-09-03","Pau","formatge","poma",true],["2026-09-03","Mia","pernil dolç","taronja",false],
 ["2026-09-04","Pau","hummus","raïm",true],["2026-09-04","Mia","llom","poma",true],
 ["2026-09-07","Pau","truita","plàtan",false],["2026-09-07","Mia","formatge","raïm",true]]);
const material_carmanyoles = rows(["article","per_a","comprat","euros"], [
 ["Carmanyola nova","Mia",false,12.5],["Ampolla d'aigua","Pau",true,6],["Bossa tèrmica","Pau",false,10],
 ["Tovalló de roba","Mia",true,4],["Tupper de fruita","Mia",false,7],["Cantimplora","Pau",true,11]]);
const tool = {name:"Carmanyoles dels nens", queries:[
 {name:"carmanyoles", description:"Torna què porta cada nen cada dia: el dia, el nen, l'entrepà, la fruita i si s'ho ha acabat tot.", records:carmanyoles},
 {name:"material_carmanyoles", description:"Torna el material per a les carmanyoles: l'article, per a quin nen, si ja està comprat i el preu en euros.", records:material_carmanyoles}]};
const c = "carmanyoles", m = "material_carmanyoles";
E("Què duia la Mia a la carmanyola l'1 de setembre?", [["entrepa","string"]], [c], lk(c, `.dia == "2026-09-01" and ${eq("nen","mia")}`, "entrepa"));
E("Quina fruita va dur el Pau el 3 de setembre?", [["fruita","string"]], [c], lk(c, `.dia == "2026-09-03" and ${eq("nen","pau")}`, "fruita"));
E("El Pau es va acabar l'entrepà del dia 2?", [["acabat","boolean"]], [c], lk(c, `.dia == "2026-09-02" and ${eq("nen","pau")}`, "acabat", "s_ho_ha_acabat"));
E("Quant val la carmanyola nova?", [["euros","number"]], [m], lk(m, eq("article","carmanyola nova"), "euros"));
E("Per a qui és la bossa tèrmica?", [["nen","string"]], [m], lk(m, eq("article","bossa tèrmica"), "nen", "per_a"));
E("Ja hem comprat la cantimplora?", [["comprada","boolean"]], [m], lk(m, eq("article","cantimplora"), "comprada", "comprat"));
E("Quin entrepà va dur la Mia el 31 d'agost?", [["entrepa","string"]], [c], lk(c, `.dia == "2026-08-31" and ${eq("nen","mia")}`, "entrepa"));
E("Preu del tovalló de roba", [["euros","number"]], [m], lk(m, has("article","tovalló"), "euros"));
E("Quantes carmanyoles tenim apuntades?", [["total","integer"]], [c], cnt(c));
E("Quantes vegades ha dut truita el Pau?", [["total","integer"]], [c], cnt(c, `${eq("nen","pau")} and ${eq("entrepa","truita")}`));
E("Quants cops no s'han acabat el dinar?", [["total","integer"]], [c], cnt(c, ".s_ho_ha_acabat == false"));
E("Quantes coses falta comprar?", [["total","integer"]], [m], cnt(m, ".comprat == false"));
E("Total d'euros del material que falta comprar", [["euros","number"]], [m], sm(m, ".comprat == false", "euros", "euros"));
E("Quant ha costat tot el material de la Mia?", [["euros","number"]], [m], sm(m, eq("per_a","mia"), "euros", "euros"));
E("Quin preu mitjà tenen les coses del Pau?", [["mitjana","number"]], [m], av(m, eq("per_a","pau"), "euros", "mitjana"));
E("Quant hem gastat en coses ja comprades?", [["euros","number"]], [m], sm(m, ".comprat == true", "euros", "euros"));
E("Quines fruites ha portat la Mia?", [["fruites","strings"]], [c], ls(c, eq("nen","mia"), "fruita", "fruites", true));
E("Quins entrepans no es va acabar el Pau?", [["entrepans","strings"]], [c], ls(c, `${eq("nen","pau")} and .s_ho_ha_acabat == false`, "entrepa", "entrepans"));
E("Què falta comprar?", [["articles","strings"]], [m], ls(m, ".comprat == false", "article", "articles"));
E("Llista dels dies que la Mia ha dut hummus", [["dies","strings"]], [c], ls(c, `${eq("nen","mia")} and ${eq("entrepa","hummus")}`, "dia", "dies"));
E("Quin és l'article més car?", [["article","string"]], [m], mx(m, "max", "euros", ["article"]));
E("Quina és la cosa més barata de la llista?", [["article","string"]], [m], mx(m, "min", "euros", ["article"]));
E("Quin va ser l'últim dia que el Pau es va deixar el dinar?", [["data","date"]], [c], mx(c, "max", "dia", [["data","dia"]], `${eq("nen","pau")} and .s_ho_ha_acabat == false and .dia <= "2026-09-07"`));
E("Què porta avui la Mia?", [["entrepa","string"]], [c], lk(c, `.dia == "2026-09-07" and ${eq("nen","mia")}`, "entrepa"));
E("Quants entrepans de truita hi va haver la setmana passada?", [["total","integer"]], [c], cnt(c, `${eq("entrepa","truita")} and ${rng("dia","2026-08-31","2026-09-06")}`));
E("Què han menjat aquesta setmana els nens?", [["entrepans","strings"]], [c], ls(c, rng("dia","2026-09-07","2026-09-13"), "entrepa", "entrepans"));
E("Quants cops s'han deixat el dinar els últims 7 dies?", [["total","integer"]], [c], cnt(c, `${rng("dia","2026-09-01","2026-09-07")} and .s_ho_ha_acabat == false`));
E("Nombre de carmanyoles preparades aquest mes", [["total","integer"]], [c], cnt(c, rng("dia","2026-09-01","2026-09-30")));
E("Quants entrepans ha portat el Pau i quants se n'ha deixat?", [["total","integer"],["deixats","integer"]], [c], `{total: ([${L.sel(c, eq("nen","pau"))}] | length), deixats: ([${L.sel(c, `${eq("nen","pau")} and .s_ho_ha_acabat == false`)}] | length)}`);
E("Quin és l'article més barat i quant val?", [["article","string"],["euros","number"]], [m], mx(m, "min", "euros", ["article","euros"]));
E("Quina fruita porta avui el Pau i quant triga la truita de patates?", [["fruita","string"],["minuts","integer"]], [c,"receptes"], `{fruita: (first(${L.sel(c, `.dia == "2026-09-07" and ${eq("nen","pau")}`)}) | .fruita), minuts: (first(${L.sel("receptes", eq("nom","truita de patates"))}) | .minuts)}`);
E("Què menjarà la Mia demà?", [["entrepa","string"]], [], null);
E("Quantes calories té la carmanyola del Pau?", [["calories","number"]], [], null);
module.exports = {tool, examples};
