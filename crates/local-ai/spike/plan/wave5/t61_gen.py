import json, subprocess, sys
OUT="/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/t61.json"
def R(keys, rows): return [dict(zip(keys,r)) for r in rows]
Q={}
Q["sortides_grup"]=("Sortides del grup excursionista, amb el guia, la ruta, la data, els quilòmetres, el desnivell pujat en metres i si la ruta és circular.",
 R(["guia","ruta","data","km","desnivell","circular"],[
 ["Marta","Puig de la Creu","2026-09-08",12.5,480,True],["Jordi","Cim del Pedraforca","2026-09-12",14,1100,False],
 ["Marta","Camí de Ronda","2026-09-15",9,150,False],["Pau","Montseny pel Matagalls","2026-09-19",18,1250,False],
 ["Jordi","Estany de Banyoles","2026-09-22",7.5,60,True],["Pau","Sant Llorenç del Munt","2026-09-26",11,620,True],
 ["Marta","Cadí","2026-09-29",16,900,False],["Jordi","Collsacabra","2026-10-03",13,540,True],
 ["Marta","Ruta dels Ermitans","2026-10-05",10,300,True],["Pau","Volcans de la Garrotxa","2026-10-04",15,380,False]]))
Q["temps_pantalla"]=("Registre del temps de pantalla dels fills, amb el nen, el dispositiu, la data, els minuts, el nivell de cansament d'1 a 5 i si havia fet els deures.",
 R(["nen","dispositiu","data","minuts","cansament","deures_fets"],[
 ["Laia","tauleta","2026-09-14",90,2,True],["Pol","consola","2026-09-14",120,4,False],["Aina","tauleta","2026-09-20",45,1,True],
 ["Laia","mobil","2026-09-27",60,3,True],["Pol","tele","2026-10-01",75,3,True],["Pol","consola","2026-10-03",150,5,False],
 ["Laia","tauleta","2026-10-04",100,3,False],["Aina","tele","2026-10-05",50,2,True],["Pol","tauleta","2026-10-05",30,2,True],
 ["Laia","mobil","2026-10-06",40,1,True]]))
Q["caixa_parada"]=("Vendes diàries de la parada del mercat, amb el venedor, el producte estrella, la data, els euros ingressats, els clients atesos i si va ploure.",
 R(["venedor","producte_estrella","data","euros","clients","plou"],[
 ["Carme","formatge","2026-09-12",310.5,42,False],["Ramon","olives","2026-09-13",185,30,False],["Carme","mel","2026-09-19",240,35,True],
 ["Ramon","formatge","2026-09-20",150,22,True],["Carme","mel","2026-09-26",275.5,38,False],["Carme","formatge","2026-09-27",330,45,False],
 ["Ramon","olives","2026-10-03",205,33,False],["Carme","olives","2026-10-04",190,28,True],["Ramon","mel","2026-10-05",120,18,True],
 ["Carme","formatge","2026-10-06",260,36,False]]))
Q["hores_clients"]=("Hores treballades per una freelance, amb el client, el projecte, la data, les hores dedicades, la tarifa per hora en euros i si ja s'ha facturat.",
 R(["client","projecte","data","hores","tarifa_hora","facturat"],[
 ["Bodega Rovira","web","2026-09-09",3.5,40,True],["Estudi Vidal","logotip","2026-09-11",5,35,True],["Bodega Rovira","etiquetes","2026-09-16",2,40,True],
 ["Cafeteria Sol","carta","2026-09-18",4,30,True],["Estudi Vidal","catalog","2026-09-24",6.5,35,False],["Bodega Rovira","web","2026-09-30",4,40,False],
 ["Cafeteria Sol","cartells","2026-10-01",2.5,30,False],["Estudi Vidal","catalog","2026-10-02",7,35,False],["Bodega Rovira","web","2026-10-05",3,40,False],
 ["Cafeteria Sol","carta","2026-10-06",1.5,30,False]]))
