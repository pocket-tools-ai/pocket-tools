import json, subprocess, sys
D="/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/"
def R(keys, rows): return [dict(zip(keys,r)) for r in rows]
data={}
data["compres_pellets"]=R(["data","proveidor","sacs","import_euros","entrega_a_casa"],[
("2026-12-14","Pellets Pirineu",30,189.0,True),("2026-12-19","Llenya i Foc",20,134.0,False),
("2026-12-23","Pellets Pirineu",40,252.0,True),("2026-12-29","AgroCombustibles",15,99.75,False),
("2027-01-04","Pellets Pirineu",25,162.5,True),("2027-01-07","AgroCombustibles",20,130.0,False),
("2027-01-09","Llenya i Foc",10,68.0,False),("2027-01-13","AgroCombustibles",30,195.0,True),
("2027-01-18","Pellets Pirineu",20,130.0,True),("2027-01-20","Llenya i Foc",25,167.5,False)])
data["classes_ioga"]=R(["data","alumne","classe","minuts","nivell","primera_vegada"],[
("2026-12-15","Marta Vinyals","hatha",60,2,False),("2026-12-17","Jordi Pons","vinyasa",75,3,True),
("2026-12-22","Marta Vinyals","vinyasa",75,3,False),("2026-12-29","Nuria Soler","hatha",60,1,True),
("2027-01-05","Marta Vinyals","hatha",60,2,False),("2027-01-07","Jordi Pons","yin",90,1,False),
("2027-01-12","Nuria Soler","yin",90,1,False),("2027-01-14","Marta Vinyals","yin",90,2,False),
("2027-01-19","Jordi Pons","vinyasa",75,3,False),("2027-01-20","Marta Vinyals","vinyasa",75,3,False)])
data["sortides_restaurant"]=R(["data","restaurant","pagat_per","import_euros","nota","amb_postres"],[
("2026-12-16","La Cantonada","Anna",48.5,7,True),("2026-12-20","Ca la Pepa","Marc",62.0,8,False),
("2026-12-24","El Raco","Anna",85.0,9,True),("2026-12-30","La Cantonada","Marc",41.0,6,False),
("2027-01-03","Sushi Kai","Marc",56.8,7,False),("2027-01-08","Ca la Pepa","Anna",59.2,8,True),
("2027-01-10","El Raco","Marc",91.0,9,True),("2027-01-15","Sushi Kai","Anna",52.0,6,False),
("2027-01-17","La Cantonada","Anna",44.5,7,True),("2027-01-20","Ca la Pepa","Marc",65.3,8,False)])
data["partits_futbol"]=R(["data","rival","gols_a_favor","gols_en_contra","espectadors","a_casa"],[
("2026-12-13","Sant Feliu",2,1,140,True),("2026-12-16","Cassa",4,2,130,True),("2026-12-20","Vilanova",0,3,95,False),
("2026-12-23","Palau",2,2,110,True),("2026-12-27","La Bisbal",1,1,180,True),("2027-01-03","Torello",3,0,210,True),
("2027-01-10","Palau",1,2,120,False),("2027-01-17","Sant Feliu",0,0,160,False),("2027-01-20","Cassa",2,1,125,True)])
data["diari_salut"]=R(["data","moment","tensio_alta","pis_kg","minuts_caminats","en_dejuni"],[
("2026-12-15","mati",132,78.4,30,True),("2026-12-22","vespre",126,78.9,45,False),("2026-12-29","mati",130,78.2,20,True),
("2027-01-02","mati",128,77.9,50,True),("2027-01-06","vespre",124,78.3,35,False),("2027-01-09","mati",127,77.6,60,True),
("2027-01-13","mati",125,77.8,40,True),("2027-01-16","vespre",122,78.0,25,False),("2027-01-19","mati",126,77.5,55,True),
("2027-01-20","vespre",123,77.9,30,False)])
data["vendes_llibres"]=R(["data","titol","genere","exemplars","import_euros","any_edicio"],[
("2026-12-14","La placa del Diamant","novella",2,9.0,1962),("2026-12-18","Cuina de l'avia","cuina",1,12.5,1985),
("2026-12-21","Contes del bosc","infantil",3,10.5,2003),("2026-12-28","Les hores","novella",1,6.0,1998),
("2027-01-02","Poemes d'hivern","poesia",2,8.0,1975),("2027-01-05","Historia de Catalunya","historia",1,15.0,1991),
("2027-01-10","Contes de la lluna","infantil",4,14.0,2010),("2027-01-14","Mirall trencat","novella",3,18.0,1984),
("2027-01-16","Cuina facil","cuina",2,9.5,2001),("2027-01-20","Tirant lo Blanc","novella",1,7.5,1990)])
desc={
"compres_pellets":"Retorna les compres de pellets de l'estufa de llenya: data, proveïdor, nombre de sacs, import en euros i si els han portat a casa.",
"classes_ioga":"Retorna les classes de ioga a les quals ha assistit cada alumne: data, alumne, tipus de classe, durada en minuts, nivell de la classe i si és la seva primera vegada.",
"sortides_restaurant":"Retorna les sortides a restaurants de la parella: data, restaurant, qui ha pagat, import pagat en euros, nota de l'1 al 10 i si han menjat postres.",
"partits_futbol":"Retorna els partits de l'equip de futbol del poble: data, rival, gols a favor, gols en contra, espectadors i si s'ha jugat a casa.",
"diari_salut":"Retorna les mesures del diari de tensió i pes: data, moment del dia, tensió alta, pes en quilos, minuts caminats i si s'ha mesurat en dejú.",
"vendes_llibres":"Retorna les vendes de la parada de llibres de segona mà: data, títol, gènere, exemplars venuts, import en euros i any d'edició."}
tools=[("Pellets de l'estufa","compres_pellets"),("Classes de ioga","classes_ioga"),("Sortides a sopar","sortides_restaurant"),
("Futbol del poble","partits_futbol"),("Diari de tensió i pes","diari_salut"),("Llibres de segona mà","vendes_llibres")]

