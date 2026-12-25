import json
D="2026-12-28"
TY={"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},"a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
EX=[]
def ex(q,props,queries,f):
    p={}
    for it in props.split(","):
        k,t=it.split(":"); p[k]=TY[t]
    EX.append({"question":q,"schema":{"type":"object","properties":p,"required":list(p)},"queries":queries,"filter":f})
def R(keys,rows): return [dict(zip(keys,r)) for r in rows]
tools=[]
# ---------- 1
IR=R("per_a regal preu_estimat botiga".split(),[
("Èlia","Puzle de 1000 peces",18,"Jugueteria Sant Martí"),("Àngel","Auriculars sense fils",45,"Mediamarkt Badalona"),
("Núria","Bufanda de llana",22,"Mercat de Santa Caterina"),("Òscar","Llibre de cuina",20,"Llibreria Laie"),
("Mare","Massatge",60,"Spa Girona"),("Èlia","Estoig de pintura",25,"Bellas Artes Canudas"),
("Pare","Cinturó de cuir",30,"Botiga del Born"),("Úrsula","Taula de jocs",35,"Jugueteria Sant Martí")])
RC=R("per_a regal euros data_compra embolicat".split(),[
("Èlia","Pijama de Nadal",24,"2026-12-10",True),("Àngel","Camisa de quadres",40,"2026-12-05",True),
("Núria","Perfum",54,"2026-12-19",False),("Mare","Jersei de caixmir",70,"2026-12-22",False),
("Pare","Rellotge",85,"2026-12-26",False),("Òscar","Pilota de futbol",20,"2026-11-28",True),
("Èlia","Mitjons",9,"2026-12-27",False),("Íngrid","Novel·la de Mercè Rodoreda",16,"2026-12-15",True)])
tools.append({"name":"Llista de regals","queries":[
{"name":"idees_regal","description":"Idees de regal encara per comprar: per a qui són, quin regal, el preu estimat en euros i la botiga on es troba.","records":IR},
{"name":"regals_comprats","description":"Regals ja comprats: per a qui, quin regal, els euros que han costat, la data de compra i si ja està embolicat.","records":RC}]})
i="idees_regal"; c="regals_comprats"
def nm(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
ex("Què pensàvem regalar a la Núria?","regal:s",[i],'first(.idees_regal[] | select((.per_a | ascii_downcase) == "núria")) | {regal: .regal}')
ex("Quant va costar el rellotge del pare?","euros:n",[c],'first(.regals_comprats[] | select(.regal | ascii_downcase | contains("rellotge"))) | {euros: .euros}')
ex("On puc comprar el llibre de cuina?","botiga:s",[i],'first(.idees_regal[] | select(.regal | ascii_downcase | contains("llibre de cuina"))) | {botiga: .botiga}')
ex("Ja està embolicat el perfum?","embolicat:b",[c],'first(.regals_comprats[] | select(.regal | ascii_downcase | contains("perfum"))) | {embolicat: .embolicat}')
ex("Quan vam comprar el jersei de caixmir?","data:d",[c],'first(.regals_comprats[] | select(.regal | ascii_downcase | contains("jersei"))) | {data: .data_compra}')
ex("Per a qui havíem pensat la taula de jocs?","per_a:s",[i],'first(.idees_regal[] | select(.regal | ascii_downcase | contains("taula de jocs"))) | {per_a: .per_a}')
ex("Quant ens pot costar el massatge?","euros:n",[i],'first(.idees_regal[] | select(.regal | ascii_downcase | contains("massatge"))) | {euros: .preu_estimat}')
ex("Què li vam comprar a l'Òscar?","regal:s",[c],'first(.regals_comprats[] | select((.per_a | ascii_downcase) == "òscar")) | {regal: .regal}')
ex("Quantes idees tenim apuntades?","total:i",[i],'{total: (.idees_regal | length)}')
ex("Quants regals hem comprat fins ara?","total:i",[c],'{total: (.regals_comprats | length)}')
ex("Quants paquets queden per embolicar?","total:i",[c],'{total: ([.regals_comprats[] | select(.embolicat | not)] | length)}')
ex("Quantes idees té l'Èlia?","total:i",[i],'{total: ([.idees_regal[] | select((.per_a | ascii_downcase) == "èlia")] | length)}')
ex("Quant portem gastat?","euros:n",[c],'{euros: (([.regals_comprats[] | .euros] | add) // 0)}')
ex("Quant costaria comprar totes les idees?","euros:n",[i],'{euros: (([.idees_regal[] | .preu_estimat] | add) // 0)}')
ex("Quant hem gastat aquest mes en regals?","euros:n",[c],'{euros: (([.regals_comprats[] | select(.data_compra >= "2026-12-01" and .data_compra <= "2026-12-31") | .euros] | add) // 0)}')
ex("Quin és el preu mitjà de les idees?","euros:n",[i],'{euros: ([.idees_regal[] | .preu_estimat] | add / length)}')
ex("Quins regals falten d'embolicar?","regals:a",[c],'{regals: [.regals_comprats[] | select(.embolicat | not) | .regal]}')
ex("Per a qui hi ha idees de més de 30 euros?","noms:a",[i],'{noms: [.idees_regal[] | select(.preu_estimat > 30) | .per_a]}')
ex("Què hem comprat a l'Èlia?","regals:a",[c],'{regals: [.regals_comprats[] | select((.per_a | ascii_downcase) == "èlia") | .regal]}')
ex("Què hem comprat els últims 7 dies?","regals:a",[c],'{regals: [.regals_comprats[] | select(.data_compra >= "2026-12-22" and .data_compra <= "2026-12-28") | .regal]}')
ex("Quin és el regal més car dels comprats?","regal:s,euros:n",[c],'.regals_comprats | max_by(.euros) | {regal: .regal, euros: .euros}')
ex("Quina va ser l'última compra?","regal:s,data:d",[c],'[.regals_comprats[] | select(.data_compra <= "2026-12-28")] | max_by(.data_compra) | {regal: .regal, data: .data_compra}')
ex("Quina idea és la més barata?","regal:s",[i],'.idees_regal | min_by(.preu_estimat) | {regal: .regal}')
ex("Què vam comprar abans-d'ahir?","regal:s",[c],'first(.regals_comprats[] | select(.data_compra == "2026-12-26")) | {regal: .regal}')
ex("Quant vam gastar la setmana passada?","euros:n",[c],'{euros: (([.regals_comprats[] | select(.data_compra >= "2026-12-21" and .data_compra <= "2026-12-27") | .euros] | add) // 0)}')
ex("Ahir vam comprar alguna cosa?","ha_comprat:b",[c],'{ha_comprat: (([.regals_comprats[] | select(.data_compra == "2026-12-27")] | length) > 0)}')
ex("Quantes coses vam comprar al novembre?","total:i",[c],'{total: ([.regals_comprats[] | select(.data_compra >= "2026-11-01" and .data_compra <= "2026-11-30")] | length)}')
ex("Quants regals hem comprat i quant hem gastat?","total:i,euros:n",[c],'{total: (.regals_comprats | length), euros: (([.regals_comprats[] | .euros] | add) // 0)}')
ex("Quant havíem pensat gastar en l'Èlia i quant n'hem gastat ja?","pensat:n,gastat:n",[i,c],'{pensat: (([.idees_regal[] | select((.per_a | ascii_downcase) == "èlia") | .preu_estimat] | add) // 0), gastat: (([.regals_comprats[] | select((.per_a | ascii_downcase) == "èlia") | .euros] | add) // 0)}')
ex("Quin pes té el paquet de la Núria?","pes_kg:n",[],None)
# ---------- 2
P=R("plat qui_cuina dia comensals tipus".split(),[
("Sopa de galets","Núria","2026-12-29",6,"primer"),("Pollastre al forn","Josep","2026-12-29",6,"segon"),
("Escudella de Cap d'Any","Montserrat","2026-12-31",12,"primer"),("Amanida de Cap d'Any","Èlia","2026-12-31",12,"entrant"),
("Gall dindi farcit","Josep","2026-12-31",12,"segon"),("Torró de xocolata","Òscar","2026-12-31",12,"postres"),
("Canelons de rostit","Núria","2027-01-05",10,"primer"),("Peus de porc","Montserrat","2027-01-06",12,"segon"),
("Rosca de Reis","Àngel","2027-01-06",12,"postres")])
C=R("plat qui_ha_cuinat dia valoracio sobrat".split(),[
("Escudella de Nadal","Montserrat","2026-12-25",5,False),("Galets farcits","Josep","2026-12-25",4,True),
("Canelons de Sant Esteve","Núria","2026-12-26",5,False),("Pollastre amb prunes","Àngel","2026-12-26",3,True),
("Neules i torró","Òscar","2026-12-24",4,False),("Sopa de Nit de Nadal","Èlia","2026-12-24",4,False),
("Arròs de bolets","Núria","2026-12-20",2,True),("Crema de carbassa","Montserrat","2026-12-27",4,False),
("Fricandó","Josep","2026-11-29",5,False)])
tools.append({"name":"Àpats de Nadal","queries":[
{"name":"menjars_previstos","description":"Plats que encara s'han de fer: nom del plat, qui el cuina, el dia, quants comensals i de quin tipus és (entrant, primer, segon, postres).","records":P},
{"name":"menjars_cuinats","description":"Plats que ja s'han cuinat: nom del plat, qui l'ha cuinat, el dia, la valoració de l'1 al 5 i si en va sobrar.","records":C}]})
p="menjars_previstos"; c="menjars_cuinats"
ex("Què cuina l'Àngel?","plat:s",[p],'first(.menjars_previstos[] | select((.qui_cuina | ascii_downcase) == "àngel")) | {plat: .plat}')
ex("Qui fa la rosca de Reis?","qui:s",[p],'first(.menjars_previstos[] | select(.plat | ascii_downcase | contains("rosca"))) | {qui: .qui_cuina}')
ex("Per quanta gent és el gall dindi?","comensals:i",[p],'first(.menjars_previstos[] | select(.plat | ascii_downcase | contains("gall dindi"))) | {comensals: .comensals}')
ex("Quan es menja la sopa de galets?","dia:d",[p],'first(.menjars_previstos[] | select(.plat | ascii_downcase | contains("sopa de galets"))) | {dia: .dia}')
ex("Quina nota va treure el fricandó?","nota:i",[c],'first(.menjars_cuinats[] | select(.plat | ascii_downcase | contains("fricandó"))) | {nota: .valoracio}')
ex("Es va acabar el pollastre amb prunes?","acabat:b",[c],'first(.menjars_cuinats[] | select(.plat | ascii_downcase | contains("pollastre"))) | {acabat: (.sobrat | not)}')
ex("Quin dia vam fer l'arròs de bolets?","dia:d",[c],'first(.menjars_cuinats[] | select(.plat | ascii_downcase | contains("arròs"))) | {dia: .dia}')
ex("El gall dindi és primer o segon?","tipus:s",[p],'first(.menjars_previstos[] | select(.plat | ascii_downcase | contains("gall dindi"))) | {tipus: .tipus}')
ex("Quants plats queden per fer?","total:i",[p],'{total: (.menjars_previstos | length)}')
ex("Quants plats portem cuinats?","total:i",[c],'{total: (.menjars_cuinats | length)}')
ex("Quants plats ha fet la Núria?","total:i",[c],'{total: ([.menjars_cuinats[] | select((.qui_ha_cuinat | ascii_downcase) == "núria")] | length)}')
ex("Quants plats hi ha apuntats per al 31?","total:i",[p],'{total: ([.menjars_previstos[] | select(.dia == "2026-12-31")] | length)}')
ex("Quina nota mitjana tenen els plats que hem fet?","nota:n",[c],'{nota: ([.menjars_cuinats[] | .valoracio] | add / length)}')
ex("Quants plats han sobrat?","total:i",[c],'{total: ([.menjars_cuinats[] | select(.sobrat)] | length)}')
ex("Quants comensals hi ha de mitjana als segons plats?","comensals:n",[p],'{comensals: ([.menjars_previstos[] | select(.tipus == "segon") | .comensals] | add / length)}')
ex("Quins plats són postres?","plats:a",[p],'{plats: [.menjars_previstos[] | select(.tipus == "postres") | .plat]}')
ex("Qui cuina plats de més de 10 persones?","noms:a",[p],'{noms: ([.menjars_previstos[] | select(.comensals > 10) | .qui_cuina] | unique)}')
ex("Qui ha tret un 5?","noms:a",[c],'{noms: [.menjars_cuinats[] | select(.valoracio == 5) | .qui_ha_cuinat]}')
ex("Quins plats ens han sobrat?","plats:a",[c],'{plats: [.menjars_cuinats[] | select(.sobrat) | .plat]}')
ex("Quin va ser el pitjor plat?","plat:s,nota:i",[c],'.menjars_cuinats | min_by(.valoracio) | {plat: .plat, nota: .valoracio}')
ex("Quan és el proper àpat?","dia:d",[p],'[.menjars_previstos[] | select(.dia >= "2026-12-28")] | min_by(.dia) | {dia: .dia}')
ex("Quin va ser l'últim plat que vam fer?","plat:s",[c],'[.menjars_cuinats[] | select(.dia <= "2026-12-28")] | max_by(.dia) | {plat: .plat}')
ex("Què vam fer dissabte passat?","plats:a",[c],'{plats: [.menjars_cuinats[] | select(.dia == "2026-12-26") | .plat]}')
ex("Què cuinem d'aquí a tres dies?","plats:a",[p],'{plats: [.menjars_previstos[] | select(.dia == "2026-12-31") | .plat]}')
ex("Quants plats hem fet els últims 7 dies?","total:i",[c],'{total: ([.menjars_cuinats[] | select(.dia >= "2026-12-22" and .dia <= "2026-12-28")] | length)}')
ex("Hi ha res apuntat per divendres que ve?","hi_ha:b",[p],'{hi_ha: (([.menjars_previstos[] | select(.dia == "2027-01-01")] | length) > 0)}')
ex("Què menjarem al gener?","plats:a",[p],'{plats: [.menjars_previstos[] | select(.dia >= "2027-01-01" and .dia <= "2027-01-31") | .plat]}')
ex("Quants plats han sobrat i quina nota mitjana tenen tots?","sobrats:i,nota:n",[c],'{sobrats: ([.menjars_cuinats[] | select(.sobrat)] | length), nota: ([.menjars_cuinats[] | .valoracio] | add / length)}')
ex("Quants plats farà la Núria i quants n'ha fet ja?","per_fer:i,fets:i",[p,c],'{per_fer: ([.menjars_previstos[] | select((.qui_cuina | ascii_downcase) == "núria")] | length), fets: ([.menjars_cuinats[] | select((.qui_ha_cuinat | ascii_downcase) == "núria")] | length)}')
ex("Quin vi hem de comprar per al gall dindi?","vi:s",[],None)
# ---------- 3
PA=R("qui_regala a_qui pressupost pista".split(),[
("Èlia","Òscar",15,"fan del Barça"),("Òscar","Núria",15,"li agrada la novel·la negra"),("Núria","Àngel",20,"col·lecciona gots"),
("Àngel","Úrsula",20,"toca la guitarra"),("Úrsula","Íngrid",15,"fa ceràmica"),("Íngrid","Mònica",25,"adora el te"),
("Mònica","Pau",20,"juga a pàdel"),("Pau","Èlia",15,"llegeix poesia")])
RE=R("qui_regala regal euros data_entrega li_ha_agradat".split(),[
("Pau","Llibre de poemes",14,"2026-12-25",True),("Èlia","Samarreta del Barça",15,"2026-12-25",True),
("Òscar","Novel·la negra",15,"2026-12-26",True),("Núria","Got de col·lecció",20,"2026-12-26",False),
("Mònica","Grip de pàdel",18,"2026-12-26",True),("Íngrid","Capsa de te",25,"2026-12-27",True)])
tools.append({"name":"Amic invisible","queries":[
{"name":"parelles","description":"El sorteig: qui fa el regal, a qui li toca, el pressupost en euros i una pista del que li agrada a qui el rep.","records":PA},
{"name":"regals_entregats","description":"Regals que ja s'han entregat: qui l'ha fet, quin regal, els euros que ha costat, la data d'entrega i si li ha agradat a qui el va rebre.","records":RE}]})
p="parelles"; e="regals_entregats"
ex("A qui ha de regalar la Núria?","a_qui:s",[p],'first(.parelles[] | select((.qui_regala | ascii_downcase) == "núria")) | {a_qui: .a_qui}')
ex("Sóc la Mònica, a qui em toca?","a_qui:s",[p],'first(.parelles[] | select((.qui_regala | ascii_downcase) == "mònica")) | {a_qui: .a_qui}')
ex("Quant puc gastar si sóc l'Àngel?","euros:n",[p],'first(.parelles[] | select((.qui_regala | ascii_downcase) == "àngel")) | {euros: .pressupost}')
ex("Què li agrada a la Íngrid?","pista:s",[p],'first(.parelles[] | select((.a_qui | ascii_downcase) == "íngrid")) | {pista: .pista}')
ex("Què va regalar el Pau?","regal:s",[e],'first(.regals_entregats[] | select((.qui_regala | ascii_downcase) == "pau")) | {regal: .regal}')
ex("Va agradar el got que va rebre l'Àngel?","agradat:b",[e],'first(.regals_entregats[] | select(.regal | ascii_downcase | contains("got"))) | {agradat: .li_ha_agradat}')
ex("Quin dia va entregar el regal la Íngrid?","data:d",[e],'first(.regals_entregats[] | select((.qui_regala | ascii_downcase) == "íngrid")) | {data: .data_entrega}')
ex("Qui regala a l'Òscar?","qui:s",[p],'first(.parelles[] | select((.a_qui | ascii_downcase) == "òscar")) | {qui: .qui_regala}')
ex("Quantes parelles hi ha?","total:i",[p],'{total: (.parelles | length)}')
ex("Quants regals s'han entregat ja?","total:i",[e],'{total: (.regals_entregats | length)}')
ex("Quants regals no han agradat gens?","total:i",[e],'{total: ([.regals_entregats[] | select(.li_ha_agradat | not)] | length)}')
ex("Quanta gent té un pressupost de 15 euros?","total:i",[p],'{total: ([.parelles[] | select(.pressupost == 15)] | length)}')
ex("Quant s'ha gastat en regals fins ara?","euros:n",[e],'{euros: (([.regals_entregats[] | .euros] | add) // 0)}')
ex("Quants diners hi ha previstos entre tots?","euros:n",[p],'{euros: (([.parelles[] | .pressupost] | add) // 0)}')
ex("Quin és el pressupost mitjà?","euros:n",[p],'{euros: ([.parelles[] | .pressupost] | add / length)}')
ex("Qui ja ha fet el regal?","noms:a",[e],'{noms: [.regals_entregats[] | .qui_regala]}')
ex("Qui té un pressupost de més de 15 euros?","noms:a",[p],'{noms: [.parelles[] | select(.pressupost > 15) | .qui_regala]}')
ex("Què s'ha regalat de 15 euros?","regals:a",[e],'{regals: [.regals_entregats[] | select(.euros == 15) | .regal]}')
ex("Quins regals han agradat?","regals:a",[e],'{regals: [.regals_entregats[] | select(.li_ha_agradat) | .regal]}')
ex("Quin ha estat el regal més car?","regal:s,euros:n",[e],'.regals_entregats | max_by(.euros) | {regal: .regal, euros: .euros}')
ex("Qui ha entregat l'últim regal?","qui:s",[e],'[.regals_entregats[] | select(.data_entrega <= "2026-12-28")] | max_by(.data_entrega) | {qui: .qui_regala}')
ex("Quin és el regal més barat?","regal:s",[e],'.regals_entregats | min_by(.euros) | {regal: .regal}')
ex("Què es va regalar ahir?","regal:s",[e],'first(.regals_entregats[] | select(.data_entrega == "2026-12-27")) | {regal: .regal}')
ex("Quants regals es van entregar dissabte passat?","total:i",[e],'{total: ([.regals_entregats[] | select(.data_entrega == "2026-12-26")] | length)}')
ex("Quant es va gastar el dia de Nadal?","euros:n",[e],'{euros: (([.regals_entregats[] | select(.data_entrega == "2026-12-25") | .euros] | add) // 0)}')
ex("S'ha entregat res aquesta setmana?","entregat:b",[e],'{entregat: (([.regals_entregats[] | select(.data_entrega >= "2026-12-28" and .data_entrega <= "2027-01-03")] | length) > 0)}')
ex("Va regalar algú alguna cosa divendres passat?","regalat:b",[e],'{regalat: (([.regals_entregats[] | select(.data_entrega == "2026-12-25")] | length) > 0)}')
ex("Qui té el pressupost més alt i de quant és?","qui:s,euros:n",[p],'.parelles | max_by(.pressupost) | {qui: .qui_regala, euros: .pressupost}')
ex("Quant tenia la Íngrid per gastar i quant ha gastat?","pressupost:n,gastat:n",[p,e],'{pressupost: (first(.parelles[] | select((.qui_regala | ascii_downcase) == "íngrid")) | .pressupost), gastat: (first(.regals_entregats[] | select((.qui_regala | ascii_downcase) == "íngrid")) | .euros)}')
ex("Qui ha fet trampes al sorteig?","qui:s",[],None)
# ---------- 4
PC=R("article quantitat euros_unitat botiga per_al".split(),[
("Garlanda lluminosa",2,8,"Bazar Pere","2026-12-30"),("Globus daurats",20,1.5,"Bazar Pere","2026-12-31"),
("Corones de paper de Reis",12,1,"Papereria Roca","2027-01-05"),("Serpentines",6,2,"Bazar Pere","2026-12-31"),
("Espelmes de cera",10,1,"Ikea Badalona","2026-12-29"),("Cintes vermelles",5,2,"Papereria Roca","2027-01-04"),
("Llums nous per a l'exterior",1,25,"Ikea Badalona","2027-01-02")])
GU=R("article quantitat lloc estat".split(),[
("Arbre de Nadal artificial",1,"golfes","bo"),("Caixa de boles",40,"golfes","bo"),("Pessebre",1,"soterrani","bo"),
("Figures del pessebre",32,"soterrani","falten peces"),("Llums d'exterior",3,"garatge","no funcionen"),
("Garlanda daurada",4,"golfes","bo"),("Mitjons de Nadal",6,"armari del rebedor","bo"),("Tió antic",1,"garatge","trencat")])
tools.append({"name":"Decoració de Nadal","queries":[
{"name":"per_comprar","description":"Coses de decoració que falta comprar: article, quantitat, preu d'una unitat en euros, botiga i dia per al qual cal tenir-ho.","records":PC},
{"name":"guardades","description":"Coses de decoració que ja tenim guardades: article, quantitat, on són guardades i en quin estat estan.","records":GU}]})
a="per_comprar"; g="guardades"
ex("On comprem els globus?","botiga:s",[a],'first(.per_comprar[] | select(.article | ascii_downcase | contains("globus"))) | {botiga: .botiga}')
ex("Quantes garlandes hem de comprar?","quantitat:i",[a],'first(.per_comprar[] | select(.article | ascii_downcase | contains("garlanda"))) | {quantitat: .quantitat}')
ex("On tenim guardat el pessebre?","lloc:s",[g],'first(.guardades[] | select((.article | ascii_downcase) == "pessebre")) | {lloc: .lloc}')
ex("Funcionen els llums de fora?","funcionen:b",[g],'first(.guardades[] | select(.article | ascii_downcase | contains("llums"))) | {funcionen: (.estat == "bo")}')
ex("Per quin dia necessitem les espelmes?","data:d",[a],'first(.per_comprar[] | select(.article | ascii_downcase | contains("espelmes"))) | {data: .per_al}')
ex("Quant val el llum nou de fora?","euros:n",[a],'first(.per_comprar[] | select(.article | ascii_downcase | contains("llums"))) | {euros: .euros_unitat}')
ex("Com està el tió antic?","estat:s",[g],'first(.guardades[] | select(.article | ascii_downcase | contains("tió"))) | {estat: .estat}')
ex("Quantes boles hi ha a la caixa?","quantitat:i",[g],'first(.guardades[] | select(.article | ascii_downcase | contains("boles"))) | {quantitat: .quantitat}')
ex("Quantes coses queden per comprar?","total:i",[a],'{total: (.per_comprar | length)}')
ex("Quantes coses tenim al magatzem?","total:i",[g],'{total: (.guardades | length)}')
ex("Quantes coses hi ha a les golfes?","total:i",[g],'{total: ([.guardades[] | select(.lloc == "golfes")] | length)}')
ex("Quantes coses no estan bé?","total:i",[g],'{total: ([.guardades[] | select(.estat != "bo")] | length)}')
ex("Quantes unitats hem de comprar en total?","unitats:i",[a],'{unitats: (([.per_comprar[] | .quantitat] | add) // 0)}')
ex("Quants objectes tenim guardats?","unitats:i",[g],'{unitats: (([.guardades[] | .quantitat] | add) // 0)}')
ex("Quant ens costarà la compra?","euros:n",[a],'{euros: (([.per_comprar[] | .quantitat * .euros_unitat] | add) // 0)}')
ex("Quin és el preu mitjà d'una unitat dels articles per comprar?","euros:n",[a],'{euros: ([.per_comprar[] | .euros_unitat] | add / length)}')
ex("Què hi ha a les golfes?","articles:a",[g],'{articles: [.guardades[] | select(.lloc == "golfes") | .article]}')
ex("Què no funciona bé?","articles:a",[g],'{articles: [.guardades[] | select(.estat != "bo") | .article]}')
ex("Quins articles costen menys de 3 euros?","articles:a",[a],'{articles: [.per_comprar[] | select(.euros_unitat < 3) | .article]}')
ex("Quin és l'article per comprar més car?","article:s,euros:n",[a],'.per_comprar | max_by(.euros_unitat) | {article: .article, euros: .euros_unitat}')
ex("Què hem de tenir primer?","article:s",[a],'[.per_comprar[] | select(.per_al >= "2026-12-28")] | min_by(.per_al) | {article: .article}')
ex("Què tenim guardat en més quantitat?","article:s,quantitat:i",[g],'.guardades | max_by(.quantitat) | {article: .article, quantitat: .quantitat}')
ex("Què hem de comprar a finals de mes?","articles:a",[a],'{articles: [.per_comprar[] | select(.per_al >= "2026-12-25" and .per_al <= "2026-12-31") | .article]}')
ex("Què cal comprar la setmana que ve?","articles:a",[a],'{articles: [.per_comprar[] | select(.per_al >= "2027-01-04" and .per_al <= "2027-01-10") | .article]}')
ex("Quantes coses cal comprar aquesta setmana?","total:i",[a],'{total: ([.per_comprar[] | select(.per_al >= "2026-12-28" and .per_al <= "2027-01-03")] | length)}')
ex("Per dilluns què hem de tenir?","article:s",[a],'first(.per_comprar[] | select(.per_al == "2027-01-04")) | {article: .article}')
ex("Què cal tenir d'aquí a tres dies?","articles:a",[a],'{articles: [.per_comprar[] | select(.per_al == "2026-12-31") | .article]}')
ex("Quantes coses falten i quantes unitats són?","articles:i,unitats:i",[a],'{articles: (.per_comprar | length), unitats: (([.per_comprar[] | .quantitat] | add) // 0)}')
ex("Quantes garlandes tenim i quantes n'hem de comprar?","guardades:i,per_comprar:i",[g,a],'{guardades: (first(.guardades[] | select(.article | ascii_downcase | contains("garlanda"))) | .quantitat), per_comprar: (first(.per_comprar[] | select(.article | ascii_downcase | contains("garlanda"))) | .quantitat)}')
ex("De quin color és l'arbre?","color:s",[],None)
# ---------- 5
VP=R("persona poblacio dia hora transport".split(),[
("Tia Roser","Vic","2026-12-29","11:00","cotxe"),("Avis Pere","Manresa","2026-12-30","17:30","cotxe"),
("Família Soler","Sabadell","2026-12-31","13:00","tren"),("Àngel i Carla","Girona","2027-01-01","18:00","tren"),
("Besàvia Dolors","Tarragona","2027-01-03","12:30","autobús"),("Padrins","Olot","2027-01-06","14:00","cotxe"),
("Tieta Úrsula","Lleida","2027-01-09","16:00","autobús"),("Tia Roser","Vic","2027-01-17","10:30","cotxe"),
("Núria i Marc","Reus","2027-01-28","19:00","tren")])
VF=R("persona poblacio dia durada_hores menjar".split(),[
("Avis Pere","Manresa","2026-12-25",5,"dinar"),("Tia Roser","Vic","2026-12-26",4,"dinar"),
("Íngrid i Jordi","Mataró","2026-12-27",2,"berenar"),("Òscar","Granollers","2026-12-24",6,"sopar"),
("Padrins","Olot","2026-12-20",3,"berenar"),("Família Soler","Sabadell","2026-12-13",4,"dinar"),
("Besàvia Dolors","Tarragona","2026-12-06",3,"dinar"),("Tieta Úrsula","Lleida","2026-11-22",5,"dinar")])
tools.append({"name":"Visites de festes","queries":[
{"name":"visites_previstes","description":"Visites que encara hem de fer: a qui visitem, a quin poble, el dia, l'hora i com hi anem.","records":VP},
{"name":"visites_fetes","description":"Visites que ja hem fet: a qui, a quin poble, el dia, quantes hores hi vam estar i quin àpat vam fer.","records":VF}]})
v="visites_previstes"; f="visites_fetes"
ex("A quina hora hem de ser a Manresa?","hora:s",[v],'first(.visites_previstes[] | select((.poblacio | ascii_downcase) == "manresa")) | {hora: .hora}')
ex("Com anem a veure la besàvia?","transport:s",[v],'first(.visites_previstes[] | select(.persona | ascii_downcase | contains("besàvia"))) | {transport: .transport}')
ex("Quan anem a Olot?","dia:d",[v],'first(.visites_previstes[] | select((.poblacio | ascii_downcase) == "olot")) | {dia: .dia}')
ex("Quant ens vam quedar a casa dels avis?","hores:i",[f],'first(.visites_fetes[] | select(.persona | ascii_downcase | contains("avis"))) | {hores: .durada_hores}')
ex("Què vam menjar a Mataró?","menjar:s",[f],'first(.visites_fetes[] | select((.poblacio | ascii_downcase) == "mataró")) | {menjar: .menjar}')
ex("A quin poble anem el 28 de gener?","poblacio:s",[v],'first(.visites_previstes[] | select(.dia == "2027-01-28")) | {poblacio: .poblacio}')
ex("Quan vam veure la família Soler?","dia:d",[f],'first(.visites_fetes[] | select(.persona | ascii_downcase | contains("soler"))) | {dia: .dia}')
ex("Anirem en tren a Reus?","en_tren:b",[v],'first(.visites_previstes[] | select((.poblacio | ascii_downcase) == "reus")) | {en_tren: (.transport == "tren")}')
ex("Quantes visites ens queden?","total:i",[v],'{total: (.visites_previstes | length)}')
ex("Quantes visites hem fet?","total:i",[f],'{total: (.visites_fetes | length)}')
ex("Quantes visites són en cotxe?","total:i",[v],'{total: ([.visites_previstes[] | select(.transport == "cotxe")] | length)}')
ex("Quants cops hem anat a dinar fora?","total:i",[f],'{total: ([.visites_fetes[] | select(.menjar == "dinar")] | length)}')
ex("Quantes hores hem passat visitant gent?","hores:i",[f],'{hores: (([.visites_fetes[] | .durada_hores] | add) // 0)}')
ex("Quant duren de mitjana les visites que hem fet?","hores:n",[f],'{hores: ([.visites_fetes[] | .durada_hores] | add / length)}')
ex("Quantes visites tenim al gener?","total:i",[v],'{total: ([.visites_previstes[] | select(.dia >= "2027-01-01" and .dia <= "2027-01-31")] | length)}')
ex("A quins pobles anirem en tren?","pobles:a",[v],'{pobles: [.visites_previstes[] | select(.transport == "tren") | .poblacio]}')
ex("Qui vam veure el desembre?","persones:a",[f],'{persones: [.visites_fetes[] | select(.dia >= "2026-12-01" and .dia <= "2026-12-31") | .persona]}')
ex("Quines visites van durar més de 4 hores?","persones:a",[f],'{persones: [.visites_fetes[] | select(.durada_hores > 4) | .persona]}')
ex("Qui visitem aquesta setmana?","persones:a",[v],'{persones: [.visites_previstes[] | select(.dia >= "2026-12-28" and .dia <= "2027-01-03") | .persona]}')
ex("Quina va ser la visita més llarga?","persona:s,hores:i",[f],'.visites_fetes | max_by(.durada_hores) | {persona: .persona, hores: .durada_hores}')
ex("Quina és la propera visita?","persona:s,dia:d",[v],'[.visites_previstes[] | select(.dia >= "2026-12-28")] | min_by(.dia) | {persona: .persona, dia: .dia}')
ex("A qui vam veure per última vegada?","persona:s",[f],'[.visites_fetes[] | select(.dia <= "2026-12-28")] | max_by(.dia) | {persona: .persona}')
ex("Qui vam visitar dissabte passat?","persona:s",[f],'first(.visites_fetes[] | select(.dia == "2026-12-26")) | {persona: .persona}')
ex("Què tenim el divendres que ve?","persona:s",[v],'first(.visites_previstes[] | select(.dia == "2027-01-01")) | {persona: .persona}')
ex("On hem d'anar demà?","poblacio:s",[v],'first(.visites_previstes[] | select(.dia == "2026-12-29")) | {poblacio: .poblacio}')
ex("Quantes visites hem fet els últims 7 dies?","total:i",[f],'{total: ([.visites_fetes[] | select(.dia >= "2026-12-22" and .dia <= "2026-12-28")] | length)}')
ex("Hem visitat algú ahir?","ha_visitat:b",[f],'{ha_visitat: (([.visites_fetes[] | select(.dia == "2026-12-27")] | length) > 0)}')
ex("Quantes visites hem fet al desembre i quantes hores sumen?","visites:i,hores:i",[f],'{visites: ([.visites_fetes[] | select(.dia >= "2026-12-01" and .dia <= "2026-12-31")] | length), hores: (([.visites_fetes[] | select(.dia >= "2026-12-01" and .dia <= "2026-12-31") | .durada_hores] | add) // 0)}')
ex("Quan anem a Vic i quant ens vam quedar l'última vegada?","proper_dia:d,hores:i",[v,f],'{proper_dia: ([.visites_previstes[] | select((.poblacio | ascii_downcase) == "vic" and .dia >= "2026-12-28")] | min_by(.dia) | .dia), hores: (first(.visites_fetes[] | select((.poblacio | ascii_downcase) == "vic")) | .durada_hores)}')
ex("Quant ens costa la gasolina fins a Girona?","euros:n",[],None)
# ---------- 6
PF=R("qui proposit categoria data_inici".split(),[
("Èlia","Anar a córrer tres cops per setmana","salut","2027-01-01"),("Àngel","Estalviar 100 euros al mes","diners","2027-01-01"),
("Núria","Llegir un llibre al mes","cultura","2027-01-01"),("Òscar","Deixar de fumar","salut","2027-01-04"),
("Úrsula","Aprendre anglès","estudis","2027-01-11"),("Íngrid","Cuinar més a casa","salut","2027-01-01"),
("Èlia","Visitar els avis cada mes","família","2027-01-01"),("Pau","Anar a la feina en bici","feina","2027-01-08"),
("Àngel","Apuntar-se al gimnàs","salut","2027-02-01")])
PK=R("qui proposit data_assolit esforc".split(),[
("Èlia","Fer una marató de 10 km","2026-12-13",4),("Àngel","Estalviar 1000 euros","2026-12-22",4),
("Núria","Aprendre a fer pa","2026-11-30",3),("Òscar","Pujar al Pedraforca","2026-12-27",5),
("Pau","Anar a classes de guitarra","2026-12-10",2),("Íngrid","Plantar un hort","2026-11-25",3),
("Úrsula","Acabar la carrera","2026-12-18",4),("Núria","Deixar el sucre","2026-12-05",4)])
tools.append({"name":"Propòsits d'any nou","queries":[
{"name":"proposits_fixats","description":"Propòsits que algú s'ha fixat per a l'any nou: qui, quin propòsit, de quin tema i quin dia comença.","records":PF},
{"name":"proposits_complerts","description":"Propòsits que ja s'han aconseguit: qui, quin propòsit, el dia que es va aconseguir i l'esforç que va costar de l'1 al 5.","records":PK}]})
x="proposits_fixats"; y="proposits_complerts"
ex("Què es proposa la Úrsula?","proposit:s",[x],'first(.proposits_fixats[] | select((.qui | ascii_downcase) == "úrsula")) | {proposit: .proposit}')
ex("Quan comença l'Òscar?","data:d",[x],'first(.proposits_fixats[] | select((.qui | ascii_downcase) == "òscar")) | {data: .data_inici}')
ex("De quin tema és el de cuinar més?","categoria:s",[x],'first(.proposits_fixats[] | select(.proposit | ascii_downcase | contains("cuinar"))) | {categoria: .categoria}')
ex("Què va aconseguir l'Òscar?","proposit:s",[y],'first(.proposits_complerts[] | select((.qui | ascii_downcase) == "òscar")) | {proposit: .proposit}')
ex("Quin dia va acabar la carrera la Úrsula?","data:d",[y],'first(.proposits_complerts[] | select(.proposit | ascii_downcase | contains("carrera"))) | {data: .data_assolit}')
ex("Del 1 al 5, quant va costar aprendre a fer pa?","esforc:i",[y],'first(.proposits_complerts[] | select(.proposit | ascii_downcase | contains("fer pa"))) | {esforc: .esforc}')
ex("Ja ha complert algun propòsit l'Íngrid?","complert:b",[y],'{complert: (([.proposits_complerts[] | select((.qui | ascii_downcase) == "íngrid")] | length) > 0)}')
ex("Qui es proposa anar a la feina en bici?","qui:s",[x],'first(.proposits_fixats[] | select(.proposit | ascii_downcase | contains("bici"))) | {qui: .qui}')
ex("Quants propòsits tenim apuntats?","total:i",[x],'{total: (.proposits_fixats | length)}')
ex("Quants n'hem complert?","total:i",[y],'{total: (.proposits_complerts | length)}')
ex("Quants propòsits són de salut?","total:i",[x],'{total: ([.proposits_fixats[] | select(.categoria == "salut")] | length)}')
ex("Quants propòsits ha fixat l'Èlia?","total:i",[x],'{total: ([.proposits_fixats[] | select((.qui | ascii_downcase) == "èlia")] | length)}')
ex("Quin esforç sumen tots els propòsits complerts?","esforc:i",[y],'{esforc: (([.proposits_complerts[] | .esforc] | add) // 0)}')
ex("Quin és l'esforç mitjà dels complerts?","esforc:n",[y],'{esforc: ([.proposits_complerts[] | .esforc] | add / length)}')
ex("Quants propòsits comencen al gener?","total:i",[x],'{total: ([.proposits_fixats[] | select(.data_inici >= "2027-01-01" and .data_inici <= "2027-01-31")] | length)}')
ex("Què s'ha proposat l'Èlia?","propòsits:a".replace("ò","o"),[x],'{proposits: [.proposits_fixats[] | select((.qui | ascii_downcase) == "èlia") | .proposit]}')
ex("Qui ha fet un propòsit de més de 3 d'esforç?","noms:a",[y],'{noms: [.proposits_complerts[] | select(.esforc > 3) | .qui]}')
ex("Quins propòsits són de diners?","proposits:a",[x],'{proposits: [.proposits_fixats[] | select(.categoria == "diners") | .proposit]}')
ex("Qui ha complert alguna cosa aquest mes?","noms:a",[y],'{noms: [.proposits_complerts[] | select(.data_assolit >= "2026-12-01" and .data_assolit <= "2026-12-31") | .qui]}')
ex("Quin va ser el propòsit més difícil?","proposit:s",[y],'.proposits_complerts | max_by(.esforc) | {proposit: .proposit}')
ex("Quin propòsit comença l'últim?","proposit:s,qui:s",[x],'.proposits_fixats | max_by(.data_inici) | {proposit: .proposit, qui: .qui}')
ex("Quin va ser l'últim propòsit que es va complir?","proposit:s",[y],'[.proposits_complerts[] | select(.data_assolit <= "2026-12-28")] | max_by(.data_assolit) | {proposit: .proposit}')
ex("Qui va complir un propòsit ahir?","qui:s",[y],'first(.proposits_complerts[] | select(.data_assolit == "2026-12-27")) | {qui: .qui}')
ex("Quants propòsits arrenquen divendres que ve?","total:i",[x],'{total: ([.proposits_fixats[] | select(.data_inici == "2027-01-01")] | length)}')
ex("Què comença dilluns?","proposit:s",[x],'first(.proposits_fixats[] | select(.data_inici == "2027-01-04")) | {proposit: .proposit}')
ex("Qui comença al febrer?","qui:s",[x],'first(.proposits_fixats[] | select(.data_inici >= "2027-02-01" and .data_inici <= "2027-02-28")) | {qui: .qui}')
ex("Quants propòsits es van complir la setmana passada?","total:i",[y],'{total: ([.proposits_complerts[] | select(.data_assolit >= "2026-12-21" and .data_assolit <= "2026-12-27")] | length)}')
ex("Quants propòsits ha complert la Núria i quin esforç mitjà tenen?","total:i,esforc:n",[y],'{total: ([.proposits_complerts[] | select((.qui | ascii_downcase) == "núria")] | length), esforc: ([.proposits_complerts[] | select((.qui | ascii_downcase) == "núria") | .esforc] | add / length)}')
ex("Quants propòsits té pendents l'Àngel i quants n'ha complert?","pendents:i,complerts:i",[x,y],'{pendents: ([.proposits_fixats[] | select((.qui | ascii_downcase) == "àngel")] | length), complerts: ([.proposits_complerts[] | select((.qui | ascii_downcase) == "àngel")] | length)}')
ex("Quant pesa l'Òscar?","pes_kg:n",[],None)
json.dump({"date":D,"tools":tools,"examples":EX},open("t37.json","w"),ensure_ascii=False,indent=1)
print(len(EX))
