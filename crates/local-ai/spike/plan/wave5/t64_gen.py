import json, subprocess
def R(fields, rows): return [dict(zip(fields, r)) for r in rows]
Q = {}
Q["loteria_decims"] = ("Loteria de Nadal de l'oficina", "Aportacions de cada company a la loteria de Nadal: persona, data, dècims comprats, euros posats i si ja ha pagat.",
 R(["persona","data","decims","euros","pagat"], [
 ["Marta","2026-11-03",2,40,True],["Jordi","2026-11-05",1,25,True],["Marta","2026-11-12",3,60,True],["Pau","2026-11-14",5,100,False],
 ["Laia","2026-11-18",2,30,True],["Jordi","2026-11-20",4,80,False],["Pau","2026-11-24",1,20,True],["Carme","2026-11-24",6,120,True],
 ["Laia","2026-11-25",2,40,False],["Marta","2026-11-22",1,15,True]]))
Q["gimnas_sessions"] = ("Registre del gimnàs de casa","Exercicis fets al gimnàs de casa: exercici, data, repeticions, quilos del pes i minuts.",
 R(["exercici","data","repeticions","kilos","minuts"], [
 ["Sentadilla","2026-11-02",30,60,25],["Press de banca","2026-11-04",24,45,20],["Pes mort","2026-11-06",15,80,30],["Sentadilla","2026-11-09",36,62,28],
 ["Dominades","2026-11-11",20,10,15],["Press de banca","2026-11-16",27,47,22],["Pes mort","2026-11-18",18,85,35],["Sentadilla","2026-11-23",32,65,27],
 ["Rem","2026-11-24",40,30,18],["Dominades","2026-11-25",25,10,12]]))
Q["ascensor_aportacions"] = ("Fons de l'ascensor","Aportacions dels veïns al fons de l'ascensor: veïna o veí, data, euros, pis i si els diners ja s'han rebut.",
 R(["veina","data","euros","pis","rebut"], [
 ["Rosa","2026-10-28",50,1,True],["Anton","2026-11-02",80,2,True],["Maria Pia","2026-11-03",30,3,True],["Josep","2026-11-07",80,4,False],
 ["Rosa","2026-11-10",50,1,True],["Soler","2026-11-14",120,5,True],["Anton","2026-11-17",40,2,False],["Maria Pia","2026-11-21",30,3,True],
 ["Josep","2026-11-24",60,4,True],["Soler","2026-11-25",100,5,False]]))
Q["ascensor_reparacions"] = None
Q["forn_coccions"] = ("Forn del taller de ceràmica","Coccions del forn: ceramista, data, peces cuites, hores de cocció, graus assolits i si ha sortit bé.",
 R(["ceramista","data","peces","hores","graus","reeixida"], [
 ["Anna","2026-10-30",14,9,1000,True],["Biel","2026-11-03",8,11,1240,True],["Anna","2026-11-06",20,10,980,False],["Clara","2026-11-10",12,12,1260,True],
 ["Biel","2026-11-13",6,8,1000,True],["Anna","2026-11-17",18,10,1240,True],["Clara","2026-11-20",9,9,1000,False],["Biel","2026-11-24",15,12,1260,True],
 ["Clara","2026-11-25",11,10,980,True]]))
Q["taxi_serveis"] = ("Els viatges del taxi","Viatges del taxi: lloc d'origen, data, quilòmetres, tarifa en euros, passatgers i si ha estat de nit.",
 R(["origen","data","km","euros","passatgers","nocturn"], [
 ["Aeroport","2026-11-16",28,52,2,False],["Centre","2026-11-16",6,11,1,False],["Estacio","2026-11-17",9,16,3,False],["Hospital","2026-11-19",12,21,1,True],
 ["Aeroport","2026-11-20",31,58,4,False],["Centre","2026-11-21",7,14,2,True],["Port","2026-11-23",15,27,2,False],["Estacio","2026-11-24",10,18,1,True],
 ["Aeroport","2026-11-24",29,55,3,False],["Centre","2026-11-25",5,10,1,False]]))