Q["collita_oliva"]=("Jornades de collita d'oliva, amb el responsable, la parcel·la, la data, els quilos d'olives collits, els sacs omplerts i els ajudants que van venir.",
 R(["responsable","parcela","data","quilos","sacs","ajudants"],[
 ["Teresa","Les Costes","2026-09-20",220,9,3],["Joan","El Pla","2026-09-21",310,12,4],["Teresa","El Pla","2026-09-27",180,7,2],
 ["Joan","Les Costes","2026-09-28",260,10,3],["Teresa","La Vinya","2026-10-01",340,14,5],["Joan","La Vinya","2026-10-02",150,6,2],
 ["Teresa","Les Costes","2026-10-03",275,11,4],["Joan","El Pla","2026-10-04",205,8,3],["Teresa","La Vinya","2026-10-05",390,16,6],
 ["Joan","Les Costes","2026-10-06",120,5,2]]))
Q["venda_entrades"]=("Compres d'entrades als actes de l'associació de pares, amb el comprador, l'acte, la data de compra, les entrades comprades, els euros pagats i si ja ha pagat.",
 R(["comprador","acte","data","entrades","euros","pagat"],[
 ["Anna","castanyada","2026-09-15",4,40,True],["Berta","xocolatada","2026-09-17",2,10,True],["Carles","castanyada","2026-09-22",6,60,True],
 ["Anna","teatre","2026-09-25",3,36,True],["David","castanyada","2026-09-29",2,20,False],["Berta","teatre","2026-10-01",5,60,True],
 ["Carles","xocolatada","2026-10-02",4,20,False],["Anna","castanyada","2026-10-04",3,30,True],["David","teatre","2026-10-05",2,24,False],
 ["Berta","castanyada","2026-10-06",5,50,True]]))
TOOLS=[("Sortides excursionistes",["sortides_grup"]),("Temps de pantalla",["temps_pantalla"]),("Caixa de la parada",["caixa_parada"]),
 ("Hores per client",["hores_clients"]),("Collita d'oliva",["collita_oliva"]),("Entrades de l'associació",["venda_entrades"])]

def eq(f,t): return f'(.{f} | ascii_downcase) == "{t}"'
def has(f,t): return f'(.{f} | ascii_downcase | contains("{t}"))'
def dr(a,b): return f'.data >= "{a}" and .data <= "{b}"'
def J(*c): return " and ".join(c)
def sel(q,c,f=None):
    s=f".{q}[]"+(f" | select({c})" if c else "")
    return s+(f" | .{f}" if f else "")
def cnt(k,q,c=None): return (k,"integer",f"(.{q} | length)" if not c else f"([{sel(q,c)}] | length)")
def sm(k,q,f,c=None): return (k,"number",f"(([{sel(q,c,f)}] | add) // 0)")
def av(k,q,f,c=None): return (k,"number",f"([{sel(q,c,f)}] | add / length)")
def ls(k,q,f,c=None): return (k,"array",f"[{sel(q,c,f)}]")
def yn(k,q,c): return (k,"boolean",f"(([{sel(q,c)}] | length) > 0)")
def bst(k,q,f,g,c=None,mx=True,t="string",date=False):
    src=f"[{sel(q,c)}]" if c else f".{q}"
    return (k,t+("D" if date else ""),f"{src} | {'max_by' if mx else 'min_by'}(.{g}) | {{{k}: .{f}}}",True)
EX=[]
def ex(sid,question,q,*parts):
    props={};req=[]
    for p in parts:
        k,t=p[0],p[1]; d=t.endswith("D"); t=t.rstrip("D")
        props[k]={"type":"array","items":{"type":"string"}} if t=="array" else {"type":t}
        if d: props[k]["description"]="AAAA-MM-DD"
        req.append(k)
    flt=parts[0][2] if len(parts)==1 and len(parts[0])==4 else "{"+", ".join(f"{p[0]}: {p[2]}" for p in parts)+"}"
    EX.append(dict(sid=(q,sid),question=question,schema={"type":"object","properties":props,"required":req},queries=[q],filter=flt,kind=parts[0][1]))

