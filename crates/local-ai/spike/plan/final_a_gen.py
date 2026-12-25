import json
def R(keys, rows): return [dict(zip(keys, r)) for r in rows]
reads = {
 "arranjaments": {"tool":"Racó de Costura","description":"Retorna la cua d'arranjaments de roba: client, peça, arranjament, preu en euros, data d'entrega i si és urgent.",
  "result":R(["client","peca","arranjament","preu","data_entrega","urgent"],[
  ["Marta Puig","abric","canviar la cremallera",22,"2027-03-02",False],
  ["Jordi Vila","pantalons","baixar la llargada",8,"2027-03-05",True],
  ["Núria Soler","vestit","estrenyer la cintura",15,"2027-03-06",False],
  ["Pau Ferrer","jaqueta","posar un forro nou",35,"2027-03-10",False],
  ["Laia Roca","faldilla","cosir la vora",6,"2027-03-04",True],
  ["Joan Mas","camisa","canviar els botons",9,"2027-03-12",False],
  ["Clara Bosch","texans","posar una genollera",12,"2027-03-18",False],
  ["Roger Serra","jersei","arreglar un forat",10,"2027-03-08",True],
  ["Irene Camps","cortina","escurçar la llargada",20,"2027-03-25",False]])},
 "teles": {"tool":"Racó de Costura","description":"Retorna les teles en estoc: nom, color, metres que en queden i preu per metre en euros.",
  "result":R(["nom","color","metres","preu_metre"],[
  ["cotó","blau",12.5,6],["lli","blanc",8,11],["vellut","vermell",4.5,18],["pana","verd",15,9],["seda","groc",3,30],["texà","negre",20,8]])},
 "prestecs": {"tool":"Material d'Acampada","description":"Retorna els préstecs de material: objecte, persona que el té, data de devolució, si ja s'ha retornat i fiança en euros.",
  "result":R(["objecte","persona","data_devolucio","retornat","fianca"],[
  ["tenda de 4 places","Anna Cases","2027-03-06",False,30],
  ["sac de dormir","Biel Torres","2027-03-01",True,10],
  ["hornet de gas","Carla Pons","2027-03-13",False,5],
  ["motxilla de 60 litres","Dani Mir","2027-02-26",True,15],
  ["matalàs inflable","Eva Valls","2027-03-09",False,8],
  ["llanterna frontal","Ferran Oller","2027-03-02",False,4],
  ["cadira plegable","Gemma Roig","2027-03-20",False,3],
  ["tenda de 2 places","Hugo Salvat","2027-04-02",False,20]])},
 "inventari": {"tool":"Material d'Acampada","description":"Retorna l'inventari de material: objecte, quantitat d'unitats, estat i pes en quilos d'una unitat.",
  "result":R(["objecte","quantitat","estat","pes_kg"],[
  ["tenda de 4 places",2,"bo",5.5],["tenda de 2 places",3,"nou",2.8],["sac de dormir",6,"bo",1.4],["hornet de gas",4,"gastat",0.9],
  ["motxilla de 60 litres",3,"bo",2.1],["matalàs inflable",5,"nou",1.2],["llanterna frontal",8,"bo",0.1]])},
 "classes": {"tool":"Classes de Surf","description":"Retorna les classes de surf: data, alumne, nivell, durada en minuts i preu en euros.",
  "result":R(["data","alumne","nivell","durada_minuts","preu"],[
  ["2027-03-01","Oriol","inicial",60,25],["2027-03-02","Mireia","mitjà",90,40],["2027-03-03","Sergi","inicial",60,25],
  ["2027-03-04","Alba","avançat",120,60],["2027-03-06","Pere","inicial",60,25],["2027-03-07","Judit","mitjà",90,40],
  ["2027-03-09","Xavi","avançat",120,60],["2027-03-12","Nil","inicial",60,25],["2027-03-15","Berta","mitjà",90,40],["2027-03-21","Marc","inicial",60,25]])},
 "monitors": {"tool":"Classes de Surf","description":"Retorna els monitors: nom, anys d'experiència, idiomes que parla i si pot treballar dissabte.",
  "result":R(["nom","anys_experiencia","idiomes","disponible_dissabte"],[
  ["Quim",8,["català","anglès"],True],["Rita",3,["català","castellà"],False],["Toni",12,["català","francès","anglès"],True],
  ["Sílvia",5,["català","alemany"],False],["Marcel",1,["català"],True],["Nora",6,["castellà","anglès"],False]])},
 "vetllades": {"tool":"Vetllades de Receptes","description":"Retorna les vetllades d'intercanvi de receptes: data, plat, cuiner, nombre de comensals i si el plat és vegetarià.",
  "result":R(["data","plat","cuiner","comensals","vegetaria"],[
  ["2027-02-24","mongetes amb botifarra","Albert",5,False],["2027-03-03","canelons de carabassa","Montse",8,True],
  ["2027-03-05","escudella","Ramon",12,False],["2027-03-10","coca de recapte","Laura",6,True],["2027-03-12","arròs negre","Eduard",10,False],
  ["2027-03-19","crema catalana","Teresa",9,True],["2027-03-26","fricandó","Josep",7,False],["2027-04-02","bunyols","Cinta",11,True]])},
 "receptes": {"tool":"Vetllades de Receptes","description":"Retorna les receptes compartides: nom, autor, temps de preparació en minuts i llista d'ingredients.",
  "result":R(["nom","autor","temps_minuts","ingredients"],[
  ["pa amb tomàquet","Montse",5,["pa","tomàquet","oli"]],["crema catalana","Teresa",45,["llet","ous","sucre","canyella"]],
  ["coca de recapte","Laura",60,["farina","escalivada","anxoves"]],["escalivada","Ramon",90,["albergínia","pebrot","ceba"]],
  ["panellets","Cinta",120,["ametlla","sucre","ou","pinyons"]],["samfaina","Eduard",50,["albergínia","carbassó","pebrot","tomàquet"]],
  ["allioli","Josep",15,["all","oli"]]])},
 "monedes": {"tool":"Col·lecció de Monedes","description":"Retorna les monedes de la col·lecció: nom, any, valor estimat en euros, estat de conservació i data d'adquisició.",
  "result":R(["nom","any","valor_estimat","estat","data_adquisicio"],[
  ["pesseta de 1975",1975,4.5,"bo","2027-02-10"],["duro de plata",1957,35,"regular","2027-02-18"],["dracma grec",1973,2,"bo","2027-02-25"],
  ["franc francès",1960,3.5,"excel·lent","2027-03-01"],["mark alemany",1982,1.8,"bo","2027-03-02"],["lira italiana",1969,2.2,"regular","2027-03-03"],
  ["escut portuguès",1971,1.5,"bo","2027-01-30"],["rupia índia",1947,12,"excel·lent","2027-02-05"],["cèntim d'euro",2002,0.5,"excel·lent","2027-03-04"]])},
 "subhastes": {"tool":"Col·lecció de Monedes","description":"Retorna les subhastes de monedes que es vigilen: moneda, preu de sortida en euros, data final i si ens interessa.",
  "result":R(["moneda","preu_sortida","data_final","interessa"],[
  ["dòlar de plata",28,"2027-03-07",True],["sestercio romà",55,"2027-03-15",True],["corona danesa",6,"2027-03-05",False],
  ["peseta de 1869",40,"2027-03-22",True],["florí holandès",9,"2027-04-01",False],["denari català",120,"2027-03-30",True]])},
}
def S(**p):
    t={"string":"string","number":"number","integer":"integer","boolean":"boolean","list":"array"}
    props={};
    for k,v in p.items():
        kind=v[0] if isinstance(v,tuple) else v
        d={"type":t[kind]}
        if kind=="list": d["items"]={"type":"string"}
        if isinstance(v,tuple): d["description"]=v[1]
        props[k]=d
    return {"type":"object","properties":props,"required":list(p)}
