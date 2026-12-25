import json
D="/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/t63.json"
def sel(q,c): return f".{q}[] | select({c})" if c else f".{q}[]"
def cnt(q,c=None): return ("integer", f"({'.'+q} | length)" if not c else f"([{sel(q,c)}] | length)")
def sm(q,f,c=None): return ("number", f"(([{sel(q,c)} | .{f}] | add) // 0)")
def av(q,f,c=None): return ("number", f"([{sel(q,c)} | .{f}] | add / length)")
def ls(q,f,c=None): return ("array", f"[{sel(q,c)} | .{f}]")
def yn(q,c): return ("boolean", f"(([{sel(q,c)}] | length) > 0)")
EX=[]
def ex(question,q,*items):
    props={k:t for k,(t,_) in items}
    f="{"+", ".join(f"{k}: {e}" for k,(_,e) in items)+"}"
    EX.append(dict(question=question,props=props,queries=[q],filter=f))
def top(question,q,key,outf,outt,g,c=None,fn="max_by"):
    base=f"[{'.'+q}[] | select({c})]" if c else f".{q}"
    EX.append(dict(question=question,props={key:outt},queries=[q],filter=f"{base} | {fn}(.{g}) | {{{key}: .{outf}}}"))
def none(question):
    EX.append(dict(question=question,props={"resultat":"number"},queries=[],filter=None))