q="sortides_grup"
ex("all","Quantes sortides hem fet fins ara?",q,cnt("sortides",q))
ex("all","Quants quilòmetres portem caminats entre totes?",q,sm("quilometres",q,"km"))
ex("all","Quants metres de pujada hem acumulat en total?",q,sm("metres_pujats",q,"desnivell"))
ex("all","De mitjana, quants km fem a cada sortida?",q,av("quilometres_mitjans",q,"km"))
ex("all","quina va ser la ruta mes llarga?",q,bst("ruta",q,"ruta","km"))
ex("marta","Quantes sortides ha guiat la Marta?",q,cnt("sortides",q,eq("guia","marta")))
ex("marta","Quants quilòmetres ha guiat la Marta?",q,sm("quilometres",q,"km",eq("guia","marta")))
ex("marta","I quants metres de desnivell hem fet amb la Marta de guia?",q,sm("metres_pujats",q,"desnivell",eq("guia","marta")))
ex("marta","Quines rutes ha portat la Marta?",q,ls("rutes",q,"ruta",eq("guia","marta")))
ex("marta","La Marta ha guiat alguna sortida de més de 15 km?",q,yn("hi_ha",q,J(eq("guia","marta"),".km > 15")))
ex("circ","Quantes sortides han estat circulars?",q,cnt("sortides",q,".circular"))
ex("circ","Quants km hem caminat en les que tornen al punt de sortida?",q,sm("quilometres",q,"km",".circular"))
ex("circ","Quin desnivell fem de mitjana quan la ruta és circular?",q,av("desnivell_mitja",q,"desnivell",".circular"))
ex("circ","Digue'm quines rutes no són circulars",q,ls("rutes",q,"ruta","(.circular | not)"))
ex("set","Quantes sortides vam fer al setembre?",q,cnt("sortides",q,dr("2026-09-01","2026-09-30")))
ex("set","Quants quilòmetres vam fer el setembre?",q,sm("quilometres",q,"km",dr("2026-09-01","2026-09-30")))
ex("set","Quin dia del setembre vam pujar més desnivell?",q,bst("data",q,"data","desnivell",dr("2026-09-01","2026-09-30"),t="string",date=True))
ex("lw","Quantes sortides vam fer la setmana passada?",q,cnt("sortides",q,dr("2026-09-28","2026-10-04")))
ex("lw","Quants km vam caminar la setmana passada?",q,sm("quilometres",q,"km",dr("2026-09-28","2026-10-04")))
ex("lw","Quants metres vam pujar la setmana passada en total?",q,sm("metres_pujats",q,"desnivell",dr("2026-09-28","2026-10-04")))
ex("pau","Quantes vegades ha guiat en Pau?",q,cnt("sortides",q,eq("guia","pau")))
ex("pau","Quants quilòmetres ha acumulat en Pau guiant?",q,sm("quilometres",q,"km",eq("guia","pau")))
ex("pau","Normalment quants metres de desnivell fa en Pau per sortida?",q,av("desnivell_mitja",q,"desnivell",eq("guia","pau")))
ex("pau","Quants quilòmetres han fet en Pau i la Marta?",q,sm("quilometres",q,"km",f'({eq("guia","pau")} or {eq("guia","marta")})'))