def S(*ps):
    props={};req=[]
    for p in ps:
        k,t=p[0],p[1]
        if t=="array": props[k]={"type":"array","items":{"type":"string"}}
        else:
            props[k]={"type":t}
            if len(p)>2: props[k]["description"]=p[2]
        req.append(k)
    return {"type":"object","properties":props,"required":req}
def sel(q,c): return f".{q}[]"+(f" | select({c})" if c else "")
def cnt(k,q,c=None): return f"(.{q} | length)" if not c else f"([{sel(q,c)}] | length)"
def sm(k,q,f,c=None): return f"(([{sel(q,c)} | .{f}] | add) // 0)"
def av(k,q,f,c=None): return f"([{sel(q,c)} | .{f}] | add / length)"
def ls(k,q,f,c=None): return f"[{sel(q,c)} | .{f}]"
def yn(q,c): return f"(([{sel(q,c)}] | length) > 0)"
def eq(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
def rng(a,b): return f'.data >= "{a}" and .data <= "{b}"'
ex=[];sets=[]
cur=None
def newset(): 
    global cur; cur=[]; sets.append(cur)
def add(question,schema,q,filt,kind):
    e={"question":question,"schema":schema,"queries":[q] if q else [],"filter":filt}
    ex.append(e); cur.append((len(ex)-1,kind))
def obj(k,expr): return "{"+k+": "+expr+"}"
def one(q,c,g,f,k,fn): return f"{fn}(.{q}[] | select({c})) | {{{k}: .{f}}}" if fn=="first" else None
def best(q,c,g,f,k,fn): return (f"[{sel(q,c)}] | {fn}(.{g}) | {{{k}: .{f}}}" if c else f".{q} | {fn}(.{g}) | {{{k}: .{f}}}")
I=lambda k:(k,"integer"); N=lambda k:(k,"number"); T=lambda k:(k,"string"); A=lambda k:(k,"array"); B=lambda k:(k,"boolean"); DT=lambda k:(k,"string","AAAA-MM-DD")
P="compres_pellets"
def pc(c,q,k,t,**kw): pass

# ---------- PELLETS
q=P
newset()
add("Quantes vegades hem comprat pellets en total?",S(I("compres")),q,obj("compres",cnt("",q)),"c")
add("Quants sacs de pellets hem comprat fins ara?",S(N("total_sacs")),q,obj("total_sacs",sm("",q,"sacs")),"s")
add("Quants diners ens hem deixat en pellets?",S(N("total_euros")),q,obj("total_euros",sm("",q,"import_euros")),"s")
add("De mitjana, quant ens costa cada compra?",S(N("mitjana_euros")),q,obj("mitjana_euros",av("",q,"import_euros")),"a")
add("Quin va ser l'últim proveïdor al qual vam comprar?",S(T("proveidor")),q,best(q,None,"data","proveidor","proveidor","max_by"),"o")
c=eq("proveidor","pellets pirineu")
newset()
add("Quantes compres hem fet a Pellets Pirineu?",S(I("compres")),q,obj("compres",cnt("",q,c)),"c")
add("Quants sacs hem agafat a Pellets Pirineu?",S(N("sacs")),q,obj("sacs",sm("",q,"sacs",c)),"s")
add("Quant hem pagat en total a Pellets Pirineu?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Als de Pellets Pirineu, quants cops hi hem anat?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("què ens costa de mitjana una compra a pellets pirineu",S(N("mitjana")),q,obj("mitjana",av("",q,"import_euros",c)),"a")
c=".entrega_a_casa"
newset()
add("Quantes vegades ens han portat els pellets a casa?",S(I("entregues")),q,obj("entregues",cnt("",q,c)),"c")
add("Quants sacs ens han dut a casa?",S(N("sacs")),q,obj("sacs",sm("",q,"sacs",c)),"s")
add("Quants euros hem pagat de les compres amb entrega a domicili?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Hi ha alguna compra que ens hagin portat a casa?",S(B("hi_ha")),q,obj("hi_ha",yn(q,c)),"y")
c=rng("2027-01-01","2027-01-31")
newset()
add("Quantes compres de pellets hem fet aquest mes?",S(I("compres")),q,obj("compres",cnt("",q,c)),"c")
add("Quants sacs hem comprat aquest mes?",S(N("sacs")),q,obj("sacs",sm("",q,"sacs",c)),"s")
add("Quant ens hem gastat en pellets aquest mes?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Aquest mes, de mitjana, quants sacs per compra?",S(N("mitjana_sacs")),q,obj("mitjana_sacs",av("",q,"sacs",c)),"a")
c=rng("2027-01-18","2027-01-24")
newset()
add("Quantes compres hem fet aquesta setmana?",S(I("compres")),q,obj("compres",cnt("",q,c)),"c")
add("Quants sacs hem comprat aquesta setmana?",S(N("sacs")),q,obj("sacs",sm("",q,"sacs",c)),"s")
add("Quant hem gastat aquesta setmana en pellets?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quins proveïdors hem fet servir aquesta setmana?",S(A("proveidors")),q,obj("proveidors",ls("",q,"proveidor",c)),"l")
c=eq("proveidor","llenya i foc")
newset()
add("quantes compres a Llenya i Foc?",S(I("compres")),q,obj("compres",cnt("",q,c)),"c")
add("quants sacs a Llenya i Foc?",S(N("sacs")),q,obj("sacs",sm("",q,"sacs",c)),"s")
add("Quants euros hem donat a Llenya i Foc?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quina data va ser l'última compra a Llenya i Foc?",S(DT("data")),q,best(q,c,"data","data","data","max_by"),"o")

# ---------- IOGA
q="classes_ioga"
newset()
c=eq("alumne","marta vinyals")
add("Quantes classes ha fet la Marta?",S(I("classes")),q,obj("classes",cnt("",q,c)),"c")
add("Quants minuts de ioga ha fet la Marta?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
add("Quin nivell fa de mitjana la Marta?",S(N("nivell_mitja")),q,obj("nivell_mitja",av("",q,"nivell",c)),"a")
add("Quants cops ha vingut la Marta?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("Quantes hores...",S(N("x")),q,"",'x') if False else None
add("Quanta estona ha dedicat la Marta al ioga en total, en minuts?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
newset()
add("Quantes classes s'han fet en total?",S(I("classes")),q,obj("classes",cnt("",q)),"c")
add("Quants minuts de classe hem sumat entre tots?",S(N("minuts_totals")),q,obj("minuts_totals",sm("",q,"minuts")),"s")
add("Quant dura una classe de mitjana?",S(N("durada_mitjana")),q,obj("durada_mitjana",av("",q,"minuts")),"a")
add("Quina és la classe més llarga que s'ha fet?",S(T("classe")),q,best(q,None,"minuts","classe","classe","max_by"),"o")
c=eq("classe","yin")
newset()
add("Quantes classes de yin hi ha hagut?",S(I("classes")),q,obj("classes",cnt("",q,c)),"c")
add("Quants minuts de yin s'han fet?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
add("Qui ha vingut a yin?",S(A("alumnes")),q,obj("alumnes",ls("",q,"alumne",c)),"l")
add("Quants cops s'ha fet yin?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
c=".primera_vegada"
newset()
add("Quanta gent ha vingut per primer cop?",S(I("nous")),q,obj("nous",cnt("",q,c)),"c")
add("Quants minuts han fet en total els qui venien per primera vegada?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
add("Hi ha hagut alguna classe de primera vegada?",S(B("hi_ha")),q,obj("hi_ha",yn(q,c)),"y")
add("Quins alumnes han provat el ioga per primer cop?",S(A("alumnes")),q,obj("alumnes",ls("",q,"alumne",c)),"l")
c=rng("2027-01-18","2027-01-24")
newset()
add("Quantes classes hi ha hagut aquesta setmana?",S(I("classes")),q,obj("classes",cnt("",q,c)),"c")
add("Quants minuts de ioga s'han fet aquesta setmana?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
add("Aquesta setmana, qui ha vingut?",S(A("alumnes")),q,obj("alumnes",ls("",q,"alumne",c)),"l")
add("Quantes sessions van fer-se aquesta setmana?",S(I("sessions")),q,obj("sessions",cnt("",q,c)),"c")
c=eq("alumne","jordi pons")
newset()
add("Quantes vegades ha vingut en Jordi?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("Quants minuts ha fet en Jordi en total?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts",c)),"s")
add("Quin va ser l'últim dia que va venir en Jordi?",S(DT("data")),q,best(q,c,"data","data","data","max_by"),"o")
add("en jordi, de mitjana, quant dura la classe?",S(N("mitjana")),q,obj("mitjana",av("",q,"minuts",c)),"a")

# ---------- RESTAURANT
q="sortides_restaurant"
c=eq("pagat_per","anna")
newset()
add("Quantes vegades ha pagat l'Anna?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("Quant ha pagat l'Anna en total?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quants euros ha posat l'Anna als restaurants?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quant paga l'Anna de mitjana cada cop?",S(N("mitjana")),q,obj("mitjana",av("",q,"import_euros",c)),"a")
add("Quants sopars ha convidat l'Anna?",S(I("sopars")),q,obj("sopars",cnt("",q,c)),"c")
c=eq("pagat_per","marc")
newset()
add("Quants cops ha pagat en Marc?",S(I("cops")),q,obj("cops",cnt("",q,c)),"c")
add("Quants diners ha gastat en Marc als restaurants?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quin restaurant va pagar en Marc el dia que va gastar més?",S(T("restaurant")),q,best(q,c,"import_euros","restaurant","restaurant","max_by"),"o")
add("Quina nota de mitjana han tret els restaurants que ha pagat en Marc?",S(N("nota_mitjana")),q,obj("nota_mitjana",av("",q,"nota",c)),"a")
newset()
add("Quantes sortides a restaurants hem fet?",S(I("sortides")),q,obj("sortides",cnt("",q)),"c")
add("Quants euros ens hem gastat en total en restaurants?",S(N("total_euros")),q,obj("total_euros",sm("",q,"import_euros")),"s")
add("Quina nota mitjana donem als restaurants?",S(N("nota_mitjana")),q,obj("nota_mitjana",av("",q,"nota")),"a")
add("A quin restaurant vam anar l'última vegada?",S(T("restaurant")),q,best(q,None,"data","restaurant","restaurant","max_by"),"o")
c=eq("restaurant","la cantonada")
newset()
add("Quantes vegades hem anat a La Cantonada?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("Quant ens hem gastat a La Cantonada?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quins dies hem anat a La Cantonada?",S(A("dates")),q,obj("dates",ls("",q,"data",c)),"l")
add("Hem estat mai a La Cantonada?",S(B("hi_som_estats")),q,obj("hi_som_estats",yn(q,c)),"y")
c=rng("2027-01-11","2027-01-17")
newset()
add("Quantes sortides vam fer la setmana passada?",S(I("sortides")),q,obj("sortides",cnt("",q,c)),"c")
add("Quant vam gastar la setmana passada en restaurants?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("La setmana passada, a quins restaurants vam anar?",S(A("restaurants")),q,obj("restaurants",ls("",q,"restaurant",c)),"l")
add("Quants àpats fora vam fer la setmana passada?",S(I("apats")),q,obj("apats",cnt("",q,c)),"c")
c=".amb_postres"
newset()
add("Quantes vegades hem menjat postres?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
add("Quant ens hem gastat en les sortides on vam fer postres?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quina nota mitjana tenen les sortides amb postres?",S(N("nota_mitjana")),q,obj("nota_mitjana",av("",q,"nota",c)),"a")
add("Quants sopars hi ha hagut amb postres?",S(I("sopars")),q,obj("sopars",cnt("",q,c)),"c")

# ---------- FUTBOL
q="partits_futbol"
newset()
add("Quants partits hem jugat?",S(I("partits")),q,obj("partits",cnt("",q)),"c")
add("Quants gols hem marcat en total?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor")),"s")
add("Quants gols hem encaixat en total?",S(N("gols_en_contra")),q,obj("gols_en_contra",sm("",q,"gols_en_contra")),"s")
add("Quanta gent ha vingut a veure'ns en total?",S(N("espectadors")),q,obj("espectadors",sm("",q,"espectadors")),"s")
add("Quants espectadors tenim de mitjana per partit?",S(N("mitjana_espectadors")),q,obj("mitjana_espectadors",av("",q,"espectadors")),"a")
c=".a_casa"
newset()
add("Quants partits hem jugat a casa?",S(I("partits")),q,obj("partits",cnt("",q,c)),"c")
add("Quants gols hem fet jugant a casa?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor",c)),"s")
add("Quants espectadors hem tingut a casa?",S(N("espectadors")),q,obj("espectadors",sm("",q,"espectadors",c)),"s")
add("A casa, quants gols marquem de mitjana?",S(N("mitjana_gols")),q,obj("mitjana_gols",av("",q,"gols_a_favor",c)),"a")
c="(.a_casa | not)"
newset()
add("Quants partits hem jugat fora?",S(I("partits")),q,obj("partits",cnt("",q,c)),"c")
add("Quants gols hem marcat a fora de casa?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor",c)),"s")
add("Quants gols ens han marcat quan hem jugat fora?",S(N("gols_en_contra")),q,obj("gols_en_contra",sm("",q,"gols_en_contra",c)),"s")
add("Quins rivals hem visitat?",S(A("rivals")),q,obj("rivals",ls("",q,"rival",c)),"l")
c=eq("rival","palau")
newset()
add("Quantes vegades hem jugat contra el Palau?",S(I("partits")),q,obj("partits",cnt("",q,c)),"c")
add("Quants gols hem marcat al Palau?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor",c)),"s")
add("Quanta gent va venir en total als partits contra el Palau?",S(N("espectadors")),q,obj("espectadors",sm("",q,"espectadors",c)),"s")
add("Hem jugat alguna vegada contra el Palau?",S(B("hem_jugat")),q,obj("hem_jugat",yn(q,c)),"y")
c=rng("2027-01-01","2027-01-31")
newset()
add("Quants partits hem jugat aquest mes?",S(I("partits")),q,obj("partits",cnt("",q,c)),"c")
add("Quants gols hem marcat aquest mes?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor",c)),"s")
add("Quants espectadors hem tingut aquest gener?",S(N("espectadors")),q,obj("espectadors",sm("",q,"espectadors",c)),"s")
add("Aquest mes, quin partit va tenir més públic? Contra qui?",S(T("rival")),q,best(q,c,"espectadors","rival","rival","max_by"),"o")
c=eq("rival","cassa")
newset()
add("Quants partits hem jugat contra el Cassà?",S(I("partits")),q,obj("partits",cnt("",q,c)),"c")
add("Quants gols li hem fet al Cassà?",S(N("gols")),q,obj("gols",sm("",q,"gols_a_favor",c)),"s")
add("Quant públic de mitjana hi ha als partits amb el Cassà?",S(N("mitjana")),q,obj("mitjana",av("",q,"espectadors",c)),"a")
add("Ahir vam jugar contra el Cassà?",S(B("ahir_cassa")),q,obj("ahir_cassa",yn(q,eq("rival","cassa")+' and .data == "2027-01-20"')),"y")

# ---------- SALUT
q="diari_salut"
newset()
add("Quantes mesures hem apuntat?",S(I("mesures")),q,obj("mesures",cnt("",q)),"c")
add("Quants minuts he caminat en total?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats")),"s")
add("Quina tensió alta tinc de mitjana?",S(N("tensio_mitjana")),q,obj("tensio_mitjana",av("",q,"tensio_alta")),"a")
add("Quin ha estat el meu pes més baix?",S(N("pis")),q,best(q,None,"pis_kg","pis_kg","pis","min_by"),"o")
c=eq("moment","mati")
newset()
add("Quantes vegades m'he pres la tensió al matí?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
add("Quants minuts he caminat els dies que em mesurava al matí?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats",c)),"s")
add("De mitjana, quina tensió alta tinc al matí?",S(N("tensio_mitjana")),q,obj("tensio_mitjana",av("",q,"tensio_alta",c)),"a")
add("quants cops al mati?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
c=eq("moment","vespre")
newset()
add("Quantes mesures tinc fetes al vespre?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
add("Quants minuts de caminar tinc apuntats als vespres?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats",c)),"s")
add("Quin pes tinc de mitjana al vespre?",S(N("pis_mitja")),q,obj("pis_mitja",av("",q,"pis_kg",c)),"a")
add("Quina és la tensió més alta que he tingut al vespre?",S(N("tensio")),q,best(q,c,"tensio_alta","tensio_alta","tensio","max_by"),"o")
c=rng("2027-01-01","2027-01-31")
newset()
add("Quantes mesures he fet aquest mes?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
add("Quants minuts he caminat aquest mes?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats",c)),"s")
add("Quin pes mitjà he tingut aquest mes?",S(N("pis_mitja")),q,obj("pis_mitja",av("",q,"pis_kg",c)),"a")
add("Aquest gener, quants cops m'he mesurat?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")
c=rng("2027-01-11","2027-01-17")
newset()
add("Quantes vegades m'he mesurat la setmana passada?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
add("Quants minuts vaig caminar la setmana passada?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats",c)),"s")
add("Quina tensió alta vaig tenir de mitjana la setmana passada?",S(N("tensio_mitjana")),q,obj("tensio_mitjana",av("",q,"tensio_alta",c)),"a")
add("Quins dies em vaig mesurar la setmana passada?",S(A("dates")),q,obj("dates",ls("",q,"data",c)),"l")
c=rng("2026-12-01","2026-12-31")
newset()
add("Quantes mesures vam fer al desembre?",S(I("mesures")),q,obj("mesures",cnt("",q,c)),"c")
add("Quants minuts vaig caminar al desembre?",S(N("minuts")),q,obj("minuts",sm("",q,"minuts_caminats",c)),"s")
add("Quin va ser el meu pes mitjà al desembre?",S(N("pis_mitja")),q,obj("pis_mitja",av("",q,"pis_kg",c)),"a")
add("Quants cops em vaig mesurar el desembre passat?",S(I("vegades")),q,obj("vegades",cnt("",q,c)),"c")

