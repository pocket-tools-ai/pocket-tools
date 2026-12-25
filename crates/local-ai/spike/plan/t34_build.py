import json,subprocess,sys,re
DATE="2027-02-17"
Q={}
def q(name,desc,recs): return {"name":name,"description":desc,"records":recs}
def R(keys,rows): return [dict(zip(keys,r)) for r in rows]

tools=[]
# 1 deures
dm=R("assignatura tasca per_al minuts".split(),[
("Matemàtiques","Fitxa de fraccions","2027-02-18",30),
("Català","Redacció sobre la Festa Major","2027-02-22",45),
("Anglès","Learn the irregular verbs","2027-02-19",20),
("Ciències","Treball dels planetes","2027-03-05",90),
("Matemàtiques","Problemes de geometria","2027-02-15",40),
("Història","Resum de la Guerra de Successió","2027-02-26",60),
("Català","Dictat de la lletra b","2027-02-17",15),
("Música","Aprendre el Cant dels ocells","2027-03-02",25)])
de=R("alumne assignatura data_entrega nota".split(),[
("Èlia","Matemàtiques","2027-02-10",8),("Àngel","Català","2027-02-12",6),("Núria","Anglès","2027-02-16",9),
("Òscar","Matemàtiques","2027-02-15",5),("Èlia","Ciències","2027-02-05",10),("Úrsula","Història","2027-02-17",7),
("Àngel","Matemàtiques","2027-02-13",7),("Núria","Català","2027-02-09",9),("Òscar","Anglès","2027-02-17",6)])
tools.append({"name":"Deures de classe","queries":[
q("deures_manats","Torna els deures que el professorat ha manat i encara s'han de fer: assignatura, tasca, per_al (dia en què cal tenir-los) i minuts que porten.",dm),
q("deures_entregats","Torna els deures que els alumnes ja han entregat: alumne, assignatura, data_entrega i la nota que han tret.",de)]})
# 2 biblioteca
po=R("titol soci data_sortida data_limit".split(),[
("La plaça del Diamant","Íngrid","2027-02-03","2027-02-24"),("Solitud","Èric","2027-01-28","2027-02-18"),
("Tirant lo Blanc","Joan","2027-02-10","2027-03-03"),("El Petit Príncep","Mercè","2027-02-15","2027-03-08"),
("Mil sols","Núria","2027-01-20","2027-02-10"),("Pedra de tartera","Íngrid","2027-02-12","2027-03-05"),
("Les veus del Pamano","Joan","2027-02-01","2027-02-22"),("Curial e Güelfa","Èric","2027-02-16","2027-03-09")])
pt=R("titol soci data_tornada estat multa".split(),[
("Camí de sirga","Mercè","2027-02-16","bo",0),("Vida privada","Núria","2027-02-13","bo",1.5),
("L'illa del tresor","Joan","2027-02-05","pàgines soltes",1),("Mirall trencat","Íngrid","2027-01-30","bo",0),
("El corsari","Èric","2027-02-10","malmès",3),("La Mort i la Primavera","Mercè","2027-02-17","bo",0),
("Atles dels Pirineus","Núria","2027-02-08","bo",2),("Tots els cavalls","Joan","2027-02-12","bo",0.5)])
tools.append({"name":"Biblioteca del barri","queries":[
q("prestecs_oberts","Torna els llibres que els socis tenen ara fora de la biblioteca: títol, soci, data en què se'ls van endur i data límit per portar-los.",po),
q("prestecs_tornats","Torna els llibres que els socis ja han retornat: títol, soci, data de tornada, estat en què van arribar i la multa en euros.",pt)]})
# 3 esports
pp=R("rival data hora lloc a_casa".split(),[
("CE Sants","2027-02-20","10:00","Camp Municipal",True),("Atlètic Gràcia","2027-02-27","12:00","Pista de Gràcia",False),
("UE Horta","2027-02-18","19:30","Poliesportiu",True),("FC Sarrià","2027-03-06","16:00","Camp de Sarrià",False),
("Joventut Poble Sec","2027-02-21","11:15","Camp Municipal",True),("CF Besòs","2027-03-13","17:00","Camp del Besòs",False),
("Esplugues FC","2027-02-24","20:00","Poliesportiu",True),("Hèrcules BCN","2027-03-20","10:30","Camp Municipal",True)])
pj=R("rival data gols_nostres gols_rival golejador".split(),[
("CF Pedralbes","2027-02-14",3,1,"Òscar"),("Montjuïc FC","2027-02-07",0,2,"cap"),("UE Horta","2027-01-24",2,2,"Àlex"),
("Atlètic Gràcia","2027-01-31",1,0,"Òscar"),("CF Besòs","2027-02-13",4,0,"Pau"),("FC Sarrià","2027-02-16",2,3,"Pau"),
("Esplugues FC","2027-01-17",5,1,"Àlex"),("Joventut Poble Sec","2027-02-03",1,1,"Òscar"),("Hèrcules BCN","2027-01-10",0,1,"cap")])
tools.append({"name":"Equip de futbol","queries":[
q("partits_programats","Torna els partits que encara s'han de jugar: rival, data, hora, lloc i si es juga a casa.",pp),
q("partits_jugats","Torna els partits que ja s'han jugat: rival, data, gols nostres, gols del rival i qui va marcar més.",pj)]})
# 4 quotes
qp=R("soci concepte euros data_limit".split(),[
("Jordi","quota anual",60,"2027-02-28"),("Úrsula","quota anual",60,"2027-02-28"),("Marc","samarreta",18,"2027-02-20"),
("Anna","excursió a Montserrat",25,"2027-02-24"),("Òscar","quota anual",60,"2027-02-10"),
("Jordi","excursió a Montserrat",25,"2027-02-24"),("Mireia","samarreta",18,"2027-03-05"),("Marc","quota anual",60,"2027-02-28")])
qg=R("soci concepte euros data_pagament forma".split(),[
("Anna","quota anual",60,"2027-02-02","bizum"),("Mireia","quota anual",60,"2027-01-25","transferència"),
("Òscar","samarreta",18,"2027-02-16","efectiu"),("Úrsula","samarreta",18,"2027-02-13","bizum"),
("Jordi","samarreta",18,"2027-02-17","bizum"),("Anna","samarreta",18,"2027-02-02","bizum"),
("Mireia","excursió a Montserrat",25,"2027-02-15","efectiu"),("Marc","sopar de Carnaval",20,"2027-02-09","transferència"),
("Òscar","sopar de Carnaval",20,"2027-02-09","efectiu")])
tools.append({"name":"Quotes del club","queries":[
q("quotes_pendents","Torna les quotes que els socis encara deuen: soci, concepte, euros i data límit per pagar.",qp),
q("quotes_pagades","Torna les quotes que els socis ja han pagat: soci, concepte, euros, data de pagament i forma de pagament.",qg)]})
# 5 cotxe
of=R("conductor desti data hora places_lliures euros".split(),[
("Núria","Girona","2027-02-19","07:30",3,5),("Jaume","Vic","2027-02-18","18:00",2,3),("Íngrid","Manresa","2027-02-20","09:00",0,4),
("Jaume","Girona","2027-02-22","07:45",3,5),("Pere","Tarragona","2027-02-24","08:15",1,6),("Núria","Sabadell","2027-02-17","17:30",2,2),
("Èric","Vic","2027-03-01","19:00",3,3),("Pere","Lleida","2027-02-28","06:50",2,9)])
re_=R("passatger conductor desti data pagat".split(),[
("Marta","Núria","Girona","2027-02-12",True),("Albert","Jaume","Vic","2027-02-16",True),("Àgata","Íngrid","Manresa","2027-02-20",False),
("Marta","Jaume","Vic","2027-02-18",False),("Pol","Núria","Sabadell","2027-02-17",False),("Albert","Pere","Tarragona","2027-02-10",True),
("Pol","Jaume","Girona","2027-02-22",False),("Àgata","Pere","Lleida","2027-02-28",False),("Berta","Èric","Vic","2027-03-01",False)])
tools.append({"name":"Cotxe compartit","queries":[
q("ofertes","Torna els viatges que els conductors ofereixen: conductor, destí, data, hora de sortida, places lliures i euros que costa.",of),
q("reserves","Torna les places que els passatgers han reservat: passatger, conductor, destí, data i si ja han pagat.",re_)]})
# 6 festa
co=R("nom grup data_invitacio nens".split(),[
("Àngel","família","2027-01-20",0),("Íngrid","amics","2027-01-20",2),("Núria","feina","2027-01-25",0),("Marc","amics","2027-02-01",1),
("Mercè","família","2027-02-01",3),("Òscar","amics","2027-02-05",0),("Pau","feina","2027-02-08",0),("Rosa","família","2027-02-08",1),("Èlia","amics","2027-02-10",0)])
cf=R("nom data_resposta persones intolerancia".split(),[
("Àngel","2027-01-22",4,"cap"),("Íngrid","2027-01-30",2,"gluten"),("Marc","2027-02-03",3,"lactosa"),("Mercè","2027-02-04",5,"cap"),
("Òscar","2027-02-16",1,"cap"),("Rosa","2027-02-17",2,"fruits secs"),("Èlia","2027-02-12",2,"gluten")])
tools.append({"name":"Festa d'aniversari","queries":[
q("convidats","Torna les persones a qui s'ha enviat la invitació: nom, grup, data d'invitació i nombre de nens que porten.",co),
q("confirmats","Torna les persones que han respost que vindran: nom, data de resposta, quantes persones venen i la intolerància alimentària.",cf)]})