q="temps_pantalla"
ex("pol","Quantes vegades ha tocat pantalla en Pol?",q,cnt("vegades",q,eq("nen","pol")))
ex("pol","Quants minuts de pantalla ha fet en Pol?",q,sm("minuts",q,"minuts",eq("nen","pol")))
ex("pol","Quanta estona de pantalla fa en Pol de mitjana cada cop?",q,av("minuts_mitjans",q,"minuts",eq("nen","pol")))
ex("pol","Amb quins aparells ha jugat en Pol?",q,ls("dispositius",q,"dispositiu",eq("nen","pol")))
ex("pol","Quin dia va estar més estona en Pol?",q,bst("data",q,"data","minuts",eq("nen","pol"),t="string",date=True))
ex("pol","En Pol ha acabat alguna vegada amb cansament de 5?",q,yn("hi_ha",q,J(eq("nen","pol"),".cansament == 5")))
ex("laia","Quants cops ha fet pantalla la Laia?",q,cnt("vegades",q,eq("nen","laia")))
ex("laia","Quants minuts ha passat la Laia davant d'una pantalla?",q,sm("minuts",q,"minuts",eq("nen","laia")))
ex("laia","El cansament de la Laia, quin és de mitjana?",q,av("cansament_mitja",q,"cansament",eq("nen","laia")))
ex("dn","Quantes vegades han fet pantalla sense haver fet els deures?",q,cnt("vegades",q,"(.deures_fets | not)"))
ex("dn","Quants minuts de pantalla han fet sense haver acabat els deures?",q,sm("minuts",q,"minuts","(.deures_fets | not)"))
ex("dn","Quins nens han fet pantalla sense deures?",q,ls("nens",q,"nen","(.deures_fets | not)"))
ex("wk","Quantes vegades han fet pantalla aquesta setmana?",q,cnt("vegades",q,dr("2026-10-05","2026-10-11")))
ex("wk","Quants minuts de pantalla porten aquesta setmana?",q,sm("minuts",q,"minuts",dr("2026-10-05","2026-10-11")))
ex("wk","Aquesta setmana, quin cansament han tingut de mitjana?",q,av("cansament_mitja",q,"cansament",dr("2026-10-05","2026-10-11")))
ex("tau","Quants cops han fet servir la tauleta?",q,cnt("vegades",q,eq("dispositiu","tauleta")))
ex("tau","Quants minuts de tauleta hi ha hagut en total?",q,sm("minuts",q,"minuts",eq("dispositiu","tauleta")))
ex("tau","Quin nen va fer servir més estona la tauleta?",q,bst("nen",q,"nen","minuts",eq("dispositiu","tauleta")))
ex("all","Quantes anotacions de pantalla tenim?",q,cnt("anotacions",q))
ex("all","Quants minuts de pantalla hi ha en total?",q,sm("minuts",q,"minuts"))
ex("all","De mitjana quants minuts dura cada sessió de pantalla?",q,av("minuts_mitjans",q,"minuts"))

q="caixa_parada"
ex("car","Quantes jornades ha fet la Carme?",q,cnt("jornades",q,eq("venedor","carme")))
ex("car","Quants diners ha fet la Carme a la parada?",q,sm("euros",q,"euros",eq("venedor","carme")))
ex("car","Quanta gent ha atès la Carme?",q,sm("clients",q,"clients",eq("venedor","carme")))
ex("car","I per terme mitjà, quant fa la Carme cada dia?",q,av("euros_mitjans",q,"euros",eq("venedor","carme")))
ex("car","Quin dia va fer més caixa la Carme?",q,bst("data",q,"data","euros",eq("venedor","carme"),t="string",date=True))
ex("pl","Quants dies ha plogut?",q,cnt("dies",q,".plou"))
ex("pl","Quants euros hem fet els dies de pluja?",q,sm("euros",q,"euros",".plou"))
ex("pl","Quants clients van venir quan plovia?",q,sm("clients",q,"clients",".plou"))
ex("pl","Qui ha estat a la parada els dies de pluja?",q,ls("venedors",q,"venedor",".plou"))
ex("fo","Quantes vegades hem tingut el formatge de producte estrella?",q,cnt("dies",q,eq("producte_estrella","formatge")))
ex("fo","Quants euros hem ingressat els dies que el formatge ha estat l'estrella?",q,sm("euros",q,"euros",eq("producte_estrella","formatge")))
ex("fo","Quants clients hem tingut els dies de formatge?",q,sm("clients",q,"clients",eq("producte_estrella","formatge")))
ex("lw","Quants dies vam obrir la setmana passada?",q,cnt("dies",q,dr("2026-09-28","2026-10-04")))
ex("lw","Quant vam facturar la setmana passada a la parada?",q,sm("euros",q,"euros",dr("2026-09-28","2026-10-04")))
ex("lw","Quants clients vam tenir la setmana passada?",q,sm("clients",q,"clients",dr("2026-09-28","2026-10-04")))
ex("all","Quantes jornades de mercat hem registrat?",q,cnt("jornades",q))
ex("all","Quants diners hem fet en total?",q,sm("euros",q,"euros"))
ex("all","Quin ha estat el millor dia en caixa?",q,bst("data",q,"data","euros",t="string",date=True))
ex("all","Quants clients atenem de mitjana cada dia?",q,av("clients_mitjans",q,"clients"))
ex("ra","Ha fet algun dia més de 300 euros en Ramon?",q,yn("hi_ha",q,J(eq("venedor","ramon"),".euros > 300")))
ex("ra","Quants dies ha anat en Ramon a la parada?",q,cnt("dies",q,eq("venedor","ramon")))
ex("ra","Quants euros ha tret en Ramon?",q,sm("euros",q,"euros",eq("venedor","ramon")))