Q["lectura_sessions"] = ("Lectura de la família","Sessions de lectura: qui llegeix, quin llibre, data, pàgines llegides i minuts.",
 R(["lector","llibre","data","pagines","minuts"], [
 ["Nil","Les set boles de cristall","2026-11-15",24,30],["Julia","Matilda","2026-11-16",15,20],["Mare","La placa del Diamant","2026-11-17",22,40],
 ["Pare","Mecanoscrit del segon origen","2026-11-18",30,45],["Nil","Les set boles de cristall","2026-11-20",18,25],["Julia","Matilda","2026-11-22",21,30],
 ["Mare","La placa del Diamant","2026-11-23",16,35],["Pare","Mecanoscrit del segon origen","2026-11-24",26,40],["Nil","Les set boles de cristall","2026-11-24",12,15],
 ["Julia","Matilda","2026-11-25",30,35]]))
Q["lectura_llibres"] = ("Lectura de la família","Llibres acabats: qui l'ha llegit, títol, data d'acabament, pàgines totals, nota i si és en català.",
 R(["lector","titol","data_acabat","pagines_total","nota","en_catala"], [
 ["Nil","Les set boles de cristall","2026-10-25",62,8,True],["Julia","Matilda","2026-11-05",240,9,False],["Mare","La placa del Diamant","2026-11-12",280,7,True],
 ["Pare","Mecanoscrit del segon origen","2026-11-20",220,8,True],["Nil","El petit princep","2026-11-22",96,9,True],["Julia","Les bruixes","2026-11-24",208,6,False],
 ["Mare","Solitud","2026-10-29",440,9,True],["Pare","Dune","2026-11-01",612,7,False]]))
Q["ascensor_reparacions"] = ("Fons de l'ascensor","Reparacions de l'ascensor: proveïdor, data, cost en euros, hores de feina i si tenen garantia.",
 R(["proveidor","data","euros","hores","garantia"], [
 ["Ascensors Vidal","2026-10-20",450,3,True],["Electro Mas","2026-11-04",180,2,False],["Ascensors Vidal","2026-11-12",900,6,True],["Pintures Roca","2026-11-13",260,4,False],
 ["Electro Mas","2026-11-19",120,1,False],["Ascensors Vidal","2026-11-24",300,2,True],["Serralleria Pons","2026-11-20",95,2,False],["Serralleria Pons","2026-11-08",140,1,False]]))
# fix hores: Pons 11-20 -> 2, 11-08 -> 1 ; weekly set 5,7 => hores 1+2=3
Q["ascensor_reparacions"][2][6]["hores"]=2

def sel(q,c): return f".{q}[] | select({c})" if c else f".{q}[]"
def part(k,t,e,kind=None,desc=None): return dict(k=k,t=t,e=e,kind=kind,desc=desc)
def CNT(k,q,c=None): return part(k,"integer", f"([{sel(q,c)}] | length)" if c else f"(.{q} | length)","count")
def SUM(k,q,f,c=None): return part(k,"number", f"(([{sel(q,c)} | .{f}] | add) // 0)","sum")
def AVG(k,q,f,c=None): return part(k,"number", f"([{sel(q,c)} | .{f}] | add / length)","avg")
def LST(k,q,f,c=None): return part(k,"array", f"[{sel(q,c)} | .{f}]","list")
def YN(k,q,c): return part(k,"boolean", f"(([{sel(q,c)}] | length) > 0)","yn")
def MX(k,q,g,f,c=None,fn="max_by",t="string",desc=None):
    base = f"[{sel(q,c)}]" if c else f".{q}"
    return dict(k=k,t=t,e=None,kind="pick",desc=desc,single=f"{base} | {fn}(.{g}) | {{{k}: .{f}}}")