D="AAAA-MM-DD"
def C(i,r,s,e): return {"instruction":i,"reads":r,"schema":s,"expected":e}
cases=[
 C("Quant em costarà arreglar la cremallera de l'abric de la Marta?",["arranjaments"],S(preu="number"),{"preu":22}),
 C("Quin dia ha de passar la Núria a recollir el vestit?",["arranjaments"],S(data_recollida=("string",D)),{"data_recollida":"2027-03-06"}),
 C("De quin color és la tela de vellut que ens queda?",["teles"],S(color="string"),{"color":"vermell"}),
 C("Qui s'ha endut la tenda gran de quatre places?",["prestecs"],S(persona="string"),{"persona":"Anna Cases"}),
 C("Quin dia ha de tornar el Ferran la llanterna?",["prestecs"],S(data_devolucio=("string",D)),{"data_devolucio":"2027-03-02"}),
 C("Quants matalassos inflables tenim?",["inventari"],S(quantitat="integer"),{"quantitat":5}),
 C("Quant va pagar l'alumne que va tenir classe ahir?",["classes"],S(preu="number"),{"preu":25}),
 C("Quants anys fa que la Sílvia es dedica a això?",["monitors"],S(anys="integer"),{"anys":5}),
 C("Quins idiomes parla el Toni?",["monitors"],S(idiomes="list"),{"idiomes":["català","francès","anglès"]}),
 C("Quin plat es va cuinar ahir a la vetllada?",["vetllades"],S(plat="string"),{"plat":"canelons de carabassa"}),
 C("Quant es triga a fer l'escalivada?",["receptes"],S(minuts="integer"),{"minuts":90}),
 C("De quin any és el duro de plata?",["monedes"],S(any="integer"),{"any":1957}),
 C("Quantes peces hi ha ara a la cua de reparacions?",["arranjaments"],S(quantitat="integer"),{"quantitat":9}),
 C("Quantes coses encara no han tornat?",["prestecs"],S(quantitat="integer"),{"quantitat":6}),
 C("Quantes classes hi ha aquesta setmana?",["classes"],S(quantitat="integer"),{"quantitat":6}),
 C("Quants monitors em poden cobrir dissabte?",["monitors"],S(quantitat="integer"),{"quantitat":3}),
 C("Quantes vetllades hi ha aquest mes?",["vetllades"],S(quantitat="integer"),{"quantitat":6}),
 C("Quantes monedes he afegit aquest mes a la col·lecció?",["monedes"],S(quantitat="integer"),{"quantitat":4}),
 C("Quant sumen els arranjaments que són urgents?",["arranjaments"],S(total="number"),{"total":24}),
 C("Quants metres de tela tenim entre tota?",["teles"],S(metres="number"),{"metres":63}),
 C("Quants diners entraran amb les classes de la setmana que ve?",["classes"],S(total="number"),{"total":85}),
 C("Quants anys d'experiència tenen de mitjana els monitors?",["monitors"],S(mitjana="number"),{"mitjana":5.83}),
 C("Si volguéssim totes les monedes de subhasta que ens agraden, quant seria el preu de sortida sumat?",["subhastes"],S(total="number"),{"total":243}),
 C("Quanta fiança tenim ara mateix en joc, de coses que són fora?",["prestecs"],S(total="number"),{"total":70}),
 C("Qui ha de venir a buscar roba la setmana que ve?",["arranjaments"],S(clients="list"),{"clients":["Pau Ferrer","Joan Mas","Roger Serra"]}),
 C("Quins monitors saben anglès?",["monitors"],S(monitors="list"),{"monitors":["Quim","Toni","Nora"]}),
 C("Quines receptes porten albergínia?",["receptes"],S(receptes="list"),{"receptes":["escalivada","samfaina"]}),
 C("Quins plats de les vetllades són sense carn ni peix?",["vetllades"],S(plats="list"),{"plats":["canelons de carabassa","coca de recapte","crema catalana","bunyols"]}),
 C("Quines subhastes es tanquen aquesta setmana?",["subhastes"],S(monedes="list"),{"monedes":["dòlar de plata","corona danesa"]}),
 C("Quina és la moneda que he comprat més recentment?",["monedes"],S(moneda="string"),{"moneda":"cèntim d'euro"}),
 C("Quina subhasta s'acaba abans?",["subhastes"],S(moneda="string"),{"moneda":"corona danesa"}),
 C("Quina tela és la més cara de comprar?",["teles"],S(tela="string"),{"tela":"seda"}),
 C("Quin alumne té la classe més llunyana de tot el calendari?",["classes"],S(alumne="string"),{"alumne":"Marc"}),
 C("Quin material pesa més per unitat?",["inventari"],S(objecte="string"),{"objecte":"tenda de 4 places"}),
 C("Quina peça costa més d'arreglar i quant val?",["arranjaments"],S(peca="string",preu="number"),{"peca":"jaqueta","preu":35}),
 C("Quina és la moneda que val més i de quin any és?",["monedes"],S(moneda="string",any="integer"),{"moneda":"duro de plata","any":1957}),
 C("Quanta gent vindrà a l'arròs negre i qui el fa?",["vetllades"],S(comensals="integer",cuiner="string"),{"comensals":10,"cuiner":"Eduard"}),
 C("Demà farà bon dia per anar a surfejar?",[],S(bon_dia="boolean"),None),
 C("Quin és el telèfon de la Marta?",[],S(telefon="string"),None),
 C("Quantes calories té la crema catalana?",[],S(calories="integer"),None),
]
assert len(cases)==40
json.dump({"today":"dijous 4 de març de 2027","date":"2027-03-04","reads":reads,"cases":cases},open("final_a.json","w"),ensure_ascii=False,indent=1)