q="hores_clients"
ex("bo","Quantes feines he fet per la Bodega Rovira?",q,cnt("feines",q,eq("client","bodega rovira")))
ex("bo","Quantes hores he dedicat a la Bodega Rovira?",q,sm("hores",q,"hores",eq("client","bodega rovira")))
ex("bo","Quina tarifa vaig aplicar la darrera vegada a la Bodega Rovira?",q,bst("tarifa_hora",q,"tarifa_hora","data",eq("client","bodega rovira"),t="number"))
ex("bo","Quins projectes he fet per la Bodega Rovira?",q,ls("projectes",q,"projecte",eq("client","bodega rovira")))
ex("fa","Quantes feines tinc pendents de facturar?",q,cnt("feines",q,"(.facturat | not)"))
ex("fa","Quantes hores he treballat que encara no he facturat?",q,sm("hores",q,"hores","(.facturat | not)"))
ex("fa","Quins clients tinc sense facturar?",q,ls("clients",q,"client","(.facturat | not)"))
ex("fa","Tinc alguna cosa sense facturar de la Cafeteria Sol?",q,yn("hi_ha",q,J(eq("client","cafeteria sol"),"(.facturat | not)")))
ex("ev","Quantes sessions de feina vaig fer amb l'Estudi Vidal?",q,cnt("sessions",q,eq("client","estudi vidal")))
ex("ev","Quantes hores he posat a l'Estudi Vidal?",q,sm("hores",q,"hores",eq("client","estudi vidal")))
ex("ev","Quantes hores per sessió dedico a l'Estudi Vidal, de mitjana?",q,av("hores_mitjanes",q,"hores",eq("client","estudi vidal")))
ex("oc","Quants cops he treballat aquest mes?",q,cnt("vegades",q,dr("2026-10-01","2026-10-31")))
ex("oc","Quantes hores porto aquest mes?",q,sm("hores",q,"hores",dr("2026-10-01","2026-10-31")))
ex("oc","Quina és la feina més llarga d'aquest mes?",q,bst("projecte",q,"projecte","hores",dr("2026-10-01","2026-10-31")))
ex("all","Quantes anotacions d'hores hi ha?",q,cnt("anotacions",q))
ex("all","Quantes hores he treballat en total?",q,sm("hores",q,"hores"))
ex("all","Quantes hores dedico de mitjana a cada feina?",q,av("hores_mitjanes",q,"hores"))
ex("all","Per quin client vaig treballar per última vegada?",q,bst("client",q,"client","data"))
ex("ay","Quantes feines vaig fer ahir?",q,cnt("feines",q,'.data == "2026-10-05"'))
ex("ay","Quantes hores vaig treballar ahir?",q,sm("hores",q,"hores",'.data == "2026-10-05"'))
ex("ca","Quantes vegades he treballat per la Cafeteria Sol?",q,cnt("vegades",q,eq("client","cafeteria sol")))
ex("ca","Quantes hores li he fet a la Cafeteria Sol?",q,sm("hores",q,"hores",eq("client","cafeteria sol")))