def eq(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
def has(f,v): return f'(.{f} | ascii_downcase | contains("{v}"))'
def rg(a,b,f="data"): return f'.{f} >= "{a}" and .{f} <= "{b}"'
def AND(*c): return " and ".join(c)
WEEK=("2026-11-23","2026-11-29"); LAST=("2026-11-16","2026-11-22"); MONTH=("2026-11-01","2026-11-30")
EXS=[]
def EX(sid,qn,qq,*parts):
    props={}
    for p in parts:
        if p["t"]=="array": props[p["k"]]={"type":"array","items":{"type":"string"}}
        elif p["t"]=="date": props[p["k"]]={"type":"string","description":"AAAA-MM-DD"}
        else: props[p["k"]]={"type":p["t"]}
    if "single" in parts[0]: flt=parts[0]["single"]
    else: flt="{"+", ".join(f'{p["k"]}: {p["e"]}' for p in parts)+"}"
    EXS.append(dict(question=qn,schema={"type":"object","properties":props,"required":list(props)},queries=[qq],filter=flt,_set=sid,_kind=parts[0]["kind"],_k=parts[0]["k"]))
def NO(qn): EXS.append(dict(question=qn,schema={"type":"object","properties":{"resposta":{"type":"string"}},"required":["resposta"]},queries=[],filter=None,_set=None))
D="date"
# ---- loteria
q="loteria_decims"
EX("L1","Quantes aportacions hi ha apuntades a la loteria?",q,CNT("aportacions",q))
EX("L1","Quants euros hem recollit per la loteria fins ara?",q,SUM("euros_recollits",q,"euros"))
EX("L1","Quants dècims portem comprats entre tots?",q,SUM("decims_totals",q,"decims"))
EX("L1","de mitjana quants euros posa cadascú cada cop",q,AVG("euros_mitjans",q,"euros"))
EX("L1","Qui ha fet la millor aportació en diners?",q,MX("persona",q,"euros","persona"))
c=eq("persona","marta")
EX("L2","Quantes vegades ha posat diners la Marta?",q,CNT("vegades",q,c))
EX("L2","Quants euros ha posat la Marta en total?",q,SUM("euros_marta",q,"euros",c))
EX("L2","Quants dècims ha agafat la Marta?",q,SUM("decims_marta",q,"decims",c))
EX("L2","l'última vegada que va pagar la marta, quin dia va ser?",q,MX("ultima_data",q,"data","data",c,t=D))
c="(.pagat | not)"
EX("L3","Quantes aportacions queden per pagar?",q,CNT("pendents",q,c))
EX("L3","Quants euros falten per cobrar?",q,SUM("euros_pendents",q,"euros",c))
EX("L3","Quants dècims no estan pagats encara?",q,SUM("decims_pendents",q,"decims",c))
EX("L3","Qui encara no ha pagat?",q,LST("persones",q,"persona",c))
EX("L3","hi ha algú que no hagi pagat?",q,YN("hi_ha_pendents",q,c))
c=rg(*WEEK)
EX("L4","Quantes aportacions han entrat aquesta setmana?",q,CNT("aportacions_setmana",q,c))
EX("L4","Quants euros hem recollit aquesta setmana?",q,SUM("euros_setmana",q,c and "euros",c))
EX("L4","Quants dècims s'han afegit aquesta setmana?",q,SUM("decims_setmana",q,"decims",c))
c=eq("persona","carme")
EX("L5","Quants cops ha ingressat la Carme?",q,CNT("cops",q,c))
EX("L5","Quant ha ingressat la Carme?",q,SUM("euros_carme",q,"euros",c))
c="(.pagat)"
EX("L6","Quants dècims ja estan pagats?",q,SUM("decims_pagats",q,"decims","(.pagat)"))
EX("L6","Quants pagaments hem rebut ja?",q,CNT("pagaments_rebuts",q,"(.pagat)"))
# ---- gimnas
q="gimnas_sessions"
EX("G1","Quants exercicis tinc apuntats al registre?",q,CNT("exercicis",q))
EX("G1","Quants minuts he entrenat en total?",q,SUM("minuts_totals",q,"minuts"))
EX("G1","Quantes repeticions porto acumulades?",q,SUM("repeticions_totals",q,"repeticions"))
EX("G1","quin pes faig servir de mitjana?",q,AVG("pes_mitja",q,"kilos"))
c=eq("exercici","sentadilla")
EX("G2","Quantes vegades he fet sentadilles?",q,CNT("vegades",q,c))
EX("G2","Quantes sentadilles he fet en total?",q,SUM("repeticions_sentadilla",q,"repeticions",c))
EX("G2","Quants minuts he dedicat a les sentadilles?",q,SUM("minuts_sentadilla",q,"minuts",c))
EX("G2","De mitjana, quants quilos poso a la sentadilla?",q,AVG("kilos_mitjans",q,"kilos",c))
EX("G2","Quin dia vaig fer més pes a la sentadilla?",q,MX("data_millor",q,"kilos","data",c,t=D))
c=rg(*WEEK)
EX("G3","Quants exercicis he fet aquesta setmana?",q,CNT("exercicis_setmana",q,c))
EX("G3","Quantes repeticions he fet aquesta setmana?",q,SUM("repeticions_setmana",q,"repeticions",c))
EX("G3","Quants minuts he entrenat aquesta setmana?",q,SUM("minuts_setmana",q,"minuts",c))
EX("G3","Quins exercicis he fet aquesta setmana?",q,LST("exercicis",q,"exercici",c))
c=eq("exercici","pes mort")
EX("G4","Quants cops he fet pes mort?",q,CNT("cops",q,c))
EX("G4","Quants minuts li he dedicat al pes mort?",q,SUM("minuts_pes_mort",q,"minuts",c))
EX("G4","Quin és el màxim pes que he aixecat al pes mort?",q,MX("pes_maxim",q,"kilos","kilos",c,t="number"))
c=eq("exercici","dominades")
EX("G5","Quantes vegades he fet dominades?",q,CNT("sessions_dominades",q,c))
EX("G5","Quantes dominades he fet en total?",q,SUM("dominades_totals",q,"repeticions",c))
EX("G5","Quantes dominades faig de mitjana cada dia?",q,AVG("dominades_mitjanes",q,"repeticions",c))
c=rg(*LAST)
EX("G6","Quants exercicis vaig fer la setmana passada?",q,CNT("exercicis",q,c))
EX("G6","Quants minuts vaig entrenar la setmana passada?",q,SUM("minuts",q,"minuts",c))
# ---- aportacions ascensor
q="ascensor_aportacions"
EX("A1","Quantes aportacions s'han fet al fons de l'ascensor?",q,CNT("aportacions",q))
EX("A1","Quants euros han posat els veïns en total?",q,SUM("euros_totals",q,"euros"))
EX("A1","Quant posa cada veí de mitjana per cop?",q,AVG("euros_mitjans",q,"euros"))
EX("A1","Qui ha fet l'aportació més gran?",q,MX("veina",q,"euros","veina"))
c=eq("veina","anton")
EX("A2","Quantes vegades ha pagat l'Anton?",q,CNT("vegades",q,c))
EX("A2","Quants diners ha posat l'Anton?",q,SUM("euros_anton",q,"euros",c))
EX("A2","A quin pis viu l'Anton?",q,part("pis","number",None,"x")) if False else None
c="(.rebut | not)"
EX("A3","Quants pagaments encara no han arribat?",q,CNT("pendents",q,c))
EX("A3","Quants euros falten per entrar al fons?",q,SUM("euros_pendents",q,"euros",c))
EX("A3","De qui falten diners?",q,LST("veines",q,"veina",c))
EX("A3","queda algun pagament per rebre?",q,YN("queden_pagaments",q,c))
c=eq("veina","rosa")
EX("A4","Quants cops ha pagat la Rosa?",q,CNT("pagaments",q,c))
EX("A4","Quants euros ha pagat la Rosa fins ara?",q,SUM("euros_rosa",q,"euros",c))
c=rg(*MONTH)
EX("A5","Quantes aportacions hi ha hagut aquest mes?",q,CNT("aportacions_mes",q,c))
EX("A5","Quants euros s'han recollit aquest mes?",q,SUM("euros_mes",q,"euros",c))
EX("A5","Quina és l'última aportació que s'ha fet?",q,MX("ultima_data",q,"data","data",None,t=D))
c=eq("veina","soler")
EX("A6","Quantes vegades han pagat els Soler?",q,CNT("vegades",q,c))
EX("A6","Quants euros han pagat els Soler?",q,SUM("euros_soler",q,"euros",c))
EX("A6","Quin ha estat el pagament més gran dels Soler?",q,MX("import_maxim",q,"euros","euros",c,t="number"))
# ---- reparacions
q="ascensor_reparacions"
EX("R1","Quantes intervencions s'han fet a l'ascensor?",q,CNT("intervencions",q))
EX("R1","Quant ens ha costat arreglar l'ascensor?",q,SUM("cost_total",q,"euros"))
EX("R1","Quantes hores han treballat els operaris en total?",q,SUM("hores_totals",q,"hores"))
EX("R1","Quina ha estat la reparació més cara?",q,MX("proveidor",q,"euros","proveidor"))
c=has("proveidor","vidal")
EX("R2","Quantes vegades ha vingut l'Ascensors Vidal?",q,CNT("visites",q,c))
EX("R2","Quant hem pagat a Ascensors Vidal?",q,SUM("euros_vidal",q,"euros",c))
EX("R2","Quantes hores ha treballat Vidal?",q,SUM("hores_vidal",q,"hores",c))
EX("R2","Quan va venir Vidal per última vegada?",q,MX("ultima_visita",q,"data","data",c,t=D))
c="(.garantia | not)"
EX("R3","Quantes reparacions no tenen garantia?",q,CNT("sense_garantia",q,c))
EX("R3","Quant hem pagat en coses sense garantia?",q,SUM("euros_sense_garantia",q,"euros",c))
EX("R3","Quantes hores s'han fet sense garantia?",q,SUM("hores_sense_garantia",q,"hores",c))
EX("R3","Quins proveïdors no donen garantia?",q,LST("proveidors",q,"proveidor",c))
c=rg(*MONTH)
EX("R4","Quantes reparacions s'han fet aquest mes?",q,CNT("reparacions_mes",q,c))
EX("R4","Quant hem gastat aquest mes en l'ascensor?",q,SUM("euros_mes",q,"euros",c))
EX("R4","Quantes hores de feina hi ha hagut aquest mes?",q,SUM("hores_mes",q,"hores",c))
c=rg(*LAST)
EX("R5","Quantes reparacions es van fer la setmana passada?",q,CNT("reparacions",q,c))
EX("R5","Quants euros vam pagar la setmana passada?",q,SUM("euros",q,"euros",c))
EX("R5","Quantes hores es va treballar la setmana passada?",q,SUM("hores",q,"hores",c))
c=has("proveidor","electro")
EX("R6","Quants cops ha vingut Electro Mas?",q,CNT("visites",q,c))
EX("R6","Quant ens ha cobrat Electro Mas?",q,SUM("euros_electro",q,"euros",c))
# ---- forn
q="forn_coccions"
EX("F1","Quantes coccions hem fet?",q,CNT("coccions",q))
EX("F1","Quantes peces hem coit en total?",q,SUM("peces_totals",q,"peces"))
EX("F1","Quantes hores ha estat encès el forn?",q,SUM("hores_totals",q,"hores"))
EX("F1","a quants graus coem de mitjana?",q,AVG("graus_mitjans",q,"graus"))
EX("F1","Quina és la temperatura més alta que hem assolit?",q,MX("graus_maxims",q,"graus","graus",None,t="number"))
c=eq("ceramista","anna")
EX("F2","Quantes vegades ha encès el forn l'Anna?",q,CNT("coccions_anna",q,c))
EX("F2","Quantes peces ha coit l'Anna?",q,SUM("peces_anna",q,"peces",c))
EX("F2","Quantes hores de forn ha gastat l'Anna?",q,SUM("hores_anna",q,"hores",c))
EX("F2","A quants graus cou l'Anna de mitjana?",q,AVG("graus_anna",q,"graus",c))
c="(.reeixida | not)"
EX("F3","Quantes coccions han sortit malament?",q,CNT("coccions_fallides",q,c))
EX("F3","Quantes peces hem perdut amb les coccions fallides?",q,SUM("peces_fallides",q,"peces",c))
EX("F3","Qui ha tingut coccions que han sortit malament?",q,LST("ceramistes",q,"ceramista",c))
EX("F3","ha sortit malament alguna cocció?",q,YN("hi_ha_fallides",q,c))
c=rg(*MONTH)
EX("F4","Quantes coccions hem fet aquest mes?",q,CNT("coccions_mes",q,c))
EX("F4","Quantes peces hem fet aquest mes?",q,SUM("peces_mes",q,"peces",c))
EX("F4","Quantes hores hem tingut el forn encès aquest mes?",q,SUM("hores_mes",q,"hores",c))
c=eq("ceramista","biel")
EX("F5","Quants cops ha cuit el Biel?",q,CNT("coccions_biel",q,c))
EX("F5","Quantes peces ha fet el Biel?",q,SUM("peces_biel",q,"peces",c))
EX("F5","Quantes hores de forn porta el Biel?",q,SUM("hores_biel",q,"hores",c))
c=rg(*WEEK)
EX("F6","Quantes coccions hi ha hagut aquesta setmana?",q,CNT("coccions_setmana",q,c))
EX("F6","Quantes peces han passat pel forn aquesta setmana?",q,SUM("peces_setmana",q,"peces",c))
# ---- taxi
q="taxi_serveis"
EX("T1","Quants viatges he fet?",q,CNT("viatges",q))
EX("T1","Quants quilòmetres porto fets?",q,SUM("km_totals",q,"km"))
EX("T1","Quants diners he facturat en total?",q,SUM("euros_totals",q,"euros"))
EX("T1","Quants passatgers he portat?",q,SUM("passatgers_totals",q,"passatgers"))
EX("T1","de mitjana quants km fa cada viatge",q,AVG("km_mitjans",q,"km"))
c=eq("origen","aeroport")
EX("T2","Quants viatges he fet des de l'aeroport?",q,CNT("viatges_aeroport",q,c))
EX("T2","Quants quilòmetres he fet amb viatges de l'aeroport?",q,SUM("km_aeroport",q,"km",c))
EX("T2","Quants euros he cobrat als de l'aeroport?",q,SUM("euros_aeroport",q,"euros",c))
EX("T2","Quants passatgers he recollit a l'aeroport?",q,SUM("passatgers_aeroport",q,"passatgers",c))
c=rg(*WEEK)
EX("T3","Quants viatges he fet aquesta setmana?",q,CNT("viatges_setmana",q,c))
EX("T3","Quants quilòmetres he fet aquesta setmana?",q,SUM("km_setmana",q,"km",c))
EX("T3","Quant he facturat aquesta setmana?",q,SUM("euros_setmana",q,"euros",c))
c=rg(*LAST)
EX("T4","Quants viatges vaig fer la setmana passada?",q,CNT("viatges",q,c))
EX("T4","Quants km vaig fer la setmana passada?",q,SUM("km",q,"km",c))
EX("T4","Quant vaig guanyar la setmana passada?",q,SUM("euros",q,"euros",c))
c="(.nocturn)"
EX("T5","Quants viatges de nit he fet?",q,CNT("viatges_nit",q,c))
EX("T5","Quants quilòmetres he fet de nit?",q,SUM("km_nit",q,"km",c))
EX("T5","Quants euros he cobrat de nit?",q,SUM("euros_nit",q,"euros",c))
EX("T5","Quants passatgers he portat de nit?",q,SUM("passatgers_nit",q,"passatgers",c))
c=eq("origen","centre")
EX("T6","Quantes vegades he sortit del centre?",q,CNT("sortides_centre",q,c))
EX("T6","Quants quilòmetres he fet sortint del centre?",q,SUM("km_centre",q,"km",c))
EX("T6","Quin ha estat el viatge del centre més car?",q,MX("tarifa_maxima",q,"euros","euros",c,t="number"))
c=rg("2026-11-24","2026-11-24")
EX("T7","Quants viatges vaig fer ahir?",q,CNT("viatges_ahir",q,c))
EX("T7","Quants quilòmetres vaig fer ahir?",q,SUM("km_ahir",q,"km",c))
EX("T7","Quants euros vaig cobrar ahir?",q,SUM("euros_ahir",q,"euros",c))
# ---- lectura sessions
q="lectura_sessions"
EX("S1","Quantes sessions de lectura portem?",q,CNT("sessions",q))
EX("S1","Quantes pàgines hem llegit entre tots?",q,SUM("pagines_totals",q,"pagines"))
EX("S1","Quants minuts hem dedicat a llegir?",q,SUM("minuts_totals",q,"minuts"))
EX("S1","normalment quantes pàgines es llegeixen cada vegada?",q,AVG("pagines_mitjanes",q,"pagines"))
c=eq("lector","julia")
EX("S2","Quantes vegades ha llegit la Júlia?",q,CNT("vegades_julia",q,c))
EX("S2","Quantes pàgines ha llegit la Júlia?",q,SUM("pagines_julia",q,"pagines",c))
EX("S2","Quants minuts ha llegit la Júlia?",q,SUM("minuts_julia",q,"minuts",c))
c=eq("lector","nil")
EX("S3","Quants cops ha llegit el Nil?",q,CNT("vegades_nil",q,c))
EX("S3","Quantes pàgines ha llegit el Nil?",q,SUM("pagines_nil",q,"pagines",c))
EX("S3","Quins llibres ha llegit el Nil?",q,LST("llibres",q,"llibre",c))
c=rg(*WEEK)
EX("S4","Quantes sessions hi ha hagut aquesta setmana?",q,CNT("sessions_setmana",q,c))
EX("S4","Quantes pàgines hem llegit aquesta setmana?",q,SUM("pagines_setmana",q,"pagines",c))
EX("S4","Quants minuts hem llegit aquesta setmana?",q,SUM("minuts_setmana",q,"minuts",c))
c=eq("lector","pare")
EX("S5","Quants cops ha llegit el pare?",q,CNT("vegades_pare",q,c))
EX("S5","Quantes pàgines ha llegit el pare?",q,SUM("pagines_pare",q,"pagines",c))
c=rg("2026-11-24","2026-11-24")
EX("S6","Quantes sessions de lectura vam fer ahir?",q,CNT("sessions_ahir",q,c))
EX("S6","Quantes pàgines vam llegir ahir?",q,SUM("pagines_ahir",q,"pagines",c))
EX("S6","Quants minuts vam llegir ahir?",q,SUM("minuts_ahir",q,"minuts",c))
# ---- llibres
q="lectura_llibres"
EX("B1","Quants llibres hem acabat?",q,CNT("llibres",q))
EX("B1","Quantes pàgines tenen tots els llibres acabats?",q,SUM("pagines_totals",q,"pagines_total"))
EX("B1","Quina nota donem de mitjana als llibres?",q,AVG("nota_mitjana",q,"nota"))
EX("B1","Quin és el llibre més gros que hem llegit?",q,MX("titol",q,"pagines_total","titol"))
c=eq("lector","julia")
EX("B2","Quants llibres ha acabat la Júlia?",q,CNT("llibres_julia",q,c))
EX("B2","Quantes pàgines han sumat els llibres de la Júlia?",q,SUM("pagines_julia",q,"pagines_total",c))
EX("B2","Quina nota li posa la Júlia als llibres de mitjana?",q,AVG("nota_julia",q,"nota",c))
c="(.en_catala)"
EX("B3","Quants llibres hem llegit en català?",q,CNT("llibres_catala",q,c))
EX("B3","Quantes pàgines hem llegit en català?",q,SUM("pagines_catala",q,"pagines_total",c))
EX("B3","Quins llibres són en català?",q,LST("titols",q,"titol",c))
c=rg(*MONTH,f="data_acabat")
EX("B4","Quants llibres hem acabat aquest mes?",q,CNT("llibres_mes",q,c))
EX("B4","Quantes pàgines hem acabat aquest mes?",q,SUM("pagines_mes",q,"pagines_total",c))
c=eq("lector","mare")
EX("B5","Quants llibres ha acabat la mare?",q,CNT("llibres_mare",q,c))
EX("B5","Quantes pàgines tenen els llibres de la mare?",q,SUM("pagines_mare",q,"pagines_total",c))
EX("B5","Quina nota mitjana posa la mare?",q,AVG("nota_mare",q,"nota",c))
c=rg(*LAST,f="data_acabat")
EX("B6","Quants llibres vam acabar la setmana passada?",q,CNT("llibres",q,c))
EX("B6","Quantes pàgines van sumar els llibres de la setmana passada?",q,SUM("pagines",q,"pagines_total",c))
EX("B6","Hi ha cap llibre acabat la setmana passada?",q,YN("hi_ha",q,c))
for n in ["Quin temps farà demà a Girona?","Quants gols ha marcat el Barça aquest any?","Quin és el telèfon de la Marta?",
 "Quants euros hem gastat en benzina?","Quina és la capital d'Austràlia?","Quantes calories he cremat al gimnas?",
 "Quant val un bitllet de tren a Barcelona?","Qui ha guanyat la lliga de bàsquet?"]: NO(n)
# tweak NO questions to better match tool themes
# --- build
tools={}
names={"loteria_decims":0,"gimnas_sessions":1,"ascensor_aportacions":2,"ascensor_reparacions":2,"forn_coccions":3,"taxi_serveis":4,"lectura_sessions":5,"lectura_llibres":5}
order=[]
for qn,v in Q.items():
    t,desc,recs=v
    if t not in tools: tools[t]=[]; order.append(t)
    tools[t].append({"name":qn,"description":desc,"records":recs})
tl=[{"name":t,"queries":tools[t]} for t in order]
allrec={qn:v[2] for qn,v in Q.items()}
import sys
bad=0; vals={}
for e in EXS:
    if e["filter"] is None: continue
    r=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(allrec),capture_output=True,text=True)
    if r.returncode: print("ERR",e["question"],r.stderr); bad+=1; continue
    o=json.loads(r.stdout)
    if not isinstance(o,dict) or set(o)!=set(e["schema"]["properties"]): print("KEYS",e["question"],o); bad+=1; continue
    for k,s in e["schema"]["properties"].items():
        v=o[k]; t=s["type"]
        ok={"integer":isinstance(v,int) and not isinstance(v,bool),"number":isinstance(v,(int,float)) and not isinstance(v,bool),"string":isinstance(v,str),"boolean":isinstance(v,bool),"array":isinstance(v,list)}[t]
        if not ok or v is None: print("TYPE",e["question"],o); bad+=1
    if e["_set"]: vals.setdefault(e["_set"],{}).setdefault(e["_kind"],[]).append((o[e["_k"]],e["question"]))
for s,d in vals.items():
    cs=[v for v,_ in d.get("count",[])]; ss=[v for v,_ in d.get("sum",[])]
    if not cs or not ss: print("MISSING",s,list(d))
    if set(cs)&set(ss): print("COLLIDE",s,d)
    # print summary
    print(s,{k:[v for v,_ in x] for k,x in d.items()})
out={"tools":tl,"examples":[{k:v for k,v in e.items() if not k.startswith("_")} for e in EXS]}
json.dump(out,open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/t64.json","w"),ensure_ascii=False,indent=1)
from collections import Counter
print(len(EXS),Counter(e["_kind"] for e in EXS if e["filter"]),"bad",bad)
