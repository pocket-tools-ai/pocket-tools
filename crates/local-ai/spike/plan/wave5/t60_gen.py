import json, subprocess, sys
D="/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/"
def R(keys, rows): return [dict(zip(keys,r)) for r in rows]
Q={}
Q['viatges_cotxe']=R(["conductor","data","quilometres","benzina_euros","peatge_euros"],[
["Marta","2027-03-09",42,9.5,3.2],["Pau","2027-03-12",118,24.0,11.4],["Jordi","2027-03-18",65,13.8,0],
["Marta","2027-03-24",42,9.1,3.2],["Pau","2027-03-30",118,25.5,11.4],["Jordi","2027-04-02",65,14.2,0],
["Marta","2027-04-07",42,9.8,3.4],["Pau","2027-04-09",118,26.1,11.4],["Jordi","2027-04-13",65,14.5,0],["Marta","2027-04-14",42,10.0,3.4]])
Q['entrenaments_club']=R(["corredor","data","tipus","quilometres","minuts","pulsacions_mitjanes"],[
["Laia","2027-03-10","tirada llarga",14,85,152],["Oriol","2027-03-11","series",8,48,168],["Laia","2027-03-16","series",9,52,165],
["Nuria","2027-03-18","tirada llarga",16,101,148],["Oriol","2027-03-23","tirada llarga",18,112,150],["Nuria","2027-03-25","series",7,45,170],
["Laia","2027-03-31","rodatge",10,58,158],["Oriol","2027-04-06","rodatge",12,68,160],["Nuria","2027-04-08","rodatge",11,66,155],["Laia","2027-04-13","series",9,50,166]])
Q['lectures_comptadors']=R(["comptador","data","lectura","consum","revisat"],[
["llum","2027-03-08",5120,118,True],["aigua","2027-03-09",812,9,True],["llum","2027-03-15",5178,58,True],["aigua","2027-03-16",816,4,True],
["llum","2027-03-22",5236,116,True],["aigua","2027-03-23",820,8,True],["llum","2027-04-05",5351,115,True],["aigua","2027-04-06",830,10,True],
["llum","2027-04-13",5430,79,False],["aigua","2027-04-13",837,7,False]])
Q['factures_llar']=R(["proveidor","data","import_euros","dies_periode","pagada"],[
["Endesa","2027-03-08",64.30,30,True],["Endesa","2027-03-30",22.15,12,True],["Endesa","2027-04-08",71.85,31,False],
["Naturgy","2027-03-14",41.10,28,True],["Naturgy","2027-04-11",55.60,28,False],["Aigues","2027-03-12",38.20,61,True],
["Aigues","2027-04-12",31.75,59,True],["Movistar","2027-03-20",39.90,30,True],["Movistar","2027-04-20",39.90,30,False]])
Q['visites_piscina']=R(["persona","data","llargs","minuts","temperatura_aigua"],[
["Anna","2027-03-10",40,45,27],["Biel","2027-03-12",30,35,27],["Anna","2027-03-17",50,55,28],["Carla","2027-03-19",20,25,28],
["Biel","2027-03-24",36,40,27],["Anna","2027-03-31",44,50,28],["Carla","2027-04-02",24,30,28],["Biel","2027-04-07",32,38,29],
["Anna","2027-04-12",52,58,28],["Carla","2027-04-14",22,28,29]])
Q['abonaments_piscina']=R(["titular","data","preu_euros","entrades","descompte_percent","renovat"],[
["Anna","2027-03-08",85,30,10,True],["Biel","2027-03-09",60,20,0,False],["Carla","2027-03-15",120,50,15,True],["Dani","2027-03-20",60,20,5,False],
["Anna","2027-03-29",40,12,0,True],["Eva","2027-04-02",120,50,20,True],["Biel","2027-04-06",40,12,0,True],["Dani","2027-04-12",85,30,10,False]])
Q['vendes_fundraising']=R(["venedor","data","producte","unitats","preu_unitari","import_euros"],[
["Joan","2027-03-13","torro",6,4.5,27],["Mireia","2027-03-13","loteria",10,2,20],["Joan","2027-03-20","calendari",4,8,32],["Pau","2027-03-20","torro",8,4.5,36],
["Mireia","2027-03-27","calendari",5,8,40],["Pau","2027-03-27","loteria",12,2,24],["Joan","2027-04-03","loteria",15,2,30],["Mireia","2027-04-10","torro",7,4.5,31.5],
["Pau","2027-04-11","calendari",3,8,24],["Joan","2027-04-13","torro",9,4.5,40.5]])
Q['compres_super']=R(["comprador","data","botiga","import_euros","articles","dividit"],[
["Nil","2027-03-11","Mercadona",42.30,18,True],["Aina","2027-03-14","Lidl",28.75,12,True],["Marc","2027-03-18","Mercadona",51.10,22,True],
["Nil","2027-03-22","Aldi",19.60,9,True],["Aina","2027-03-27","Mercadona",37.45,16,True],["Marc","2027-04-01","Lidl",33.20,14,True],
["Nil","2027-04-05","Mercadona",46.80,20,True],["Aina","2027-04-09","Aldi",22.90,10,False],["Marc","2027-04-12","Mercadona",39.65,17,False],["Nil","2027-04-14","Lidl",25.40,11,False]])
DESC={
'viatges_cotxe':"Retorna els viatges en cotxe compartit amb el conductor, la data, els quilometres, els euros de benzina i els euros de peatge de cada viatge.",
'entrenaments_club':"Retorna els entrenaments del club de corredors amb qui ha corregut, la data, el tipus d'entrenament, els quilometres, els minuts i les pulsacions mitjanes.",
'lectures_comptadors':"Retorna les lectures dels comptadors de la llar amb el comptador (llum o aigua), la data, la lectura acumulada, el consum des de l'anterior lectura i si s'ha revisat.",
'factures_llar':"Retorna les factures de la llar amb el proveidor, la data, l'import en euros, els dies del periode facturat i si esta pagada.",
'visites_piscina':"Retorna les visites a la piscina amb la persona, la data, els llargs nedats, els minuts i la temperatura de l'aigua.",
'abonaments_piscina':"Retorna els abonaments de temporada de la piscina amb el titular, la data de compra, el preu en euros, les entrades incloses, el percentatge de descompte i si s'ha renovat.",
'vendes_fundraising':"Retorna les vendes de recaptacio del grup d'escoltes amb qui ha venut, la data, el producte, les unitats venudes, el preu per unitat i l'import total en euros.",
'compres_super':"Retorna les compres de supermercat del pis d'estudiants amb qui ha comprat, la data, la botiga, l'import en euros, el nombre d'articles i si ja s'ha dividit.",
}
TOOLS=[("Cotxe compartit",['viatges_cotxe']),("Club de corredors",['entrenaments_club']),("Llar: llum i aigua",['lectures_comptadors','factures_llar']),("Piscina",['visites_piscina','abonaments_piscina']),("Escoltes: recaptacio",['vendes_fundraising']),("Pis d'estudiants",['compres_super'])]
EX=[]; META=[]; SET=[0]
def newset(): SET[0]+=1
def eq(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
def rg(a,b): return f'.data >= "{a}" and .data <= "{b}"'
def J(*c): return ' and '.join(x for x in c if x)
def sel(q,C): return f'.{q}[] | select({C})' if C else f'.{q}[]'
def N(q,k,C=None): return ('count',k,'integer',f'{k}: ([{sel(q,C)}] | length)' if C else f'{k}: (.{q} | length)')
def S(q,k,f,C=None): return ('sum',k,'number',f'{k}: (([{sel(q,C)} | .{f}] | add) // 0)')
def A(q,k,f,C=None): return ('avg',k,'number',f'{k}: ([{sel(q,C)} | .{f}] | add / length)')
def L(q,k,f,C=None): return ('list',k,{"type":"array","items":{"type":"string"}},f'{k}: [{sel(q,C)} | .{f}]')
def Y(q,k,C): return ('yn',k,'boolean',f'{k}: (([{sel(q,C)}] | length) > 0)')
def M(q,k,f,g,fn,t='string',C=None,date=False):
    src=f'[{sel(q,C)}]' if C else f'.{q}'
    return ('one',k,(t,date),f'{src} | {fn}_by(.{g}) | {{{k}: .{f}}}')
def sch(parts):
    props={}
    for kind,k,t,e in parts:
        if kind=='one':
            props[k]={"type":t[0],**({"description":"AAAA-MM-DD"} if t[1] else {})}
        elif isinstance(t,dict): props[k]=t
        else: props[k]={"type":t}
    return {"type":"object","properties":props,"required":list(props)}
def E(question,q,*parts):
    if len(parts)==1 and parts[0][0]=='one': f=parts[0][3]
    else: f='{'+', '.join(p[3] for p in parts)+'}'
    EX.append({"question":question,"schema":sch(parts),"queries":[q],"filter":f})
    META.append((SET[0],q,[p[0] for p in parts],[p[1] for p in parts]))
def NO(question):
    EX.append({"question":question,"schema":{"type":"object","properties":{"resposta":{"type":"string"}},"required":["resposta"]},"queries":[],"filter":None}); META.append((0,None,['no'],[]))
TW=("2027-04-12","2027-04-18");LW=("2027-04-05","2027-04-11");MO=("2027-04-01","2027-04-30");NW=("2027-04-19","2027-04-25")
# ---- viatges_cotxe
q='viatges_cotxe'
newset(); E("quants viatges hem fet en total?",q,N(q,'viatges'))
E("Quants quilòmetres portem entre tots?",q,S(q,'quilometres_totals','quilometres'))
E("Quant hem gastat en benzina fins ara?",q,S(q,'benzina_total','benzina_euros'))
E("I de peatge, quant ens ha costat tot plegat?",q,S(q,'peatge_total','peatge_euros'))
E("Quin conductor ha fet el viatge més llarg?",q,M(q,'conductor','conductor','quilometres','max'))
newset(); C=eq('conductor','marta')
E("Quantes vegades ha conduït la Marta?",q,N(q,'viatges_marta',C))
E("Quants quilòmetres s'ha fet la Marta al volant?",q,S(q,'quilometres_marta','quilometres',C))
E("Quant ha posat de benzina la Marta en total?",q,S(q,'benzina_marta','benzina_euros',C))
E("De peatge, la Marta quant paga de mitjana cada cop?",q,A(q,'peatge_mitja_marta','peatge_euros',C))
E("Quins dies ha conduït la Marta?",q,L(q,'dies_marta','data',C))
newset(); C=eq('conductor','pau')
E("Quants cops ha portat el cotxe en Pau?",q,N(q,'viatges_pau',C))
E("Quants quilòmetres ha fet en Pau?",q,S(q,'quilometres_pau','quilometres',C))
E("Quants diners de peatge ha pagat en Pau?",q,S(q,'peatge_pau','peatge_euros',C))
E("Quin va ser l'últim dia que va conduir en Pau?",q,M(q,'ultim_dia_pau','data','data','max','string',C,True))
newset(); C=rg(*MO)
E("Quants viatges hem fet aquest mes?",q,N(q,'viatges_mes',C))
E("Quants quilòmetres hem recorregut aquest mes?",q,S(q,'quilometres_mes','quilometres',C))
E("Quant ens ha costat la benzina aquest mes?",q,S(q,'benzina_mes','benzina_euros',C))
E("Quins dies hem fet cotxe aquest mes?",q,L(q,'dies_mes','data',C))
newset(); C=rg(*LW)
E("la setmana passada quantes sortides vam fer?",q,N(q,'sortides_setmana_passada',C))
E("Quants km vam fer la setmana passada?",q,S(q,'km_setmana_passada','quilometres',C))
E("Algú va pagar peatge la setmana passada? quant en total?",q,S(q,'peatge_setmana_passada','peatge_euros',C))
newset(); C=eq('conductor','jordi')
E("Quants cops ha conduït en Jordi i quants quilòmetres s'ha fet?",q,N(q,'viatges_jordi',C),S(q,'quilometres_jordi','quilometres',C))
E("Ha conduït en Jordi aquesta setmana?",q,Y(q,'ha_conduit',J(C,rg(*TW))))
E("En Jordi quanta benzina paga de mitjana per viatge?",q,A(q,'benzina_mitja_jordi','benzina_euros',C))
# ---- entrenaments
q='entrenaments_club'
newset(); E("Quants entrenaments hem fet aquest trimestre?",q,N(q,'entrenaments'))
E("Quants quilòmetres hem corregut entre tots?",q,S(q,'quilometres_totals','quilometres'))
E("Quants minuts hem passat corrent en total?",q,S(q,'minuts_totals','minuts'))
E("quantes pulsacions fa de mitjana la gent en els entrenaments?",q,A(q,'pulsacions_mitjana','pulsacions_mitjanes'))
E("Qui ha fet la sortida més llarga?",q,M(q,'corredor','corredor','quilometres','max'))
newset(); C=eq('corredor','laia')
E("Quantes vegades ha entrenat la Laia?",q,N(q,'entrenaments_laia',C))
E("Quants quilòmetres porta la Laia?",q,S(q,'quilometres_laia','quilometres',C))
E("Quants minuts ha corregut la Laia en total?",q,S(q,'minuts_laia','minuts',C))
E("La Laia normalment quants quilòmetres fa per sortida?",q,A(q,'quilometres_mitjana_laia','quilometres',C))
E("Quins dies ha vingut la Laia?",q,L(q,'dies_laia','data',C))
newset(); C=eq('tipus','series')
E("Quantes sessions de sèries hem fet?",q,N(q,'sessions_series',C))
E("Quants quilòmetres hem fet en sèries?",q,S(q,'quilometres_series','quilometres',C))
E("Quants minuts hem dedicat a les sèries?",q,S(q,'minuts_series','minuts',C))
E("Algú ha fet sèries aquesta setmana?",q,Y(q,'hi_ha_series',J(C,rg(*TW))))
newset(); C=eq('tipus','tirada llarga')
E("Quantes tirades llargues portem?",q,N(q,'tirades_llargues',C))
E("Quants quilòmetres sumen les tirades llargues?",q,S(q,'quilometres_tirades','quilometres',C))
E("Quina ha estat la tirada llarga més curta, de quants km?",q,M(q,'quilometres','quilometres','quilometres','min','number',C))
newset(); C=rg(*LW)
E("la setmana passada quants entrenaments hi va haver?",q,N(q,'entrenaments_setmana_passada',C))
E("Quants km vam córrer la setmana passada?",q,S(q,'km_setmana_passada','quilometres',C))
E("Quants minuts vam córrer la setmana passada?",q,S(q,'minuts_setmana_passada','minuts',C))
E("Quins dies vam entrenar la setmana passada?",q,L(q,'dies_setmana_passada','data',C))
# ---- lectures
q='lectures_comptadors'
newset(); C=eq('comptador','llum')
E("Quantes lectures del comptador de la llum hem apuntat?",q,N(q,'lectures_llum',C))
E("Quants kWh hem gastat de llum en total?",q,S(q,'consum_llum','consum',C))
E("De mitjana quant consumim de llum entre lectura i lectura?",q,A(q,'consum_mitja_llum','consum',C))
E("Quina és l'última lectura de la llum?",q,M(q,'lectura','lectura','data','max','number',C))
newset(); C=eq('comptador','aigua')
E("Quants cops hem mirat el comptador de l'aigua?",q,N(q,'lectures_aigua',C))
E("Quants m3 d'aigua hem consumit en total?",q,S(q,'consum_aigua','consum',C))
E("Quin dia vam gastar més aigua?",q,M(q,'data','data','consum','max','string',C,True))
E("Quins dies hem apuntat l'aigua?",q,L(q,'dies_aigua','data',C))
newset(); C=(lambda: '(.revisat | not)')()
E("Quantes lectures encara no s'han revisat?",q,N(q,'sense_revisar',C))
E("Quin consum sumen les lectures sense revisar?",q,S(q,'consum_sense_revisar','consum',C))
E("Queda alguna lectura per revisar?",q,Y(q,'queden',C))
newset(); C=J(rg(*MO),eq('comptador','aigua'))
E("Aquest mes quantes lectures d'aigua s'han apuntat?",q,N(q,'lectures_aigua_mes',C))
E("Aquest mes quants m3 d'aigua hem gastat?",q,S(q,'aigua_mes','consum',C))
E("Aquest mes quants m3 d'aigua per lectura de mitjana?",q,A(q,'aigua_mitja_mes','consum',C))
# ---- factures
q='factures_llar'
newset(); E("Quantes factures hem rebut?",q,N(q,'factures'))
E("Quants diners ens han facturat en total?",q,S(q,'total_euros','import_euros'))
E("de mitjana quant val cada factura?",q,A(q,'import_mitja','import_euros'))
E("Quin proveïdor ens ha fet la factura més cara?",q,M(q,'proveidor','proveidor','import_euros','max'))
newset(); C='(.pagada | not)'
E("Quantes factures falta pagar?",q,N(q,'sense_pagar',C))
E("Quant hem de pagar encara?",q,S(q,'pendent_euros','import_euros',C))
E("De quins proveïdors tenim factures pendents?",q,L(q,'proveidors_pendents','proveidor',C))
E("Tenim alguna factura pendent?",q,Y(q,'hi_ha_pendents',C))
newset(); C=eq('proveidor','endesa')
E("Quantes factures de la llum (Endesa) tenim?",q,N(q,'factures_endesa',C))
E("Quant ens ha cobrat Endesa en total?",q,S(q,'import_endesa','import_euros',C))
E("Quants dies de facturació sumen les factures d'Endesa?",q,S(q,'dies_endesa','dies_periode',C))
E("quant val de mitjana una factura d'Endesa?",q,A(q,'import_mitja_endesa','import_euros',C))
newset(); C=rg(*MO)
E("Aquest mes quantes factures ens arriben?",q,N(q,'factures_mes',C))
E("Quant sumen les factures d'aquest mes?",q,S(q,'import_mes','import_euros',C))
E("Quins proveïdors ens facturen aquest mes?",q,L(q,'proveidors_mes','proveidor',C))
# ---- piscina
q='visites_piscina'
newset(); C=eq('persona','anna')
E("Quantes vegades ha anat a la piscina l'Anna?",q,N(q,'visites_anna',C))
E("Quants llargs ha nedat l'Anna en total?",q,S(q,'llargs_anna',"llargs",C))
E("Quants minuts ha passat l'Anna dins l'aigua?",q,S(q,'minuts_anna','minuts',C))
E("L'Anna de mitjana quants llargs fa cada dia?",q,A(q,'llargs_mitjana_anna','llargs',C))
newset(); C=eq('persona','biel')
E("Quants cops hi ha anat en Biel?",q,N(q,'visites_biel',C))
E("Quants llargs porta en Biel?",q,S(q,'llargs_biel','llargs',C))
E("Quin dia va nedar més llargs en Biel?",q,M(q,'data','data','llargs','max','string',C,True))
E("Quins dies ha anat en Biel a nedar?",q,L(q,'dies_biel','data',C))
newset(); C=rg(*TW)
E("Aquesta setmana quanta gent ha anat a la piscina?",q,N(q,'visites_setmana',C))
E("Aquesta setmana quants llargs s'han fet?",q,S(q,'llargs_setmana','llargs',C))
E("Aquesta setmana quant temps hem nedat en total?",q,S(q,'minuts_setmana','minuts',C))
E("Ha anat algú a nedar aquesta setmana?",q,Y(q,'hi_ha_hagut',C))
newset(); C=rg(*LW)
E("La setmana passada quantes visites hi va haver?",q,N(q,'visites_setmana_passada',C))
E("La setmana passada quants llargs vam nedar?",q,S(q,'llargs_setmana_passada','llargs',C))
E("Quina era la temperatura de l'aigua el darrer dia que hi vam anar?",q,M(q,'temperatura','temperatura_aigua','data','max','number'))
q='abonaments_piscina'
newset(); E("Quants abonaments s'han comprat aquesta temporada?",q,N(q,'abonaments'))
E("Quants diners hem gastat en abonaments?",q,S(q,'total_euros','preu_euros'))
E("Quantes entrades tenim en total entre tots els abonaments?",q,S(q,'entrades_totals','entrades'))
E("de descompte quin percentatge ens han fet de mitjana?",q,A(q,'descompte_mitja','descompte_percent'))
newset(); C=eq('titular','anna')
E("Quants abonaments ha comprat l'Anna?",q,N(q,'abonaments_anna',C))
E("Quant s'ha gastat l'Anna en abonaments?",q,S(q,'euros_anna','preu_euros',C))
E("Quantes entrades té l'Anna?",q,S(q,'entrades_anna','entrades',C))
newset(); C='.renovat'
E("Quants abonaments s'han renovat?",q,N(q,'renovats',C))
E("Quants euros sumen els abonaments renovats?",q,S(q,'euros_renovats','preu_euros',C))
E("Quins titulars han renovat?",q,L(q,'titulars_renovats','titular',C))
newset(); C=eq('titular','dani')
E("Quants abonaments ha agafat en Dani?",q,N(q,'abonaments_dani',C))
E("Quant ha pagat en Dani en abonaments?",q,S(q,'euros_dani','preu_euros',C))
E("Quantes entrades ha comprat en Dani en total?",q,S(q,'entrades_dani','entrades',C))
E("Ha renovat en Dani algun abonament?",q,Y(q,'ha_renovat',J(C,'.renovat')))
# ---- vendes
q='vendes_fundraising'
newset(); E("Quantes vendes hem apuntat?",q,N(q,'vendes'))
E("Quantes unitats hem venut en total?",q,S(q,'unitats_totals','unitats'))
E("Quants diners hem recaptat?",q,S(q,'recaptat_euros','import_euros'))
E("Quin producte es va vendre en la venda més grossa?",q,M(q,'producte','producte','unitats','max'))
newset(); C=eq('venedor','joan')
E("Quantes vegades ha venut en Joan?",q,N(q,'vendes_joan',C))
E("Quants productes ha venut en Joan?",q,S(q,'unitats_joan','unitats',C))
E("Quants euros ha recaptat en Joan?",q,S(q,'euros_joan','import_euros',C))
E("Normalment quants euros fa en Joan per venda?",q,A(q,'import_mitja_joan','import_euros',C))
newset(); C=eq('producte','torro')
E("Quantes vendes de torró hi ha?",q,N(q,'vendes_torro',C))
E("Quants torrons hem venut?",q,S(q,'unitats_torro','unitats',C))
E("Quants diners hem fet amb el torró?",q,S(q,'euros_torro','import_euros',C))
E("Qui ha venut torró?",q,L(q,'venedors_torro','venedor',C))
newset(); C=rg(*MO)
E("Aquest mes quantes vendes s'han fet?",q,N(q,'vendes_mes',C))
E("Aquest mes quantes unitats hem col·locat?",q,S(q,'unitats_mes','unitats',C))
E("Aquest mes quant hem recaptat?",q,S(q,'euros_mes','import_euros',C))
newset(); C=eq('venedor','mireia')
E("Quantes vegades ha venut la Mireia?",q,N(q,'vendes_mireia',C))
E("Quantes unitats ha venut la Mireia en total?",q,S(q,'unitats_mireia','unitats',C))
E("A quin preu ha venut el calendari la Mireia?",q,M(q,'preu','preu_unitari','data','max','number',J(C,eq('producte','calendari'))))
newset(); C=eq('producte','calendari')
E("Quants calendaris s'han venut i en quantes vendes?",q,N(q,'vendes_calendari',C),S(q,'unitats_calendari','unitats',C))
E("Quants diners han fet els calendaris?",q,S(q,'euros_calendari','import_euros',C))
# ---- compres
q='compres_super'
newset(); C=eq('comprador','nil')
E("Quantes vegades ha anat a comprar en Nil?",q,N(q,'compres_nil',C))
E("Quant s'ha gastat en Nil al super?",q,S(q,'euros_nil','import_euros',C))
E("Quants articles ha portat en Nil en total?",q,S(q,'articles_nil','articles',C))
E("Quant gasta de mitjana en Nil per compra?",q,A(q,'import_mitja_nil','import_euros',C))
newset(); C=eq('botiga','mercadona')
E("Quants cops hem comprat al Mercadona?",q,N(q,'compres_mercadona',C))
E("Quants diners hem deixat al Mercadona?",q,S(q,'euros_mercadona','import_euros',C))
E("Quantes coses hem comprat al Mercadona?",q,S(q,'articles_mercadona','articles',C))
E("Qui ha anat al Mercadona?",q,L(q,'compradors_mercadona','comprador',C))
newset(); C='(.dividit | not)'
E("Quantes compres falten per dividir?",q,N(q,'sense_dividir',C))
E("Quants euros hem de repartir encara?",q,S(q,'euros_sense_dividir','import_euros',C))
E("Quants articles hi ha en les compres sense dividir?",q,S(q,'articles_sense_dividir','articles',C))
E("Queda alguna compra per dividir?",q,Y(q,'queda_alguna',C))
newset(); C=rg(*TW)
E("Aquesta setmana quantes compres hem fet?",q,N(q,'compres_setmana',C))
E("Aquesta setmana quant hem gastat al súper?",q,S(q,'euros_setmana','import_euros',C))
E("Aquesta setmana quants articles hem comprat?",q,S(q,'articles_setmana','articles',C))
newset(); 
E("Quantes compres tenim apuntades?",q,N(q,'compres'))
E("Quant hem gastat en total entre tots?",q,S(q,'euros_totals','import_euros'))
E("Quina ha estat la compra més cara i qui la va fer?",q,M(q,'comprador','comprador','import_euros','max'))
E("Quin dia va ser l'última compra?",q,M(q,'data','data','data','max','string',None,True))
for x in ["Quin temps farà demà a Girona?","Quants gols ha marcat el Barça aquest cap de setmana?","Quant val el bitllet de tren a Lleida?","Quantes calories ha cremat la Laia corrent?","Quin és el dni del Pau?","Quants litres de llet hem comprat?","Quin preu té la gasolina avui?","Quants nens del grup han faltat a l'excursió?"]: NO(x)
tools=[{"name":n,"queries":[{"name":qq,"description":DESC[qq],"records":Q[qq]} for qq in qs]} for n,qs in TOOLS]
out={"tools":tools,"examples":EX}
json.dump(out,open(D+"t60.json","w"),ensure_ascii=False,indent=1)
# verify
bad=0; res=[]
for ex,m in zip(EX,META):
    if ex["filter"] is None: res.append(None); continue
    inp=json.dumps({ex["queries"][0]:Q[ex["queries"][0]]})
    r=subprocess.run(["jq","-c",ex["filter"]],input=inp,capture_output=True,text=True)
    try: v=json.loads(r.stdout)
    except Exception: v=None
    keys=list(ex["schema"]["properties"])
    ok=isinstance(v,dict) and list(v)==keys and all(x is not None for x in v.values())
    if ok:
        for k,p in ex["schema"]["properties"].items():
            t=p["type"]; x=v[k]
            ok&= {"integer":isinstance(x,int) and not isinstance(x,bool),"number":isinstance(x,(int,float)) and not isinstance(x,bool),"string":isinstance(x,str),"boolean":isinstance(x,bool),"array":isinstance(x,list)}[t]
    if not ok: bad+=1; print("BAD",ex["question"],r.stdout,r.stderr)
    res.append(v)
from collections import defaultdict
g=defaultdict(lambda:{'c':set(),'s':set()})
for m,v in zip(META,res):
    if m[0]==0 or v is None: continue
    for kind,k in zip(m[2],m[3]):
        if kind=='count': g[(m[0],m[1])]['c'].add(v[k])
        if kind=='sum': g[(m[0],m[1])]['s'].add(v[k])
for k,d in g.items():
    if not d['c'] or not d['s'] or d['c']&d['s']: print("SET PROBLEM",k,d)
from collections import Counter
cn=Counter(x for m in META for x in m[2]); print(len(EX),bad,cn)