q="collita_oliva"
ex("te","Quantes jornades de collita ha dirigit la Teresa?",q,cnt("jornades",q,eq("responsable","teresa")))
ex("te","Quants quilos d'olives ha collit la Teresa?",q,sm("quilos",q,"quilos",eq("responsable","teresa")))
ex("te","Quants sacs ha omplert la Teresa?",q,sm("sacs",q,"sacs",eq("responsable","teresa")))
ex("te","Quants ajudants du la Teresa de mitjana?",q,av("ajudants_mitjans",q,"ajudants",eq("responsable","teresa")))
ex("vi","Quantes vegades hem collit a la Vinya?",q,cnt("vegades",q,eq("parcela","la vinya")))
ex("vi","Quants quilos hem tret de la Vinya?",q,sm("quilos",q,"quilos",eq("parcela","la vinya")))
ex("vi","Quants sacs han sortit de la Vinya?",q,sm("sacs",q,"sacs",eq("parcela","la vinya")))
ex("vi","Quin responsable va collir més quilos a la Vinya?",q,bst("responsable",q,"responsable","quilos",eq("parcela","la vinya")))
ex("wk","Quants dies hem collit aquesta setmana?",q,cnt("dies",q,dr("2026-10-05","2026-10-11")))
ex("wk","Quants quilos hem collit aquesta setmana?",q,sm("quilos",q,"quilos",dr("2026-10-05","2026-10-11")))
ex("wk","Quants sacs hem omplert aquesta setmana?",q,sm("sacs",q,"sacs",dr("2026-10-05","2026-10-11")))
ex("lw","Quantes jornades vam collir la setmana passada?",q,cnt("jornades",q,dr("2026-09-28","2026-10-04")))
ex("lw","Quants quilos van sortir la setmana passada?",q,sm("quilos",q,"quilos",dr("2026-09-28","2026-10-04")))
ex("lw","Quanta gent va ajudar de mitjana la setmana passada?",q,av("ajudants_mitjans",q,"ajudants",dr("2026-09-28","2026-10-04")))
ex("all","Quantes jornades de collita portem?",q,cnt("jornades",q))
ex("all","Quants quilos d'oliva portem collits en total?",q,sm("quilos",q,"quilos"))
ex("all","Quants sacs portem plens entre tots els dies?",q,sm("sacs",q,"sacs"))
ex("all","Quina parcel·la va donar més quilos en un sol dia?",q,bst("parcela",q,"parcela","quilos"))
ex("jo","Quants dies ha manat en Joan?",q,cnt("dies",q,eq("responsable","joan")))
ex("jo","Quants quilos ha collit en Joan?",q,sm("quilos",q,"quilos",eq("responsable","joan")))
ex("jo","En Joan ha tingut algun dia 6 ajudants?",q,yn("hi_ha",q,J(eq("responsable","joan"),".ajudants >= 6")))