# ---------- LLIBRES
q="vendes_llibres"
newset()
add("Quantes vendes hem fet?",S(I("vendes")),q,obj("vendes",cnt("",q)),"c")
add("Quants llibres hem venut en total?",S(N("llibres")),q,obj("llibres",sm("",q,"exemplars")),"s")
add("Quant hem facturat amb la parada?",S(N("euros")),q,obj("euros",sm("",q,"import_euros")),"s")
add("Quin preu mitjà té una venda?",S(N("mitjana")),q,obj("mitjana",av("",q,"import_euros")),"a")
add("Quin va ser el llibre més antic que vam vendre?",S(T("titol")),q,best(q,None,"any_edicio","titol","titol","min_by"),"o")
c=eq("genere","novella")
newset()
add("Quantes vendes de novel·la hem fet?",S(I("vendes")),q,obj("vendes",cnt("",q,c)),"c")
add("Quants llibres de novel·la hem venut?",S(N("exemplars")),q,obj("exemplars",sm("",q,"exemplars",c)),"s")
add("Quants diners hem tret de les novel·les?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quins títols de novel·la hem venut?",S(A("titols")),q,obj("titols",ls("",q,"titol",c)),"l")
c=eq("genere","infantil")
newset()
add("Quantes vegades hem venut llibres infantils?",S(I("vendes")),q,obj("vendes",cnt("",q,c)),"c")
add("Quants llibres infantils hem col·locat?",S(N("exemplars")),q,obj("exemplars",sm("",q,"exemplars",c)),"s")
add("Quant hem ingressat amb els infantils?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Hem venut mai cap llibre infantil?",S(B("n_hem_venut")),q,obj("n_hem_venut",yn(q,c)),"y")
c=rng("2027-01-01","2027-01-31")
newset()
add("Quantes vendes hem fet aquest mes?",S(I("vendes")),q,obj("vendes",cnt("",q,c)),"c")
add("Quants llibres hem venut aquest mes?",S(N("llibres")),q,obj("llibres",sm("",q,"exemplars",c)),"s")
add("Quants euros hem fet aquest mes?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Aquest mes, a quant ha sortit cada venda de mitjana?",S(N("mitjana")),q,obj("mitjana",av("",q,"import_euros",c)),"a")
c=rng("2027-01-11","2027-01-17")
newset()
add("Quantes vendes vam fer la setmana passada?",S(I("vendes")),q,obj("vendes",cnt("",q,c)),"c")
add("Quants llibres vam vendre la setmana passada?",S(N("llibres")),q,obj("llibres",sm("",q,"exemplars",c)),"s")
add("Quant vam recaptar la setmana passada?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quins llibres vam vendre la setmana passada?",S(A("titols")),q,obj("titols",ls("",q,"titol",c)),"l")
c=eq("genere","cuina")
newset()
add("Quantes vendes de llibres de cuina?",S(I("vendes")),q,obj("vendes",cnt("",q,c)),"c")
add("Quants llibres de cuina s'han venut?",S(N("exemplars")),q,obj("exemplars",sm("",q,"exemplars",c)),"s")
add("Quants diners han fet els llibres de cuina?",S(N("euros")),q,obj("euros",sm("",q,"import_euros",c)),"s")
add("Quin va ser l'últim llibre de cuina que vam vendre?",S(T("titol")),q,best(q,c,"data","titol","titol","max_by"),"o")

