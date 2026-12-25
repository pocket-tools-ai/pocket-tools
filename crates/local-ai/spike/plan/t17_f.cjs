const L = require("./t17_lib.cjs"); const {eq,has,rng,lk,lkv,cnt,sm,av,ls,mx,rows} = L;
const examples = []; const E = L.E(examples);
const restaurants = rows(["nom","poble","cuina","preu_mig","qui_ho_proposa","visitat"], [
 ["Cal Xavi","Vic","catalana",28,"Marta",false],
 ["El Racó del Port","Tarragona","marisc",45,"Jordi",false],
 ["La Pizzeria Nova","Sabadell","italiana",15,"Laia",true],
 ["Ca la Rosa","Girona","catalana",32,"Roser",true],
 ["Sushi Mar","Barcelona","japonesa",38,"Laia",false],
 ["El Forn de Manresa","Manresa","forn de llenya",22,"Jordi",false],
 ["La Taverna del Pirineu","Puigcerdà","catalana",35,"Marta",true],
 ["Tapes i Més","Reus","tapes",20,"Pere",false],
 ["Cuina Marinera","Cambrils","marisc",52,"Roser",false],
 ["Kebab Estambul","Sabadell","turca",10,"Pere",true]]);
const reserves_restaurant = rows(["restaurant","dia","persones","a_nom_de"], [
 ["Cal Xavi","2026-09-12",4,"Marta"],["El Racó del Port","2026-09-20",6,"Jordi"],["Sushi Mar","2026-09-08",2,"Laia"],
 ["Tapes i Més","2026-09-27",5,"Pere"],["La Taverna del Pirineu","2026-08-29",8,"Marta"],["Ca la Rosa","2026-09-03",4,"Roser"]]);
const tool = {name:"Restaurants per provar", queries:[
 {name:"restaurants", description:"Torna els restaurants de la llista de desitjos: nom, poble, tipus de cuina, preu mitjà per persona, qui el proposa i si ja hi hem anat.", records:restaurants},
 {name:"reserves_restaurant", description:"Torna les reserves fetes: el restaurant, el dia, les persones i a nom de qui.", records:reserves_restaurant}]};
const r = "restaurants", v = "reserves_restaurant";
E("A quin poble és el Cal Xavi?", [["poble","string"]], [r], lk(r, eq("nom","cal xavi"), "poble"));
E("Què hi mengem al Racó del Port?", [["cuina","string"]], [r], lk(r, has("nom","racó del port"), "cuina"));
E("Quant costa de mitjana menjar a Ca la Rosa?", [["preu","number"]], [r], lk(r, eq("nom","ca la rosa"), "preu", "preu_mig"));
E("Qui va proposar el Forn de Manresa?", [["qui","string"]], [r], lk(r, has("nom","forn de manresa"), "qui", "qui_ho_proposa"));
E("Ja hem anat a Tapes i Més?", [["visitat","boolean"]], [r], lk(r, eq("nom","tapes i més"), "visitat"));
E("Per quantes persones és la reserva del Sushi Mar?", [["persones","integer"]], [v], lk(v, eq("restaurant","sushi mar"), "persones"));
E("Quin dia anem al Cal Xavi?", [["data","date"]], [v], lk(v, eq("restaurant","cal xavi"), "data", "dia"));
E("A nom de qui està la reserva de Tapes i Més?", [["qui","string"]], [v], lk(v, eq("restaurant","tapes i més"), "qui", "a_nom_de"));
E("Quants restaurants tenim a la llista?", [["total","integer"]], [r], cnt(r));
E("Quants restaurants de marisc hi ha?", [["total","integer"]], [r], cnt(r, eq("cuina","marisc")));
E("Nombre de restaurants pendents de visitar", [["total","integer"]], [r], cnt(r, ".visitat == false"));
E("Quants n'ha proposat la Laia?", [["total","integer"]], [r], cnt(r, eq("qui_ho_proposa","laia")));
E("Preu mitjà dels restaurants de la llista", [["preu_mitja","number"]], [r], av(r, null, "preu_mig", "preu_mitja"));
E("Suma dels preus mitjans dels restaurants de marisc", [["euros","number"]], [r], sm(r, eq("cuina","marisc"), "preu_mig", "euros"));
E("Quantes persones seran en total a les reserves que queden?", [["persones","number"]], [v], sm(v, '.dia >= "2026-09-07"', "persones", "persones"));
E("Quant costa de mitjana menjar als llocs on ja hem anat?", [["preu_mitja","number"]], [r], av(r, ".visitat == true", "preu_mig", "preu_mitja"));
E("Quins restaurants són de Sabadell?", [["restaurants","strings"]], [r], ls(r, eq("poble","sabadell"), "nom", "restaurants"));
E("Què ha proposat el Jordi?", [["restaurants","strings"]], [r], ls(r, eq("qui_ho_proposa","jordi"), "nom", "restaurants"));
E("Llista de restaurants per provar de menys de 25 euros", [["restaurants","strings"]], [r], ls(r, ".visitat == false and .preu_mig < 25", "nom", "restaurants"));
E("A quins pobles hem anat ja?", [["pobles","strings"]], [r], ls(r, ".visitat == true", "poble", "pobles", true));
E("Quin és el restaurant més car?", [["nom","string"]], [r], mx(r, "max", "preu_mig", ["nom"]));
E("Quin és el més econòmic de tots?", [["nom","string"]], [r], mx(r, "min", "preu_mig", ["nom"]));
E("Quina és la propera reserva que tenim?", [["restaurant","string"]], [v], mx(v, "min", "dia", ["restaurant"], '.dia >= "2026-09-07"'));
E("On anem demà?", [["restaurant","string"]], [v], lk(v, '.dia == "2026-09-08"', "restaurant"));
E("Quines reserves tenim aquesta setmana?", [["restaurants","strings"]], [v], ls(v, rng("dia","2026-09-07","2026-09-13"), "restaurant", "restaurants"));
E("Quantes reserves hi ha la setmana que ve?", [["total","integer"]], [v], cnt(v, rng("dia","2026-09-14","2026-09-20")));
E("On vam anar la setmana passada?", [["restaurants","strings"]], [v], ls(v, rng("dia","2026-08-31","2026-09-06"), "restaurant", "restaurants"));
E("Nombre de reserves fetes per a aquest mes", [["total","integer"]], [v], cnt(v, rng("dia","2026-09-01","2026-09-30")));
E("Quin és el restaurant més car i quant val?", [["nom","string"],["preu","number"]], [r], mx(r, "max", "preu_mig", ["nom",["preu","preu_mig"]]));
E("Quants restaurants de Sabadell hi ha i quin preu mitjà tenen?", [["total","integer"],["preu_mitja","number"]], [r], `{total: ([${L.sel(r, eq("poble","sabadell"))}] | length), preu_mitja: ([${L.sel(r, eq("poble","sabadell"))} | .preu_mig] | add / length)}`);
E("On tenim reserva demà i qui cuina avui a casa?", [["restaurant","string"],["qui","string"]], [v,"menu_setmana"], `{restaurant: (first(${L.sel(v, '.dia == "2026-09-08"')}) | .restaurant), qui: (first(${L.sel("menu_setmana", '.dia == "2026-09-07"')}) | .qui_cuina)}`);
E("Quina nota li donem al Cal Xavi?", [["nota","number"]], [], null);
E("Quin restaurant va agradar més a la Marta?", [["restaurant","string"]], [], null);
module.exports = {tool, examples};