AL={"@dm":".deures_manats","@de":".deures_entregats","@po":".prestecs_oberts","@pt":".prestecs_tornats",
"@pp":".partits_programats","@pj":".partits_jugats","@qp":".quotes_pendents","@qg":".quotes_pagades",
"@of":".ofertes","@re":".reserves","@co":".convidats","@cf":".confirmats"}
ex=[]
def E(question,sch,filt):
    ex.append((question,sch,filt))
def lc(f): return "(.%s | ascii_downcase) == \"%s\""%(f[0],f[1])
exec(open("t34_q.py").read())
# build
TY={"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},"a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
LOW=dict(zip("ÀÈÉÍÒÓÚÏÜÇ","àèéíòóúïüç"))
alld={}
for t in tools:
    for qq in t["queries"]: alld[qq["name"]]=qq["records"]
def low(o):
    if isinstance(o,str): return "".join(LOW.get(c,c) for c in o)
    if isinstance(o,list): return [low(x) for x in o]
    if isinstance(o,dict): return {k:low(v) for k,v in o.items()}
    return o
out=[];dropped=0
for question,sch,filt in ex:
    props={};req=[]
    for p in sch.split(","):
        k,t=p.split(":");props[k]=TY[t];req.append(k)
    schema={"type":"object","properties":props,"required":req}
    if filt is None:
        out.append({"question":question,"schema":schema,"queries":[],"filter":None});print("NULL",question);continue
    f=filt
    for a,b in AL.items(): f=f.replace(a,b)
    qs=[b[1:] for b in AL.values() if b in f]
    qs=[n for n in alld if "."+n in f and re.search(r"\."+n+r"\b",f)]
    inp=low({n:alld[n] for n in qs})
    r=subprocess.run(["jq","-c",f],input=json.dumps(inp),capture_output=True,text=True)
    ok=r.returncode==0 and r.stdout.strip()!=""
    if ok:
        try:
            o=json.loads(r.stdout)
            ok=isinstance(o,dict) and set(o)==set(props) and all(v is not None for v in o.values()) and r.stdout.count("\n")==1
        except Exception: ok=False
    print(("OK  " if ok else "BAD "),question,"=>",r.stdout.strip(),r.stderr.strip()[:100])
    if ok: out.append({"question":question,"schema":schema,"queries":qs,"filter":f})
    else: dropped+=1
json.dump({"date":DATE,"tools":tools,"examples":out},open("t34.json","w"),ensure_ascii=False,indent=1)
print("done",len(out),"dropped",dropped)