# ---------- unanswerable
un=[("Quin temps farà demà?",S(T("temps"))),
("Quants quilos de pellets hi ha a cada sac?",S(N("quilos"))),
("Quant ha pagat la Marta per les classes de ioga?",S(N("euros"))),
("Quina propina vam deixar l'última vegada al restaurant?",S(N("propina"))),
("Quantes targetes grogues hem rebut aquest any?",S(I("targetes"))),
("Quin colesterol tinc de l'última analítica?",S(N("colesterol"))),
("Qui ha comprat més llibres a la parada?",S(T("comprador"))),
("Quin és el telèfon del vell Joan?",S(T("telefon")))]
for qq,sc in un:
    ex.append({"question":qq,"schema":sc,"queries":[],"filter":None})

out={"tools":[{"name":n,"queries":[{"name":qn,"description":desc[qn],"records":data[qn]}]} for n,qn in tools],"examples":ex}
json.dump(out,open(D+"t62.json","w"),ensure_ascii=False,indent=1)
# verify
bad=0;vals={}
for i,e in enumerate(ex):
    if e["filter"] is None: continue
    inp={e["queries"][0]:data[e["queries"][0]]}
    r=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    try: o=json.loads(r.stdout)
    except Exception: print("FAIL",i,e["question"],r.stderr); bad+=1; continue
    keys=list(e["schema"]["properties"])
    if not isinstance(o,dict) or set(o)!=set(keys) or any(v is None for v in o.values()): print("BAD",i,e["question"],o); bad+=1
    vals[i]=list(o.values())[0]
for s in sets:
    cs=[vals[i] for i,k in s if k=="c"]; ss=[vals[i] for i,k in s if k=="s"]
    if not cs or not ss: print("SET incomplete",[ex[i]["question"] for i,k in s][:1])
    for a in cs:
        if a in ss: print("COINCIDE",ex[s[0][0]]["question"],a,ss)
kinds={}
for s in sets:
    for i,k in s: kinds[k]=kinds.get(k,0)+1
print(len(ex),kinds,"bad",bad)