q="venda_entrades"
ex("ca","Quantes compres s'han fet per a la castanyada?",q,cnt("compres",q,eq("acte","castanyada")))
ex("ca","Quantes entrades de la castanyada s'han venut?",q,sm("entrades",q,"entrades",eq("acte","castanyada")))
ex("ca","Quants diners hem recaptat amb la castanyada?",q,sm("euros",q,"euros",eq("acte","castanyada")))
ex("ca","Qui ha comprat per a la castanyada?",q,ls("compradors",q,"comprador",eq("acte","castanyada")))
ex("ca","Quantes entrades compra de mitjana cada persona a la castanyada?",q,av("entrades_mitjanes",q,"entrades",eq("acte","castanyada")))
ex("np","Quanta gent encara no ha pagat?",q,cnt("compres",q,"(.pagat | not)"))
ex("np","Quantes entrades hi ha sense pagar?",q,sm("entrades",q,"entrades","(.pagat | not)"))
ex("np","Quants euros ens deuen?",q,sm("euros",q,"euros","(.pagat | not)"))
ex("np","Qui ens deu diners?",q,ls("compradors",q,"comprador","(.pagat | not)"))
ex("an","Quantes vegades ha comprat l'Anna?",q,cnt("compres",q,eq("comprador","anna")))
ex("an","Quantes entrades ha agafat l'Anna?",q,sm("entrades",q,"entrades",eq("comprador","anna")))
ex("an","Quant ha pagat l'Anna en total?",q,sm("euros",q,"euros",eq("comprador","anna")))
ex("lw","Quantes compres hi va haver la setmana passada?",q,cnt("compres",q,dr("2026-09-28","2026-10-04")))
ex("lw","Quantes entrades vam vendre la setmana passada?",q,sm("entrades",q,"entrades",dr("2026-09-28","2026-10-04")))
ex("lw","Quants euros vam ingressar la setmana passada?",q,sm("euros",q,"euros",dr("2026-09-28","2026-10-04")))
ex("te","Quantes compres té el teatre?",q,cnt("compres",q,eq("acte","teatre")))
ex("te","Quantes entrades del teatre hi ha venudes?",q,sm("entrades",q,"entrades",eq("acte","teatre")))
ex("te","Quin és el comprador que més entrades ha agafat per al teatre?",q,bst("comprador",q,"comprador","entrades",eq("acte","teatre")))
ex("al","Quantes compres tenim apuntades?",q,cnt("compres",q))
ex("al","Quantes entrades hem venut en total?",q,sm("entrades",q,"entrades"))
ex("al","Quants euros hem recaptat entre tots els actes?",q,sm("euros",q,"euros"))
ex("al","Ha comprat alguna cosa en David aquest mes?",q,yn("hi_ha",q,J(eq("comprador","david"),dr("2026-10-01","2026-10-31"))))

NOQ=[("Quin temps farà dissabte a la muntanya?","string"),("Quant val el lloguer de la furgoneta?","number"),
("Quantes calories hem cremat a les sortides?","number"),("Quina recepta de croquetes em recomanes?","string"),
("Quant paguem de llum aquest mes?","number"),("Quants gols va marcar el Barça ahir?","integer"),
("Quina és la capital d'Austràlia?","string"),("Quants anys té la Laia?","integer")]
for i,(qq,t) in enumerate(NOQ):
    EX.append(dict(sid=None,question=qq,schema={"type":"object","properties":{"resposta":{"type":t}},"required":["resposta"]},queries=[],filter=None,kind="no"))

# verify
import collections
res=collections.defaultdict(dict)
bad=0
for e in EX:
    if e["filter"] is None: continue
    q=e["queries"][0]; inp=json.dumps({q:Q[q][1]})
    r=subprocess.run(["jq","-c",e["filter"]],input=inp,capture_output=True,text=True)
    if r.returncode or not r.stdout.strip() or r.stdout.strip()=="null":
        print("FAIL",e["question"],r.stderr);bad+=1;continue
    v=json.loads(r.stdout)
    for k in e["schema"]["required"]:
        t=e["schema"]["properties"][k]["type"]; x=v.get(k)
        ok={"integer":isinstance(x,int) and not isinstance(x,bool),"number":isinstance(x,(int,float)) and not isinstance(x,bool),
            "string":isinstance(x,str),"boolean":isinstance(x,bool),"array":isinstance(x,list)}[t]
        if not ok: print("TYPE",e["question"],v);bad+=1
    e["val"]=v
    res[e["sid"]][e["kind"]+e["question"]]=(e["kind"],list(v.values())[0])
for sid,d in res.items():
    c=[v for k,v in d.values() if k=="integer"]; s=[v for k,v in d.values() if k=="number"]
    if sid[1] in("all",) or True:
        if c and s and any(a==b for a in c for b in s): print("EQUAL",sid,c,s)
        if not c or not s: print("INCOMPLETE",sid)
print(len(EX),bad)
for e in EX: e.pop("val",None)
kc=collections.Counter(e["kind"] for e in EX);print(kc)
tools=[{"name":n,"queries":[{"name":qn,"description":Q[qn][0],"records":Q[qn][1]} for qn in qs]} for n,qs in TOOLS]
exs=[{"question":e["question"],"schema":e["schema"],"queries":e["queries"],"filter":e["filter"]} for e in EX]
json.dump({"tools":tools,"examples":exs},open(OUT,"w"),ensure_ascii=False,indent=1)