def eq(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
def rng(a,b): return f'.data >= "{a}" and .data <= "{b}"'

# ---- data
camp=[("Marta","menjar","2027-06-25",48.5,6,True),("Pere","gasolina","2027-06-25",62,4,True),("Laia","menjar","2027-06-26",35.2,6,True),("Marta","lloguer parcela","2027-06-25",90,6,True),("Joan","gel","2027-06-26",8,6,True),("Pere","peatge","2027-06-27",14.6,4,False),("Laia","gasolina","2027-06-27",55,4,False),("Joan","menjar","2027-06-27",27.8,6,False),("Marta","llenya","2027-06-26",12,6,True),("Pere","menjar","2027-07-01",41,6,False)]
camp=[dict(zip(["persona","concepte","data","import_euros","persones_repartides","liquidat"],r)) for r in camp]
ous=[("Joan","matí","2027-06-24",9,1.5,False),("Marta","matí","2027-06-25",11,1.5,True),("Joan","tarda","2027-06-26",7,1.0,False),("Joan","matí","2027-06-28",10,1.5,False),("Marta","matí","2027-06-29",12,1.5,False),("Marta","tarda","2027-06-29",6,1.0,False),("Joan","matí","2027-06-30",8,1.5,True),("Núria","matí","2027-07-01",13,2.0,False),("Marta","tarda","2027-07-01",5,1.5,False),("Joan","matí","2027-07-02",9,1.5,False)]
ous=[dict(zip(["responsable","torn","data","ous","pinso_kg","plou"],r)) for r in ous]
tro=[("anglès","Cafè Vora","2027-06-04",8,90,True),("alemany","Biblioteca","2027-06-07",5,60,False),("anglès","Cafè Vora","2027-06-11",9,100,True),("francès","Biblioteca","2027-06-14",4,75,False),("anglès","Biblioteca","2027-06-18",7,90,False),("alemany","Cafè Vora","2027-06-21",6,80,True),("anglès","Cafè Vora","2027-06-25",10,110,True),("francès","Casal","2027-06-28",5,70,False),("alemany","Casal","2027-07-01",7,85,True)]
tro=[dict(zip(["idioma","lloc","data","assistents","durada_minuts","amb_berenar"],r)) for r in tro]
res=[("Soler","2027-06-06",4,5,520,True),("Ferrer","2027-06-12",7,2,640,True),("Roca","2027-06-20",3,4,390,True),("Soler","2027-06-27",2,5,260,True),("Vidal","2027-07-02",5,3,450,True),("Ferrer","2027-07-10",6,2,560,False),("Roca","2027-07-17",10,4,1100,True),("Vidal","2027-07-25",3,3,330,False),("Soler","2027-08-01",7,6,910,False),("Ferrer","2027-08-08",4,2,380,False)]
res=[dict(zip(["hoste","data","nits","persones","import_euros","confirmada"],r)) for r in res]
cap=[("Ramon","truita","2027-06-05",2.4,3,12),("Ramon","carpa","2027-06-12",6.5,2,19),("Lluís","truita","2027-06-12",1.8,2,13),("Mercè","barb","2027-06-19",3.2,4,18),("Lluís","carpa","2027-06-19",9.0,3,20),("Ramon","truita","2027-06-26",3.1,4,14),("Mercè","truita","2027-06-26",2.2,3,14),("Lluís","barb","2027-06-30",2.7,5,21),("Mercè","carpa","2027-07-01",7.4,2,22),("Ramon","barb","2027-07-01",1.6,2,21)]
cap=[dict(zip(["pescador","especie","data","quilos","peces","temperatura_aigua"],r)) for r in cap]
can=[("Puig","2027-06-05",3,24,4,True),("Vila","2027-06-08",4,32,2,True),("Puig","2027-06-12",5,40,4,True),("Serra","2027-06-15",2.5,20,7,True),("Vila","2027-06-19",3,24,2,True),("Puig","2027-06-26",4,36,4,True),("Serra","2027-06-27",3,27,7,False),("Vila","2027-06-30",5,45,2,False),("Puig","2027-07-01",3.5,31.5,4,False)]
can=[dict(zip(["familia","data","hores","euros","edat_infant","pagat"],r)) for r in can]

# ---- camping
q="despeses_campament"
ex("Quantes despeses hem apuntat del càmping?",q,("num_despeses",cnt(q)))
ex("Quant hem gastat en total a l'excursió?",q,("total_euros",sm(q,"import_euros")))
ex("De mitjana, quant ens ha costat cada compra?",q,("mitjana_euros",av(q,"import_euros")))
top("Quina ha estat la despesa més cara?",q,"concepte","concepte","string","import_euros")
ex("entre quanta gent ens repartíem les coses normalment",q,("mitjana_persones",av(q,"persones_repartides")))
c=eq("persona","marta")
ex("Quantes coses ha pagat la Marta?",q,("num_despeses",cnt(q,c)))
ex("quants diners ha posat la marta",q,("total_euros",sm(q,"import_euros",c)))
ex("Què ha pagat la Marta?",q,("conceptes",ls(q,"concepte",c)))
ex("La Marta ha pagat alguna cosa de gasolina?",q,("n_hi_ha",yn(q,c+" and "+eq("concepte","gasolina"))))
ex("Quant ha pagat la Marta de mitjana cada cop?",q,("mitjana_euros",av(q,"import_euros",c)))
c=eq("concepte","menjar")
ex("Quantes vegades hem comprat menjar?",q,("num_compres",cnt(q,c)))
ex("Quants diners ens hem deixat en menjar?",q,("total_euros",sm(q,"import_euros",c)))
ex("Qui ha comprat menjar?",q,("persones",ls(q,"persona",c)))
top("Quin dia va ser l'última compra de menjar?",q,"data","data",("date"),"data",c)
c="(.liquidat | not)"
ex("Quantes despeses queden per liquidar?",q,("num_despeses",cnt(q,c)))
ex("Quants euros falten per liquidar?",q,("total_euros",sm(q,"import_euros",c)))
ex("Quines coses encara no s'han liquidat?",q,("conceptes",ls(q,"concepte",c)))
ex("Hi ha alguna cosa pendent de més de 50 euros?",q,("n_hi_ha",yn(q,c+" and .import_euros > 50")))
c=rng("2027-06-21","2027-06-27")
ex("Quantes despeses vam fer la setmana passada?",q,("num_despeses",cnt(q,c)))
ex("Quant vam gastar la setmana passada?",q,("total_euros",sm(q,"import_euros",c)))
ex("la setmana passada, de mitjana, quant va costar cada despesa?",q,("mitjana_euros",av(q,"import_euros",c)))
# ---- eggs
q="ous_galliner"
c=eq("responsable","joan")
ex("Quantes vegades s'ha ocupat en Joan del galliner?",q,("num_recollides",cnt(q,c)))
ex("Quants ous ha recollit en Joan?",q,("total_ous",sm(q,"ous",c)))
ex("Quants quilos de pinso ha donat en Joan?",q,("total_pinso_kg",sm(q,"pinso_kg",c)))
ex("Normalment quants ous recull en Joan cada cop?",q,("mitjana_ous",av(q,"ous",c)))
top("Quin dia en Joan va recollir més ous?",q,"data","data","date","ous",c)
c=rng("2027-06-28","2027-07-04")
ex("Quantes recollides hem fet aquesta setmana?",q,("num_recollides",cnt(q,c)))
ex("Quants ous portem aquesta setmana?",q,("total_ous",sm(q,"ous",c)))
ex("Quant pinso hem gastat aquesta setmana?",q,("total_pinso_kg",sm(q,"pinso_kg",c)))
ex("de mitjana quants ous per recollida aquesta setmana",q,("mitjana_ous",av(q,"ous",c)))
ex("Ha plogut algun dia aquesta setmana?",q,("n_hi_ha",yn(q,c+" and .plou")))
c=eq("torn","tarda")
ex("Quants cops hem recollit a la tarda?",q,("num_recollides",cnt(q,c)))
ex("Quants ous surten a la tarda?",q,("total_ous",sm(q,"ous",c)))
ex("Quants quilos de pinso donem a la tarda?",q,("total_pinso_kg",sm(q,"pinso_kg",c)))
ex("Quins dies hem recollit a la tarda?",q,("dies",ls(q,"data",c)))
c=".plou"
ex("Quantes recollides hem fet amb pluja?",q,("num_recollides",cnt(q,c)))
ex("Quants ous vam tenir els dies de pluja?",q,("total_ous",sm(q,"ous",c)))
ex("Quant pinso vam gastar quan plovia?",q,("total_pinso_kg",sm(q,"pinso_kg",c)))
ex("Quantes anotacions té el galliner?",q,("num_recollides",cnt(q)))
ex("Quants ous hem recollit en total?",q,("total_ous",sm(q,"ous")))
ex("Quant pinso s'ha gastat en total?",q,("total_pinso_kg",sm(q,"pinso_kg")))
top("Quin dia hi va haver més ous?",q,"data","data","date","ous")
ex("ous per recollida de mitjana?",q,("mitjana_ous",av(q,"ous")))
# ---- trobades
q="trobades"
c=eq("idioma","anglès")
ex("Quantes trobades hem fet en anglès?",q,("num_trobades",cnt(q,c)))
ex("Quanta gent ha vingut en total a les d'anglès?",q,("total_assistents",sm(q,"assistents",c)))
ex("Quants minuts hem parlat en anglès?",q,("total_minuts",sm(q,"durada_minuts",c)))
ex("A anglès, quanta gent ve de mitjana?",q,("mitjana_assistents",av(q,"assistents",c)))
top("Quin dia va ser la trobada d'anglès més llarga?",q,"data","data","date","durada_minuts",c)
c="(.amb_berenar)"
ex("Quantes trobades han tingut berenar?",q,("num_trobades",cnt(q,c)))
ex("Quants assistents hem sumat en les trobades amb berenar?",q,("total_assistents",sm(q,"assistents",c)))
ex("Quanta estona hem estat en les trobades amb berenar?",q,("total_minuts",sm(q,"durada_minuts",c)))
ex("On hem berenat?",q,("llocs",ls(q,"lloc",c)))
c=eq("lloc","biblioteca")
ex("Quantes vegades ens hem trobat a la biblioteca?",q,("num_trobades",cnt(q,c)))
ex("Quanta gent en total ha vingut a la biblioteca?",q,("total_assistents",sm(q,"assistents",c)))
ex("Quants minuts hem passat a la biblioteca?",q,("total_minuts",sm(q,"durada_minuts",c)))
ex("Quant duren de mitjana les trobades de la biblioteca?",q,("mitjana_minuts",av(q,"durada_minuts",c)))
ex("Quins idiomes hem treballat a la biblioteca?",q,("idiomes",ls(q,"idioma",c)))
c=rng("2027-06-21","2027-06-27")
ex("Quantes trobades vam fer la setmana passada?",q,("num_trobades",cnt(q,c)))
ex("Quantes persones van venir la setmana passada?",q,("total_assistents",sm(q,"assistents",c)))
ex("Quants minuts vam xerrar la setmana passada?",q,("total_minuts",sm(q,"durada_minuts",c)))
ex("La setmana passada hi va haver berenar?",q,("n_hi_ha",yn(q,c+" and .amb_berenar")))
ex("Quantes trobades portem fetes?",q,("num_trobades",cnt(q)))
ex("Quants assistents hem tingut en total?",q,("total_assistents",sm(q,"assistents")))
ex("Quants minuts de conversa portem en total?",q,("total_minuts",sm(q,"durada_minuts")))
ex("De mitjana, quanta gent ve a cada trobada?",q,("mitjana_assistents",av(q,"assistents")))
top("Quin dia es va reunir més gent?",q,"data","data","date","assistents")
# ---- reserves
q="reserves"
c=eq("hoste","soler")
ex("Quantes vegades han vingut els Soler?",q,("num_reserves",cnt(q,c)))
ex("Quantes nits s'han quedat els Soler?",q,("total_nits",sm(q,"nits",c)))
ex("Quants euros ens paguen els Soler?",q,("total_euros",sm(q,"import_euros",c)))
ex("Els Soler, de mitjana, quanta gent són?",q,("mitjana_persones",av(q,"persones",c)))
c="(.confirmada | not)"
ex("Quantes reserves falta confirmar?",q,("num_reserves",cnt(q,c)))
ex("Quantes nits tenim sense confirmar?",q,("total_nits",sm(q,"nits",c)))
ex("Quants diners hi ha en reserves sense confirmar?",q,("total_euros",sm(q,"import_euros",c)))
ex("Qui no ha confirmat?",q,("hostes",ls(q,"hoste",c)))
c=rng("2027-07-01","2027-07-31")
ex("Quantes reserves tenim aquest mes?",q,("num_reserves",cnt(q,c)))
ex("Quantes nits ens ocuparan aquest mes?",q,("total_nits",sm(q,"nits",c)))
ex("Quants euros entraran aquest mes?",q,("total_euros",sm(q,"import_euros",c)))
top("Qui té la reserva més cara aquest mes?",q,"hoste","hoste","string","import_euros",c)
c=eq("hoste","ferrer")
ex("Quantes reserves té la Ferrer?",q,("num_reserves",cnt(q,c)))
ex("Quantes nits en total ha reservat la Ferrer?",q,("total_nits",sm(q,"nits",c)))
ex("Quant ens ha de pagar la Ferrer en total?",q,("total_euros",sm(q,"import_euros",c)))
ex("Hi ha alguna reserva de la Ferrer ja confirmada?",q,("n_hi_ha",yn(q,c+" and .confirmada")))
ex("Quantes reserves hi ha en total?",q,("num_reserves",cnt(q)))
ex("Quantes nits de lloguer sumem?",q,("total_nits",sm(q,"nits")))
ex("Quants diners tenim en reserves?",q,("total_euros",sm(q,"import_euros")))
ex("Quant val de mitjana una reserva?",q,("mitjana_euros",av(q,"import_euros")))
top("Qui s'hi queda més nits seguides?",q,"hoste","hoste","string","nits")
c=rng("2027-07-05","2027-07-11")
ex("Quantes reserves comencen la setmana que ve?",q,("num_reserves",cnt(q,c)))
ex("Quantes nits ens ocuparan la setmana que ve?",q,("total_nits",sm(q,"nits",c)))
ex("Quants euros entren la setmana que ve?",q,("total_euros",sm(q,"import_euros",c)))
ex("Qui arriba la setmana que ve?",q,("hostes",ls(q,"hoste",c)))
# ---- captures
q="captures"
c=eq("pescador","ramon")
ex("Quantes captures ha fet en Ramon?",q,("num_captures",cnt(q,c)))
ex("Quants quilos ha pescat en Ramon?",q,("total_quilos",sm(q,"quilos",c)))
ex("Quants peixos ha tret en Ramon?",q,("total_peces",sm(q,"peces",c)))
ex("Quin pes mitjà porta en Ramon cada sortida?",q,("mitjana_quilos",av(q,"quilos",c)))
top("Què va ser el més pesat que va pescar en Ramon?",q,"especie","especie","string","quilos",c)
c=eq("especie","truita")
ex("Quantes vegades s'ha pescat truita?",q,("num_captures",cnt(q,c)))
ex("Quants quilos de truita portem?",q,("total_quilos",sm(q,"quilos",c)))
ex("Quantes truites hem tret?",q,("total_peces",sm(q,"peces",c)))
ex("Qui ha pescat truita?",q,("pescadors",ls(q,"pescador",c)))
ex("A quina temperatura de mitjana pesquem truita?",q,("mitjana_temperatura",av(q,"temperatura_aigua",c)))
c=eq("pescador","mercè")
ex("Quants cops ha anat a pescar la Mercè?",q,("num_captures",cnt(q,c)))
ex("Quants quilos ha portat la Mercè?",q,("total_quilos",sm(q,"quilos",c)))
ex("Quantes peces ha pescat la Mercè?",q,("total_peces",sm(q,"peces",c)))
ex("La Mercè ha pescat alguna carpa?",q,("n_hi_ha",yn(q,c+" and "+eq("especie","carpa"))))
c='.data == "2027-07-01"'
ex("Quantes captures vam anotar ahir?",q,("num_captures",cnt(q,c)))
ex("Quants quilos vam treure ahir?",q,("total_quilos",sm(q,"quilos",c)))
ex("Quantes peces vam pescar ahir?",q,("total_peces",sm(q,"peces",c)))
ex("Quines espècies van picar ahir?",q,("especies",ls(q,"especie",c)))
c=rng("2027-06-21","2027-06-27")
ex("Quantes captures hi va haver la setmana passada?",q,("num_captures",cnt(q,c)))
ex("Quants quilos es van pescar la setmana passada?",q,("total_quilos",sm(q,"quilos",c)))
ex("Quantes peces van sortir la setmana passada?",q,("total_peces",sm(q,"peces",c)))
ex("Quantes captures tenim apuntades?",q,("num_captures",cnt(q)))
ex("Quants quilos de peix portem entre tots?",q,("total_quilos",sm(q,"quilos")))
ex("Quantes peces portem en total?",q,("total_peces",sm(q,"peces")))
top("Qui ha pescat la peça més grossa?",q,"pescador","pescador","string","quilos")
ex("Quina temperatura de l'aigua tenim de mitjana quan piquen?",q,("mitjana_temperatura",av(q,"temperatura_aigua")))
# ---- cangur
q="feines_cangur"
c=eq("familia","puig")
ex("Quantes vegades he fet de cangur als Puig?",q,("num_feines",cnt(q,c)))
ex("Quantes hores hi he dedicat, als Puig?",q,("total_hores",sm(q,"hores",c)))
ex("Quants diners he fet amb els Puig?",q,("total_euros",sm(q,"euros",c)))
ex("Quant em paguen de mitjana cada cop els Puig?",q,("mitjana_euros",av(q,"euros",c)))
ex("Quins dies he anat a casa dels Puig?",q,("dies",ls(q,"data",c)))
c="(.pagat | not)"
ex("Quantes feines em deuen encara?",q,("num_feines",cnt(q,c)))
ex("Quants euros em deuen?",q,("total_euros",sm(q,"euros",c)))
ex("Quantes hores tinc sense cobrar?",q,("total_hores",sm(q,"hores",c)))
ex("Quines famílies no m'han pagat?",q,("families",ls(q,"familia",c)))
c=eq("familia","vila")
ex("Quants cops he cuidat els fills dels Vila?",q,("num_feines",cnt(q,c)))
ex("Quantes hores he estat amb els Vila?",q,("total_hores",sm(q,"hores",c)))
ex("Quants euros he guanyat amb els Vila?",q,("total_euros",sm(q,"euros",c)))
ex("Quantes hores faig de mitjana a casa dels Vila?",q,("mitjana_hores",av(q,"hores",c)))
top("Quin dia em van pagar més els Vila?",q,"data","data","date","euros",c)
c=rng("2027-06-21","2027-06-27")
ex("Quantes feines vaig fer la setmana passada?",q,("num_feines",cnt(q,c)))
ex("Quantes hores vaig treballar la setmana passada?",q,("total_hores",sm(q,"hores",c)))
ex("Quants diners vaig guanyar la setmana passada?",q,("total_euros",sm(q,"euros",c)))
ex("La setmana passada vaig anar a casa dels Serra?",q,("n_hi_ha",yn(q,c+" and "+eq("familia","serra"))))
ex("Quantes feines de cangur porto?",q,("num_feines",cnt(q)))
ex("Quantes hores he fet de cangur en total?",q,("total_hores",sm(q,"hores")))
ex("Quant he guanyat fins ara?",q,("total_euros",sm(q,"euros")))
ex("quant em paguen de mitjana per feina",q,("mitjana_euros",av(q,"euros")))
ex("Quina edat tenen els nens de mitjana?",q,("mitjana_edat",av(q,"edat_infant")))
top("Quina família m'ha pagat més en una sola feina?",q,"familia","familia","string","euros")
c=eq("familia","serra")
ex("Quantes vegades he anat als Serra?",q,("num_feines",cnt(q,c)))
ex("Quantes hores he fet als Serra?",q,("total_hores",sm(q,"hores",c)))
ex("Quant he cobrat dels Serra?",q,("total_euros",sm(q,"euros",c)))
# ---- unanswerable
for t in ["Quin temps farà demà?","Quants quilòmetres hem fet amb el cotxe fins al càmping?","Quants ous trencats hi ha hagut?","Quin és el nivell d'idioma de cada assistent?","Quants euros ha costat la neteja del pis després de cada reserva?","Quina és la tècnica d'esquer que fem servir més?","Quantes hores he dedicat als deures aquesta setmana?","Quina és la recepta de la truita a la planxa?"]:
    none(t)

def schema(props):
    p={}
    for k,t in props.items():
        if t=="date": p[k]={"type":"string","description":"AAAA-MM-DD"}
        elif t=="array": p[k]={"type":"array","items":{"type":"string"}}
        else: p[k]={"type":t}
    return {"type":"object","properties":p,"required":list(props)}
tools=[
("Excursió de càmping",[("despeses_campament","Retorna les despeses compartides del càmping amb qui les ha pagat, el concepte, la data, l'import en euros, entre quantes persones es reparteixen i si ja s'han liquidat.",camp)]),
("Galliner",[("ous_galliner","Retorna les recollides diàries del galliner amb qui s'ha encarregat, el torn, la data, els ous recollits, els quilos de pinso donats i si plovia.",ous)]),
("Intercanvi d'idiomes",[("trobades","Retorna les trobades del grup amb l'idioma, el lloc, la data, els assistents, la durada en minuts i si hi va haver berenar.",tro)]),
("Pis de vacances",[("reserves","Retorna les reserves del pis amb el nom del hoste, la data d'entrada, les nits, el nombre de persones, l'import en euros i si estan confirmades.",res)]),
("Club de pesca",[("captures","Retorna les captures del club amb el pescador, l'espècie, la data, els quilos, el nombre de peces i la temperatura de l'aigua.",cap)]),
("Cangur",[("feines_cangur","Retorna les feines de cangur amb la família, la data, les hores, els euros cobrats, l'edat de l'infant i si ja s'ha pagat.",can)]),
]
out={"tools":[{"name":n,"queries":[{"name":a,"description":b,"records":r} for a,b,r in qs]} for n,qs in tools],
"examples":[{"question":e["question"],"schema":schema(e["props"]),"queries":e["queries"],"filter":e["filter"]} for e in EX]}
json.dump(out,open(D,"w"),ensure_ascii=False,indent=1)
print(len(EX))
