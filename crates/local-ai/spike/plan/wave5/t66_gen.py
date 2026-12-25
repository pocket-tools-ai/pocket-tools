import json, subprocess, sys
OUT="/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/t66.json"

def R(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

Q = {}
Q["partits_padel"] = ("Partits de pàdel del grup: jugador, data, sets guanyats, euros de pista pagats, número de pista i si ha guanyat el partit.",
 R(["jugador","data","sets_guanyats","euros_pista","numero_pista","ha_guanyat"],[
 ["Marta","2027-04-22",2,6,3,True],["Jordi","2027-04-22",1,6,3,False],["Laia","2027-04-29",3,7,1,True],
 ["Pau","2027-04-29",0,7,1,False],["Marta","2027-05-06",2,8,2,True],["Jordi","2027-05-13",1,8,4,False],
 ["Laia","2027-05-18",2,7,1,True],["Marta","2027-05-20",1,8,3,False],["Pau","2027-05-24",2,9,2,True],
 ["Laia","2027-05-26",2,9,1,True],["Jordi","2027-05-26",0,9,1,False],["Marta","2027-05-27",2,9,2,True]]))
Q["preses_menjar"] = ("Preses de menjar del nadó: tipus (fórmula o llet materna), data, mil·lilitres presos, minuts que ha trigat i temperatura del biberó en graus.",
 R(["tipus","data","ml","minuts","temperatura"],[
 ["llet materna","2027-05-18",120,15,37],["formula","2027-05-18",150,20,38],["llet materna","2027-05-19",90,12,36],
 ["formula","2027-05-20",180,25,37],["llet materna","2027-05-22",110,14,37],["formula","2027-05-24",160,18,38],
 ["formula","2027-05-25",170,22,37],["llet materna","2027-05-26",100,13,36],["formula","2027-05-26",190,24,38],
 ["llet materna","2027-05-27",130,16,37]]))
Q["seguiment_son"] = ("Migdiades i son del nadó: lloc on dorm, data, minuts dormits, vegades que s'ha despertat i humor en despertar (de 1 a 5).",
 R(["lloc","data","minuts","desvetlles","humor"],[
 ["bressol","2027-05-19",90,1,4],["cotxet","2027-05-19",40,0,5],["bressol","2027-05-21",120,2,3],
 ["bracos","2027-05-22",30,1,4],["bressol","2027-05-24",100,1,4],["cotxet","2027-05-25",50,0,5],
 ["bressol","2027-05-26",150,3,2],["bracos","2027-05-26",35,1,3],["bressol","2027-05-27",110,1,4],
 ["cotxet","2027-05-27",45,1,5]]))
Q["comptatge_diari"] = ("Comptatge diari del bar: camarer, data, cafès servits, entrepans venuts, temperatura del carrer en graus i si plovia.",
 R(["camarer","data","cafes","entrepans","temperatura","plou"],[
 ["Nuria","2027-05-17",112,38,18,True],["Toni","2027-05-18",95,30,20,False],["Nuria","2027-05-19",130,45,22,False],
 ["Carme","2027-05-20",88,27,17,True],["Toni","2027-05-21",140,52,24,False],["Nuria","2027-05-24",120,41,21,False],
 ["Carme","2027-05-25",99,33,19,True],["Toni","2027-05-26",135,48,25,False],["Nuria","2027-05-26",60,20,25,False],
 ["Carme","2027-05-27",105,36,23,False]]))
Q["sortides_bolets"] = ("Sortides a buscar bolets: zona, data, quilos collits, persones que hi han anat, quilòmetres caminats i si hi havia rovellons.",
 R(["zona","data","quilos","persones","km","hi_havia_rovellons"],[
 ["Montseny","2027-04-24",4.5,5,8,True],["Solsones","2027-05-01",2,4,6,False],["Montseny","2027-05-08",6,6,10,True],
 ["Guilleries","2027-05-09",3.5,3,7,False],["Solsones","2027-05-15",5,5,9,True],["Montseny","2027-05-16",1.5,4,5,False],
 ["Guilleries","2027-05-22",7,7,12,True],["Solsones","2027-05-23",2.5,3,6,False],["Montseny","2027-05-26",4,5,8,True]]))
Q["pagaments_classes"] = ("Pagaments de classes de l'escola de música: alumne, instrument, data, euros pagats, classes pagades i si ha pagat en efectiu.",
 R(["alumne","instrument","data","euros","classes","en_efectiu"],[
 ["Anna","piano","2027-05-03",40,2,False],["Biel","guitarra","2027-05-04",30,2,True],["Clara","violi","2027-05-06",45,2,False],
 ["Anna","piano","2027-05-10",40,2,True],["Biel","guitarra","2027-05-18",60,4,False],["Clara","violi","2027-05-19",90,4,False],
 ["Dani","piano","2027-05-20",40,2,True],["Anna","piano","2027-05-24",80,4,False],["Dani","piano","2027-05-25",80,4,True],
 ["Biel","guitarra","2027-05-26",30,2,True]]))
Q["viatges_residus"] = ("Viatges de la llar als contenidors: persona, tipus de residu, data, bosses portades, quilos i número de contenidor.",
 R(["persona","tipus","data","bosses","quilos","numero_contenidor"],[
 ["Pere","rebuig","2027-05-18",3,12,4],["Mireia","envasos","2027-05-19",2,4,2],["Pere","vidre","2027-05-20",1,9,7],
 ["Mireia","paper","2027-05-21",2,6,3],["Pere","rebuig","2027-05-23",4,15,4],["Joan","envasos","2027-05-24",3,5,2],
 ["Mireia","rebuig","2027-05-25",2,8,5],["Pere","paper","2027-05-26",3,10,3],["Joan","vidre","2027-05-26",2,11,7],
 ["Mireia","rebuig","2027-05-27",3,10,4]]))

TOOLS=[("Pàdel dels dijous",["partits_padel"]),("Diari del nadó",["preses_menjar","seguiment_son"]),
("Bar de la plaça",["comptatge_diari"]),("Bolets i sortides",["sortides_bolets"]),
("Escola de música",["pagaments_classes"]),("Residus de casa",["viatges_residus"])]

EX=[]  # (set, dict, kind)
def sel(q,c): return f".{q}[] | select({c})" if c else f".{q}[]"
def part(q,kind,key,f=None,c=None):
    s=sel(q,c)
    if kind=="count": return (f"([{s}] | length)" if c else f"(.{q} | length)", {"type":"integer"})
    if kind=="sum": return (f"(([{s} | .{f}] | add) // 0)", {"type":"number"})
    if kind=="avg": return (f"([{s} | .{f}] | add / length)", {"type":"number"})
    if kind=="list": return (f"[{s} | .{f}]", {"type":"array","items":{"type":"string"}})
    if kind=="yn": return (f"(([{s}] | length) > 0)", {"type":"boolean"})
def ex(setid,question,q,kind,key,f=None,c=None,by=None,typ="string"):
    if kind in("max","min"):
        fn="max_by" if kind=="max" else "min_by"
        base=f"[{sel(q,c)}]" if c else f".{q}"
        flt=f"{base} | {fn}(.{by}) | {{{key}: .{f}}}"
        prop={"type":typ}
        if typ=="date": prop={"type":"string","description":"AAAA-MM-DD"}
    else:
        e,prop=part(q,kind,key,f,c); flt=f"{{{key}: {e}}}"
    if f in("data",) and kind=="list": prop["items"]["description"]="AAAA-MM-DD"
    EX.append((setid,{"question":question,"schema":{"type":"object","properties":{key:prop},"required":[key]},"queries":[q],"filter":flt},kind,key))
def ex2(setid,question,q,parts):
    props={};ps=[]
    for kind,key,f,c in parts:
        e,p=part(q,kind,key,f,c); props[key]=p; ps.append(f"{key}: {e}")
    EX.append((setid,{"question":question,"schema":{"type":"object","properties":props,"required":list(props)},"queries":[q],"filter":"{"+", ".join(ps)+"}"},"multi",None))

P="partits_padel"
def pj(n): return f'(.jugador | ascii_downcase) == "{n}"'
WK=lambda: '.data >= "2027-05-24" and .data <= "2027-05-30"'
LW='.data >= "2027-05-17" and .data <= "2027-05-23"'
TW='.data >= "2027-05-24" and .data <= "2027-05-30"'
MO='.data >= "2027-05-01" and .data <= "2027-05-31"'
# padel
c=pj("marta")
ex("pa_marta","Quantes vegades ha jugat la Marta?",P,"count","partits",c=c)
ex("pa_marta","Quants euros de pista ha posat la Marta en total?",P,"sum","euros_totals","euros_pista",c)
ex("pa_marta","I sets, quants n'ha guanyat la Marta?",P,"sum","sets_guanyats","sets_guanyats",c)
ex("pa_marta","De mitjana, quants sets s'emporta la Marta per partit?",P,"avg","mitjana_sets","sets_guanyats",c)
ex("pa_marta","quin dia va jugar l'última vegada la marta",P,"max","ultim_partit","data",c,"data","date")
ex("pa_all","Quants partits hem jugat en total?",P,"count","partits")
ex("pa_all","Quants sets s'han guanyat entre tots?",P,"sum","sets_guanyats","sets_guanyats")
ex("pa_all","Quants euros hem pagat de pista entre tots?",P,"sum","euros_totals","euros_pista")
ex("pa_all","Quant ens costa la pista de mitjana?",P,"avg","mitjana_euros","euros_pista")
ex("pa_all","Qui va pagar la pista més cara?",P,"max","jugador","jugador",None,"euros_pista")
c=".ha_guanyat"
ex("pa_win","Quants partits s'han guanyat?",P,"count","partits_guanyats",c=c)
ex("pa_win","Quants sets sumen els partits que es van guanyar?",P,"sum","sets_guanyats","sets_guanyats",c)
ex("pa_win","Quants euros de pista vam pagar en els partits guanyats?",P,"sum","euros_totals","euros_pista",c)
ex("pa_win","Qui ha guanyat algun partit?",P,"list","guanyadors","jugador",c)
c=TW
ex("pa_tw","Quants partits hem fet aquesta setmana?",P,"count","partits",c=c)
ex("pa_tw","Quants sets s'han guanyat aquesta setmana?",P,"sum","sets_guanyats","sets_guanyats",c)
ex("pa_tw","Aquesta setmana quants euros hem gastat en pistes?",P,"sum","euros_totals","euros_pista",c)
ex("pa_tw","Qui ha jugat aquesta setmana?",P,"list","jugadors","jugador",c)
c=LW
ex("pa_lw","La setmana passada, quantes vegades vam jugar?",P,"count","partits",c=c)
ex("pa_lw","la setmana passada quants euros de pista",P,"sum","euros_totals","euros_pista",c)
ex("pa_lw","Quants sets es van guanyar la setmana passada?",P,"sum","sets_guanyats","sets_guanyats",c)
c=pj("jordi")+" and .ha_guanyat"
ex("pa_jordi","Ha guanyat mai algun partit en Jordi?",P,"yn","ha_guanyat_jordi",c=c)
c=pj("jordi")
ex("pa_jordi","Quants partits ha jugat en Jordi?",P,"count","partits",c=c)
ex("pa_jordi","Quants sets ha guanyat en Jordi?",P,"sum","sets_guanyats","sets_guanyats",c)
c=pj("laia")
ex("pa_laia","Quantes vegades hem vist la Laia a la pista?",P,"count","partits",c=c)
ex("pa_laia","Quants sets ha guanyat la Laia?",P,"sum","sets_guanyats","sets_guanyats",c)
ex2("pa_laia","Quants partits ha jugat la Laia i quants euros ha pagat de pista?",P,[("count","partits",None,c),("sum","euros_totals","euros_pista",c)])

M="preses_menjar"
c='(.tipus | ascii_downcase) == "formula"'
ex("me_form","Quants biberons de fórmula ha près?",M,"count","biberons",c=c)
ex("me_form","Quants ml de fórmula s'ha begut?",M,"sum","ml_totals","ml",c)
ex("me_form","Quants minuts ha estat amb els biberons de fórmula?",M,"sum","minuts_totals","minuts",c)
ex("me_form","De mitjana, quants ml es beu en un biberó de fórmula?",M,"avg","mitjana_ml","ml",c)
c='(.tipus | ascii_downcase) == "llet materna"'
ex("me_llet","Quantes preses de llet materna hi ha hagut?",M,"count","preses",c=c)
ex("me_llet","Quanta llet materna ha pres, en ml?",M,"sum","ml_totals","ml",c)
ex("me_llet","Quants minuts ha dedicat a la llet materna?",M,"sum","minuts_totals","minuts",c)
c='(.tipus | ascii_downcase) == "llet materna" and .data == "2027-05-27"'
ex("me_llet2","Avui ha pres llet materna?",M,"yn","ha_pres_llet_materna",c=c)
c='.data == "2027-05-26"'
ex("me_ahir","Quantes preses va fer ahir?",M,"count","preses",c=c)
ex("me_ahir","Quants ml va prendre ahir?",M,"sum","ml_totals","ml",c)
ex("me_ahir","Quants minuts va passar menjant ahir?",M,"sum","minuts_totals","minuts",c)
ex("me_ahir","Què va prendre ahir?",M,"list","tipus","tipus",c)
c=TW
ex("me_tw","Quants cops ha menjat aquesta setmana?",M,"count","preses",c=c)
ex("me_tw","Quanta llet ha près aquesta setmana en total (ml)?",M,"sum","ml_totals","ml",c)
ex("me_tw","Quin va ser el biberó més gran d'aquesta setmana, de quin tipus?",M,"max","tipus","tipus",c,"ml")
c=LW
ex("me_lw","La setmana passada, quantes preses?",M,"count","preses",c=c)
ex("me_lw","la setmana passada quants ml va menjar",M,"sum","ml_totals","ml",c)
ex("me_lw","Quants minuts va estar menjant la setmana passada?",M,"sum","minuts_totals","minuts",c)
ex("me_all","Quants cops ha menjat en total?",M,"count","preses")
ex("me_all","Quin dia es va menjar més d'una tacada?",M,"max","data","data",None,"ml","date")
ex("me_all","Quant va durar la presa més curta, en minuts?",M,"min","minuts","minuts",None,"minuts","number")

S="seguiment_son"
c='(.lloc | ascii_downcase) == "bressol"'
ex("so_bre","Quantes becaines ha fet al bressol?",S,"count","becaines",c=c)
ex("so_bre","Quants minuts ha dormit al bressol?",S,"sum","minuts_totals","minuts",c)
ex("so_bre","Quants cops s'ha despertat dormint al bressol?",S,"sum","desvetlles_totals","desvetlles",c)
ex("so_bre","De mitjana, quant dorm cada cop al bressol (minuts)?",S,"avg","mitjana_minuts","minuts",c)
c='(.lloc | ascii_downcase) == "cotxet"'
ex("so_cot","Quantes vegades ha dormit al cotxet?",S,"count","vegades",c=c)
ex("so_cot","Quants minuts ha dormit al cotxet?",S,"sum","minuts_totals","minuts",c)
ex("so_cot","Quants desvetlles ha tingut al cotxet?",S,"sum","desvetlles_totals","desvetlles",c)
c=TW
ex("so_tw","Quantes becaines aquesta setmana?",S,"count","becaines",c=c)
ex("so_tw","Quants minuts ha dormit aquesta setmana?",S,"sum","minuts_totals","minuts",c)
ex("so_tw","Quants cops s'ha despertat aquesta setmana?",S,"sum","desvetlles_totals","desvetlles",c)
ex("so_tw","On ha dormit aquesta setmana?",S,"list","llocs","lloc",c)
c='.data == "2027-05-26"'
ex("so_ahir","Quantes vegades va dormir ahir?",S,"count","becaines",c=c)
ex("so_ahir","Quants minuts va dormir ahir en total?",S,"sum","minuts_totals","minuts",c)
ex("so_ahir","ahir quants cops es va despertar",S,"sum","desvetlles_totals","desvetlles",c)
ex("so_all","Quina ha estat la becaina més llarga, on?",S,"max","lloc","lloc",None,"minuts")
ex("so_all","Quants minuts ha dormit en total?",S,"sum","minuts_totals","minuts")
ex("so_all","Quantes becaines hi ha apuntades?",S,"count","becaines")
ex("so_all","Quin dia va estar de pitjor humor en despertar-se?",S,"min","data","data",None,"humor","date")

B="comptatge_diari"
c='(.camarer | ascii_downcase) == "nuria"'
ex("ba_nur","Quants dies ha treballat la Nuria?",B,"count","dies",c=c)
ex("ba_nur","Quants cafès ha servit la Nuria?",B,"sum","cafes_totals","cafes",c)
ex("ba_nur","Quants entrepans ha venut la Nuria?",B,"sum","entrepans_totals","entrepans",c)
ex("ba_nur","De mitjana, quants cafès serveix la Nuria per dia?",B,"avg","mitjana_cafes","cafes",c)
c='.plou'
ex("ba_plou","Quants dies ha plogut?",B,"count","dies_de_pluja",c=c)
ex("ba_plou","Quants cafès hem servit els dies de pluja?",B,"sum","cafes_totals","cafes",c)
ex("ba_plou","Quants entrepans hem venut quan plovia?",B,"sum","entrepans_totals","entrepans",c)
ex("ba_plou","Quins camarers han treballat un dia de pluja?",B,"list","camarers","camarer",c)
c=TW
ex("ba_tw","Quants dies hem obert aquesta setmana?",B,"count","dies",c=c)
ex("ba_tw","Quants cafès aquesta setmana?",B,"sum","cafes_totals","cafes",c)
ex("ba_tw","Quants entrepans hem venut aquesta setmana?",B,"sum","entrepans_totals","entrepans",c)
c=LW
ex("ba_lw","La setmana passada, quants registres de dia hi ha?",B,"count","dies",c=c)
ex("ba_lw","Quants cafès vam servir la setmana passada?",B,"sum","cafes_totals","cafes",c)
ex("ba_lw","quants entrepans la setmana passada",B,"sum","entrepans_totals","entrepans",c)
c='(.camarer | ascii_downcase) == "toni"'
ex("ba_ton","Quants torns ha fet en Toni?",B,"count","torns",c=c)
ex("ba_ton","Quants cafès ha servit en Toni?",B,"sum","cafes_totals","cafes",c)
ex("ba_ton","Hi ha algun dia que en Toni hagi treballat amb pluja?",B,"yn","ha_treballat_amb_pluja",c=c+" and .plou")
ex("ba_all","Quants cafès hem servit en total?",B,"sum","cafes_totals","cafes")
ex("ba_all","Quin dia es van vendre més entrepans?",B,"max","data","data",None,"entrepans","date")
ex("ba_all","Quants entrepans en total?",B,"sum","entrepans_totals","entrepans")
ex("ba_all","Quants dies hi ha de comptatge?",B,"count","dies")

O="sortides_bolets"
c='(.zona | ascii_downcase) == "montseny"'
ex("bo_mon","Quantes sortides hem fet al Montseny?",O,"count","sortides",c=c)
ex("bo_mon","Quants quilos de bolets hem collit al Montseny?",O,"sum","quilos_totals","quilos",c)
ex("bo_mon","Quants quilòmetres hem caminat al Montseny?",O,"sum","km_totals","km",c)
ex("bo_mon","De mitjana, quanta gent va al Montseny?",O,"avg","mitjana_persones","persones",c)
c='.hi_havia_rovellons'
ex("bo_rov","Quantes sortides hi havia rovellons?",O,"count","sortides",c=c)
ex("bo_rov","Quants quilos hem collit en les sortides amb rovellons?",O,"sum","quilos_totals","quilos",c)
ex("bo_rov","Quants quilòmetres hem fet quan hi havia rovellons?",O,"sum","km_totals","km",c)
ex("bo_rov","Quines zones tenien rovellons?",O,"list","zones","zona",c)
c=MO
ex("bo_mes","Aquest mes quantes vegades hem anat a buscar bolets?",O,"count","sortides",c=c)
ex("bo_mes","Quants quilos portem aquest mes?",O,"sum","quilos_totals","quilos",c)
ex("bo_mes","Quants quilòmetres portem caminats aquest mes?",O,"sum","km_totals","km",c)
c=LW
ex("bo_lw","La setmana passada vam sortir moltes vegades?",O,"count","sortides",c=c)
ex("bo_lw","Quants quilos vam collir la setmana passada?",O,"sum","quilos_totals","quilos",c)
ex("bo_lw","Quants km vam caminar la setmana passada?",O,"sum","km_totals","km",c)
c='(.zona | ascii_downcase) == "solsones"'
ex("bo_sol","Quantes sortides ha fet el grup al Solsones?",O,"count","sortides",c=c)
ex("bo_sol","Quants quilos de bolets han sortit del Solsones?",O,"sum","quilos_totals","quilos",c)
ex("bo_sol","Quants quilòmetres s'han fet al Solsones?",O,"sum","km_totals","km",c)
ex("bo_all","Quants quilos hem collit en total?",O,"sum","quilos_totals","quilos")
ex("bo_all","En quina zona vam collir més?",O,"max","zona","zona",None,"quilos")
ex("bo_all","Quants quilòmetres hem caminat en total?",O,"sum","km_totals","km")
ex("bo_all","Quantes sortides hi ha apuntades?",O,"count","sortides")

G="pagaments_classes"
c='(.instrument | ascii_downcase) == "piano"'
ex("mu_pia","Quants pagaments hi ha de piano?",G,"count","pagaments",c=c)
ex("mu_pia","Quants euros ha cobrat l'escola de piano?",G,"sum","euros_totals","euros",c)
ex("mu_pia","Quantes classes de piano s'han pagat?",G,"sum","classes_totals","classes",c)
ex("mu_pia","De mitjana, quants euros val cada pagament de piano?",G,"avg","mitjana_euros","euros",c)
c='(.alumne | ascii_downcase) == "anna"'
ex("mu_ann","Quantes vegades ha pagat l'Anna?",G,"count","pagaments",c=c)
ex("mu_ann","Quants euros ha pagat l'Anna en total?",G,"sum","euros_totals","euros",c)
ex("mu_ann","Quantes classes ha pagat l'Anna?",G,"sum","classes_totals","classes",c)
c='.en_efectiu'
ex("mu_efe","Quants pagaments s'han fet en efectiu?",G,"count","pagaments",c=c)
ex("mu_efe","Quants euros ens han donat en metàl·lic?",G,"sum","euros_totals","euros",c)
ex("mu_efe","Quantes classes s'han pagat en efectiu?",G,"sum","classes_totals","classes",c)
ex("mu_efe","Quins alumnes han pagat en efectiu?",G,"list","alumnes","alumne",c)
c='(.alumne | ascii_downcase) == "biel"'
ex("mu_bie","Quants pagaments ha fet en Biel?",G,"count","pagaments",c=c)
ex("mu_bie","Quants euros ha pagat en Biel?",G,"sum","euros_totals","euros",c)
ex("mu_bie","Quantes classes porta pagades en Biel?",G,"sum","classes_totals","classes",c)
c=TW
ex("mu_tw","Aquesta setmana quants pagaments hem rebut?",G,"count","pagaments",c=c)
ex("mu_tw","Quants euros hem ingressat aquesta setmana?",G,"sum","euros_totals","euros",c)
ex("mu_tw","Quantes classes s'han pagat aquesta setmana?",G,"sum","classes_totals","classes",c)
ex2("mu_tw","Aquesta setmana, quants pagaments i quants euros?",G,[("count","pagaments",None,c),("sum","euros_totals","euros",c)])
ex("mu_all","Quants euros s'han cobrat en total?",G,"sum","euros_totals","euros")
ex("mu_all","Qui ha fet el pagament més gran?",G,"max","alumne","alumne",None,"euros")
ex("mu_all","Quantes classes s'han pagat en total?",G,"sum","classes_totals","classes")
ex("mu_all","Quants pagaments tenim registrats?",G,"count","pagaments")

V="viatges_residus"
c='(.persona | ascii_downcase) == "pere"'
ex("re_per","Quants viatges als contenidors ha fet en Pere?",V,"count","viatges",c=c)
ex("re_per","Quantes bosses ha baixat en Pere?",V,"sum","bosses_totals","bosses",c)
ex("re_per","Quants quilos de brossa ha portat en Pere?",V,"sum","quilos_totals","quilos",c)
ex("re_per","De mitjana, quants quilos porta en Pere cada cop?",V,"avg","mitjana_quilos","quilos",c)
c='(.tipus | ascii_downcase) == "rebuig"'
ex("re_reb","Quantes vegades hem baixat el rebuig?",V,"count","viatges",c=c)
ex("re_reb","Quantes bosses de rebuig hem tirat?",V,"sum","bosses_totals","bosses",c)
ex("re_reb","Quants quilos de rebuig hem portat?",V,"sum","quilos_totals","quilos",c)
c='(.persona | ascii_downcase) == "mireia"'
ex("re_mir","Quants viatges ha fet la Mireia?",V,"count","viatges",c=c)
ex("re_mir","Quantes bosses ha portat la Mireia?",V,"sum","bosses_totals","bosses",c)
ex("re_mir","Quants quilos ha tirat la Mireia?",V,"sum","quilos_totals","quilos",c)
ex("re_mir","Quins tipus de residu ha portat la Mireia?",V,"list","tipus","tipus",c)
c=TW
ex("re_tw","Aquesta setmana quantes vegades hem baixat escombraries?",V,"count","viatges",c=c)
ex("re_tw","Quantes bosses hem tirat aquesta setmana?",V,"sum","bosses_totals","bosses",c)
ex("re_tw","Quants quilos hem tirat aquesta setmana?",V,"sum","quilos_totals","quilos",c)
c=LW
ex("re_lw","La setmana passada, quants viatges?",V,"count","viatges",c=c)
ex("re_lw","Quantes bosses vam tirar la setmana passada?",V,"sum","bosses_totals","bosses",c)
ex("re_lw","quants quilos la setmana passada",V,"sum","quilos_totals","quilos",c)
c='(.tipus | ascii_downcase) == "vidre"'
ex("re_vid","Quantes vegades s'ha portat vidre?",V,"count","viatges",c=c)
ex("re_vid","Quants quilos de vidre hem portat?",V,"sum","quilos_totals","quilos",c)
ex("re_vid","Quantes bosses de vidre?",V,"sum","bosses_totals","bosses",c)
ex("re_all","Quants quilos de brossa hem portat en total?",V,"sum","quilos_totals","quilos")
ex("re_all","Qui va fer el viatge més pesat?",V,"max","persona","persona",None,"quilos")
ex("re_all","Quantes bosses hem baixat en total?",V,"sum","bosses_totals","bosses")
ex("re_all","Quants viatges hem fet en total?",V,"count","viatges")

NO=[("Quin temps farà demà?","temps","string"),("Quant val un cafè amb llet al bar?","preu","number"),
("Quants gols ha marcat en Pau?","gols","integer"),("Quant pesa el nadó?","pes","number"),
("Quants euros de pista ha pagat en Pau amb propina?","propina","number"),
("Quin és el telèfon de la professora de piano?","telefon","string"),
("Quantes bosses de plàstic hem comprat al súper?","bosses_comprades","integer"),
("Quants bolets de cep hem trobat, comptats un per un?","ceps","integer")]
NOEX=[{"question":q,"schema":{"type":"object","properties":{k:({"type":t} if t!="string" else {"type":"string"})},"required":[k]},"queries":[],"filter":None} for q,k,t in NO]

# verify
allq={k:v[1] for k,v in Q.items()}
errs=0; sets={}
for sid,e,kind,key in EX:
    r=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(allq),capture_output=True,text=True)
    if r.returncode: print("ERR",e["question"],r.stderr); errs+=1; continue
    o=json.loads(r.stdout)
    props=e["schema"]["properties"]
    ok=isinstance(o,dict) and set(o)==set(props)
    if ok:
        for k,p in props.items():
            v=o[k]; t=p["type"]
            ok&={"integer":isinstance(v,int) and not isinstance(v,bool),"number":isinstance(v,(int,float)) and not isinstance(v,bool),"string":isinstance(v,str),"boolean":isinstance(v,bool),"array":isinstance(v,list)}[t]
    if not ok: print("BAD",e["question"],o); errs+=1
    sets.setdefault(sid,[]).append((kind,o))
for sid,l in sets.items():
    cs=[list(o.values())[0] for k,o in l if k=="count"]; ss=[list(o.values())[0] for k,o in l if k=="sum"]
    if cs and ss and set(cs)&set(ss): print("COINCIDE",sid,cs,ss)
    if len(l)<3: print("small",sid)
# per-query set count
out={"tools":[{"name":n,"queries":[{"name":q,"description":Q[q][0],"records":Q[q][1]} for q in qs]} for n,qs in TOOLS],
     "examples":[e for _,e,_,_ in EX]+NOEX}
json.dump(out,open(OUT,"w"),ensure_ascii=False,indent=1)
from collections import Counter
c=Counter(k for _,_,k,_ in EX)
print("errs",errs,"total",len(out["examples"]),dict(c))
