import json, subprocess, sys
DATE = "2026-12-03"
def rec(keys, rows): return [dict(zip(keys, r)) for r in rows]

FAC = rec("client concepte euros data_emissio data_venciment cobrada".split(), [
 ("Cal Rovira","Disseny web",850,"2026-10-28","2026-11-27",True),
 ("Forn Mas","Logotip",420,"2026-11-05","2026-12-05",False),
 ("Cal Rovira","Manteniment mensual",120,"2026-11-30","2026-12-30",False),
 ("Escola Vila Nova","Fotografies",600,"2026-11-12","2026-12-12",False),
 ("Ceràmiques Puig","Catàleg",1300,"2026-11-18","2026-12-18",False),
 ("Forn Mas","Cartells nadal",280,"2026-12-01","2026-12-31",False),
 ("Escola Vila Nova","Web curs",950,"2026-10-30","2026-11-29",True),
 ("Ceràmiques Puig","Fotos producte",540,"2026-11-26","2026-12-26",False),
 ("Marta Soler","Traducció",360,"2026-12-02","2027-01-01",False),
 ("Cal Rovira","Banner",150,"2026-11-23","2026-12-23",True)])
REU = rec("client data hora lloc assistents durada_minuts".split(), [
 ("Cal Rovira","2026-11-10","10:00","Cal Rovira, Vic",["Aina","Pau"],60),
 ("Forn Mas","2026-11-26","16:30","Cafeteria Plaça Major",["Aina"],45),
 ("Escola Vila Nova","2026-12-01","09:00","Escola Vila Nova",["Aina","Laia"],90),
 ("Ceràmiques Puig","2026-12-03","12:00","Videotrucada",["Aina","Jordi"],30),
 ("Forn Mas","2026-12-04","17:00","Forn Mas, Manresa",["Aina"],60),
 ("Cal Rovira","2026-12-09","11:30","Cal Rovira, Vic",["Aina","Pau","Anna"],75),
 ("Marta Soler","2026-12-10","18:00","Videotrucada",["Aina"],30),
 ("Escola Vila Nova","2026-12-15","09:30","Escola Vila Nova",["Aina","Laia","Pere"],120),
 ("Ceràmiques Puig","2026-12-22","10:00","Taller Puig, Sant Cugat",["Aina","Jordi"],90),
 ("Forn Mas","2027-01-07","16:00","Cafeteria Plaça Major",["Aina","Núria"],45)])
HOR = rec("projecte data hores qui tasca facturable".split(), [
 ("Forn Mas","2026-11-16",6,"Aina","Logotip",True),
 ("Escola Vila Nova","2026-11-18",3,"Pau","Fotografia",True),
 ("Cal Rovira","2026-11-24",3.5,"Aina","Disseny pàgines",True),
 ("Forn Mas","2026-11-25",2,"Aina","Cartells",True),
 ("Escola Vila Nova","2026-11-26",4,"Pau","Maquetació web",True),
 ("Ceràmiques Puig","2026-11-27",5.5,"Aina","Retoc de fotos",True),
 ("Cal Rovira","2026-11-30",1.5,"Pau","Reunió i correus",False),
 ("Forn Mas","2026-12-01",3,"Aina","Cartells nadal",True),
 ("Escola Vila Nova","2026-12-02",2.5,"Pau","Correccions",True),
 ("Ceràmiques Puig","2026-12-02",4,"Aina","Catàleg",True),
 ("Marta Soler","2026-12-03",1,"Aina","Revisió traducció",True),
 ("Cal Rovira","2026-12-03",2,"Pau","Manteniment web",False)])
MAT = rec("article quantitat minim proveidor preu_unitat ultima_compra".split(), [
 ("Bolígrafs blaus",24,10,"Papereria Serra",0.5,"2026-11-10"),
 ("Paper A4",3,5,"Papereria Serra",4,"2026-10-28"),
 ("Grapes",2,3,"Suministres Vic",1.5,"2026-10-30"),
 ("Arxivadors",12,8,"Suministres Vic",1,"2026-11-15"),
 ("Tòner impressora",1,1,"Tecnoprint",62,"2026-11-02"),
 ("Post-its",6,4,"Papereria Serra",2,"2026-11-20"),
 ("Retoladors fluorescents",4,6,"Suministres Vic",3.5,"2026-11-25"),
 ("Cinta adhesiva",5,3,"Tecnoprint",1.5,"2026-12-01"),
 ("Carpetes d'anelles",7,5,"Papereria Serra",2.5,"2026-11-18"),
 ("Llapis",18,12,"Papereria Serra",0.25,"2026-12-02")])
SUB = rec("servei euros_mes qui_paga comparteixen proper_cobrament cobrament_automatic".split(), [
 ("Netflix",12.5,"Laia",["Laia","Pol","Mireia"],"2026-12-08",True),
 ("Spotify Família",17.5,"Pol",["Pol","Laia","Mireia","Arnau"],"2026-12-15",True),
 ("Disney+",9,"Mireia",["Mireia","Arnau"],"2026-12-20",True),
 ("iCloud",2.5,"Arnau",["Arnau","Laia"],"2026-12-03",True),
 ("Dropbox",10,"Laia",["Laia","Pol"],"2026-12-30",False),
 ("Canva",11,"Pol",["Pol","Mireia"],"2026-12-06",True),
 ("HBO Max",9.5,"Arnau",["Arnau","Mireia","Pol"],"2026-12-04",False),
 ("Gestor de contrasenyes",4,"Mireia",["Mireia","Laia","Pol","Arnau"],"2026-12-24",True),
 ("YouTube Premium",14,"Laia",["Laia","Pol"],"2026-12-28",True)])
OBJ = rec("objectiu meta_euros estalviat_euros qui_ho_porta data_limit aportacio_mensual".split(), [
 ("Viatge a Madeira",1800,1250,"Laia","2027-01-10",150),
 ("Regal de Nadal per l'àvia",150,120,"Mireia","2026-12-20",10),
 ("Bicicleta elèctrica",1200,480,"Pol","2027-01-05",80),
 ("Fons d'emergència",3000,2750,"Laia","2026-12-31",100),
 ("Sopar de Cap d'Any",240,240,"Arnau","2026-12-15",0),
 ("Nou ordinador",900,610,"Arnau","2026-12-12",70),
 ("Entrades del concert",180,90,"Mireia","2026-12-08",30),
 ("Excursió a Andorra",400,150,"Pol","2026-12-24",25)])
T = {"factures_clients":FAC,"reunions_clients":REU,"hores_registrades":HOR,"material_oficina":MAT,
     "subscripcions_compartides":SUB,"objectius_estalvi":OBJ}

EX = []  # (question, props, queries, filter, expected)
def add(tab, rows):
    for q, props, f, x in rows:
        EX.append((q, props, [tab] if f else [], f.replace("§", "."+tab) if f else None, x))
def addx(q, props, qs, f, x): EX.append((q, props, qs, f, x))
s,n,i,b,a,d = "s","n","i","b","a","d"
def P(**k): return k
def sm(tab, fn, key): return sum(r[key] for r in T[tab] if fn(r))
def cnt(tab, fn): return sum(1 for r in T[tab] if fn(r))
def col(tab, fn, key): return [r[key] for r in T[tab] if fn(r)]

# ---------- T1
f = "factures_clients"
add(f, [
("Quant va costar el logotip del forn?", P(euros=n), r'first(§[] | select(.concepte | ascii_downcase | contains("logotip"))) | {euros: .euros}', {"euros":420}),
("Ja ha pagat l'escola la factura de les fotografies?", P(cobrada=b), r'first(§[] | select(.concepte | ascii_downcase | contains("fotografies"))) | {cobrada: .cobrada}', {"cobrada":False}),
("Quan vencia la factura del catàleg?", P(venciment=d), r'first(§[] | select(.concepte | ascii_downcase | contains("catàleg"))) | {venciment: .data_venciment}', {"venciment":"2026-12-18"}),
("De què era la factura del 2 de desembre?", P(descripcio=s), r'first(§[] | select(.data_emissio == "2026-12-02")) | {descripcio: .concepte}', {"descripcio":"Traducció"}),
("A qui vaig facturar la traducció?", P(client=s), r'first(§[] | select(.concepte | ascii_downcase | contains("traducció"))) | {client: .client}', {"client":"Marta Soler"}),
("Quin dia vaig fer la factura del manteniment?", P(dia=d), r'first(§[] | select(.concepte | ascii_downcase | contains("manteniment"))) | {dia: .data_emissio}', {"dia":"2026-11-30"}),
("Quant em deu la Marta Soler?", P(euros=n), r'first(§[] | select((.client | ascii_downcase) == "marta soler")) | {euros: .euros}', {"euros":360}),
("Quantes factures he fet en total?", P(total=i), r'{total: (§ | length)}', {"total":10}),
("Quantes factures falten per cobrar?", P(total=i), r'{total: ([§[] | select(.cobrada | not)] | length)}', {"total":7}),
("Quantes factures té el Cal Rovira?", P(total=i), r'{total: ([§[] | select((.client | ascii_downcase) == "cal rovira")] | length)}', {"total":3}),
("Quantes factures ja estan cobrades?", P(total=i), r'{total: ([§[] | select(.cobrada)] | length)}', {"total":3}),
("Quants diners tinc pendents de cobrar?", P(euros=n), r'{euros: (([§[] | select(.cobrada | not) | .euros] | add) // 0)}', {"euros":3620}),
("Quant he facturat a Ceràmiques Puig?", P(euros=n), r'{euros: (([§[] | select((.client | ascii_downcase) == "ceràmiques puig") | .euros] | add) // 0)}', {"euros":1840}),
("Quant val de mitjana una factura meva?", P(euros=n), r'{euros: ([§[] | .euros] | add / length)}', {"euros":557}),
("Quant he cobrat fins ara?", P(euros=n), r'{euros: (([§[] | select(.cobrada) | .euros] | add) // 0)}', {"euros":1950}),
("Quins clients encara no m'han pagat?", P(clients=a), r'{clients: ([§[] | select(.cobrada | not) | .client] | unique)}', {"clients":["Cal Rovira","Ceràmiques Puig","Escola Vila Nova","Forn Mas","Marta Soler"]}),
("Quines factures passen de 500 euros?", P(conceptes=a), r'{conceptes: [§[] | select(.euros > 500) | .concepte]}', {"conceptes":["Disseny web","Fotografies","Catàleg","Web curs","Fotos producte"]}),
("Què he fet pel Forn Mas?", P(conceptes=a), r'{conceptes: [§[] | select((.client | ascii_downcase) == "forn mas") | .concepte]}', {"conceptes":["Logotip","Cartells nadal"]}),
("Quines factures sense cobrar vencen abans del 20 de desembre?", P(conceptes=a), r'{conceptes: [§[] | select((.cobrada | not) and .data_venciment < "2026-12-20") | .concepte]}', {"conceptes":["Logotip","Fotografies","Catàleg"]}),
("Quina és la factura més grossa que he fet?", P(concepte=s, euros=n), r'§ | max_by(.euros) | {concepte: .concepte, euros: .euros}', {"concepte":"Catàleg","euros":1300}),
("Quina va ser l'última factura que vaig emetre?", P(client=s, concepte=s), r'[§[] | select(.data_emissio <= "2026-12-03")] | max_by(.data_emissio) | {client: .client, concepte: .concepte}', {"client":"Marta Soler","concepte":"Traducció"}),
("Quina és la propera factura que vencerà?", P(client=s, data=d), r'[§[] | select(.data_venciment >= "2026-12-03")] | min_by(.data_venciment) | {client: .client, data: .data_venciment}', {"client":"Forn Mas","data":"2026-12-05"}),
("Quant he facturat aquest mes?", P(euros=n), r'{euros: (([§[] | select(.data_emissio >= "2026-12-01" and .data_emissio <= "2026-12-31") | .euros] | add) // 0)}', {"euros":640}),
("Quantes factures vencen la setmana que ve?", P(total=i), r'{total: ([§[] | select(.data_venciment >= "2026-12-07" and .data_venciment <= "2026-12-13")] | length)}', {"total":1}),
("De què he fet factura aquests últims 7 dies?", P(conceptes=a), r'{conceptes: [§[] | select(.data_emissio >= "2026-11-27" and .data_emissio <= "2026-12-03") | .concepte]}', {"conceptes":["Manteniment mensual","Cartells nadal","Traducció"]}),
("Quant vaig facturar la setmana passada?", P(euros=n), r'{euros: (([§[] | select(.data_emissio >= "2026-11-23" and .data_emissio <= "2026-11-29") | .euros] | add) // 0)}', {"euros":690}),
("Quantes factures em queden per cobrar i quant sumen?", P(total=i, euros=n), r'{total: ([§[] | select(.cobrada | not)] | length), euros: (([§[] | select(.cobrada | not) | .euros] | add) // 0)}', {"total":7,"euros":3620}),
("Quina és la factura més petita i a qui?", P(client=s, euros=n), r'§ | min_by(.euros) | {client: .client, euros: .euros}', {"client":"Cal Rovira","euros":120}),
("Quin IVA he pagat aquest any?", P(iva=n), None, None)])
addx("Quan he quedat amb el Forn Mas la propera vegada i quant em deuen?", P(data=d, euros=n), ["reunions_clients","factures_clients"],
 r'{data: ([.reunions_clients[] | select((.client | ascii_downcase) == "forn mas" and .data >= "2026-12-03")] | min_by(.data) | .data), euros: (([.factures_clients[] | select((.client | ascii_downcase) == "forn mas" and (.cobrada | not)) | .euros] | add) // 0)}', {"data":"2026-12-04","euros":700})

# ---------- T2
f = "reunions_clients"
add(f, [
("Quant dura la reunió de demà?", P(minuts=i), r'first(§[] | select(.data == "2026-12-04")) | {minuts: .durada_minuts}', {"minuts":60}),
("On he d'anar el 22 de desembre?", P(lloc=s), r'first(§[] | select(.data == "2026-12-22")) | {lloc: .lloc}', {"lloc":"Taller Puig, Sant Cugat"}),
("Qui vindrà a la reunió de l'escola del 15 de desembre?", P(persones=a), r'first(§[] | select(.data == "2026-12-15")) | {persones: .assistents}', {"persones":["Aina","Laia","Pere"]}),
("A quina hora toca el dia 9?", P(hora=s), r'first(§[] | select(.data == "2026-12-09")) | {hora: .hora}', {"hora":"11:30"}),
("Amb qui he quedat el 10 de desembre?", P(client=s), r'first(§[] | select(.data == "2026-12-10")) | {client: .client}', {"client":"Marta Soler"}),
("A quina hora vaig veure el forn el 26 de novembre?", P(hora=s), r'first(§[] | select(.data == "2026-11-26")) | {hora: .hora}', {"hora":"16:30"}),
("On és la trobada del 7 de gener?", P(lloc=s), r'first(§[] | select(.data == "2027-01-07")) | {lloc: .lloc}', {"lloc":"Cafeteria Plaça Major"}),
("Quantes reunions tinc apuntades?", P(total=i), r'{total: (§ | length)}', {"total":10}),
("Quantes reunions són per videotrucada?", P(total=i), r'{total: ([§[] | select(.lloc | ascii_downcase | contains("videotrucada"))] | length)}', {"total":2}),
("Quantes vegades he quedat amb el Forn Mas?", P(total=i), r'{total: ([§[] | select((.client | ascii_downcase) == "forn mas")] | length)}', {"total":3}),
("Quantes reunions hi ha a Vic?", P(total=i), r'{total: ([§[] | select(.lloc | ascii_downcase | contains("vic"))] | length)}', {"total":2}),
("Quants minuts he passat reunit amb Cal Rovira?", P(minuts=i), r'{minuts: (([§[] | select((.client | ascii_downcase) == "cal rovira") | .durada_minuts] | add) // 0)}', {"minuts":135}),
("Quant dura de mitjana una reunió?", P(minuts=n), r'{minuts: ([§[] | .durada_minuts] | add / length)}', {"minuts":64.5}),
("Quants minuts sumen les reunions amb Ceràmiques Puig?", P(minuts=i), r'{minuts: (([§[] | select((.client | ascii_downcase) == "ceràmiques puig") | .durada_minuts] | add) // 0)}', {"minuts":120}),
("Quant temps ens prenem en total amb l'escola?", P(minuts=i), r'{minuts: (([§[] | select((.client | ascii_downcase) == "escola vila nova") | .durada_minuts] | add) // 0)}', {"minuts":210}),
("Quins dies he de veure l'escola?", P(dies=a), r'{dies: [§[] | select((.client | ascii_downcase) == "escola vila nova") | .data]}', {"dies":["2026-12-01","2026-12-15"]}),
("On quedem normalment amb els clients?", P(llocs=a), r'{llocs: ([§[] | .lloc] | unique)}', {"llocs":sorted({r["lloc"] for r in REU})}),
("Quins dies hi serà la Laia?", P(dies=a), r'{dies: [§[] | select(any(.assistents[]; ascii_downcase == "laia")) | .data]}', {"dies":["2026-12-01","2026-12-15"]}),
("Amb quins clients tinc reunions de més d'una hora?", P(clients=a), r'{clients: ([§[] | select(.durada_minuts > 60) | .client] | unique)}', {"clients":["Cal Rovira","Ceràmiques Puig","Escola Vila Nova"]}),
("Quina és la reunió que més s'allarga?", P(client=s, data=d), r'§ | max_by(.durada_minuts) | {client: .client, data: .data}', {"client":"Escola Vila Nova","data":"2026-12-15"}),
("Amb qui és la propera reunió i a quina hora?", P(client=s, hora=s), r'[§[] | select(.data >= "2026-12-03")] | min_by(.data) | {client: .client, hora: .hora}', {"client":"Ceràmiques Puig","hora":"12:00"}),
("Quan va ser l'última vegada que vam veure el Forn Mas i on?", P(data=d, lloc=s), r'[§[] | select((.client | ascii_downcase) == "forn mas" and .data <= "2026-12-03")] | max_by(.data) | {data: .data, lloc: .lloc}', {"data":"2026-11-26","lloc":"Cafeteria Plaça Major"}),
("Quantes reunions tinc aquesta setmana?", P(total=i), r'{total: ([§[] | select(.data >= "2026-11-30" and .data <= "2026-12-06")] | length)}', {"total":3}),
("Qui veig la setmana que ve?", P(clients=a), r'{clients: [§[] | select(.data >= "2026-12-07" and .data <= "2026-12-13") | .client]}', {"clients":["Cal Rovira","Marta Soler"]}),
("Amb qui he quedat avui?", P(client=s), r'first(§[] | select(.data == "2026-12-03")) | {client: .client}', {"client":"Ceràmiques Puig"}),
("Quantes reunions tindré aquest mes?", P(total=i), r'{total: ([§[] | select(.data >= "2026-12-01" and .data <= "2026-12-31")] | length)}', {"total":7}),
("Quantes reunions hi ha i quants minuts són en total?", P(total=i, minuts=i), r'{total: (§ | length), minuts: (([§[] | .durada_minuts] | add) // 0)}', {"total":10,"minuts":645}),
("On i a quina hora he d'anar demà?", P(lloc=s, hora=s), r'first(§[] | select(.data == "2026-12-04")) | {lloc: .lloc, hora: .hora}', {"lloc":"Forn Mas, Manresa","hora":"17:00"}),
("De què parlarem a la reunió de demà?", P(tema=s), None, None)])
addx("Quant em deu la Ceràmiques Puig i quina és la propera reunió amb ells?", P(euros=n, data=d), ["factures_clients","reunions_clients"],
 r'{euros: (([.factures_clients[] | select((.client | ascii_downcase) == "ceràmiques puig" and (.cobrada | not)) | .euros] | add) // 0), data: ([.reunions_clients[] | select((.client | ascii_downcase) == "ceràmiques puig" and .data > "2026-12-03")] | min_by(.data) | .data)}', {"euros":1840,"data":"2026-12-22"})

# ---------- T3
f = "hores_registrades"
add(f, [
("Quantes hores vaig dedicar al catàleg?", P(hores=n), r'first(§[] | select(.tasca | ascii_downcase | contains("catàleg"))) | {hores: .hores}', {"hores":4}),
("Qui va fer les correccions de l'escola?", P(qui=s), r'first(§[] | select(.tasca | ascii_downcase | contains("correccions"))) | {qui: .qui}', {"qui":"Pau"}),
("En quin projecte vam treballar el 26 de novembre?", P(projecte=s), r'first(§[] | select(.data == "2026-11-26")) | {projecte: .projecte}', {"projecte":"Escola Vila Nova"}),
("El manteniment web es pot cobrar al client?", P(facturable=b), r'first(§[] | select(.tasca | ascii_downcase | contains("manteniment"))) | {facturable: .facturable}', {"facturable":False}),
("Quin dia vaig fer el logotip?", P(dia=d), r'first(§[] | select(.tasca | ascii_downcase | contains("logotip"))) | {dia: .data}', {"dia":"2026-11-16"}),
("Qui s'ha encarregat de revisar la traducció?", P(qui=s), r'first(§[] | select(.tasca | ascii_downcase | contains("traducció"))) | {qui: .qui}', {"qui":"Aina"}),
("Quant vam tardar a fer els cartells de Nadal?", P(hores=n), r'first(§[] | select(.tasca | ascii_downcase | contains("cartells nadal"))) | {hores: .hores}', {"hores":3}),
("Quantes vegades hem apuntat hores?", P(total=i), r'{total: (§ | length)}', {"total":12}),
("Quantes sessions ha fet el Pau?", P(total=i), r'{total: ([§[] | select((.qui | ascii_downcase) == "pau")] | length)}', {"total":5}),
("Quantes sessions no es poden cobrar?", P(total=i), r'{total: ([§[] | select(.facturable | not)] | length)}', {"total":2}),
("Quants dies diferents hem treballat?", P(total=i), r'{total: ([§[] | .data] | unique | length)}', {"total":10}),
("Quantes hores porta l'Aina?", P(hores=n), r'{hores: (([§[] | select((.qui | ascii_downcase) == "aina") | .hores] | add) // 0)}', {"hores":25}),
("Quantes hores he fet per Cal Rovira?", P(hores=n), r'{hores: (([§[] | select((.projecte | ascii_downcase) == "cal rovira") | .hores] | add) // 0)}', {"hores":7}),
("Quantes hores hem perdut en feina que no es cobra?", P(hores=n), r'{hores: (([§[] | select(.facturable | not) | .hores] | add) // 0)}', {"hores":3.5}),
("Quantes hores fa de mitjana el Pau cada vegada?", P(hores=n), r'{hores: ([§[] | select((.qui | ascii_downcase) == "pau") | .hores] | add / length)}', {"hores":2.6}),
("Per a quins clients hem treballat?", P(clients=a), r'{clients: ([§[] | .projecte] | unique)}', {"clients":["Cal Rovira","Ceràmiques Puig","Escola Vila Nova","Forn Mas","Marta Soler"]}),
("Què ha fet el Pau?", P(tasques=a), r'{tasques: [§[] | select((.qui | ascii_downcase) == "pau") | .tasca]}', {"tasques":["Fotografia","Maquetació web","Reunió i correus","Correccions","Manteniment web"]}),
("Quines feines han portat 4 hores o més?", P(tasques=a), r'{tasques: [§[] | select(.hores >= 4) | .tasca]}', {"tasques":["Logotip","Maquetació web","Retoc de fotos","Catàleg"]}),
("Quins projectes tenen hores sense cobrar?", P(projectes=a), r'{projectes: ([§[] | select(.facturable | not) | .projecte] | unique)}', {"projectes":["Cal Rovira"]}),
("Quina ha estat la sessió més llarga?", P(projecte=s, hores=n), r'§ | max_by(.hores) | {projecte: .projecte, hores: .hores}', {"projecte":"Forn Mas","hores":6}),
("I la més curta, què era?", P(projecte=s, tasca=s), r'§ | min_by(.hores) | {projecte: .projecte, tasca: .tasca}', {"projecte":"Marta Soler","tasca":"Revisió traducció"}),
("Què és l'últim que va fer l'Aina?", P(tasca=s), r'[§[] | select((.qui | ascii_downcase) == "aina" and .data <= "2026-12-03")] | max_by(.data) | {tasca: .tasca}', {"tasca":"Revisió traducció"}),
("Quantes hores portem aquesta setmana?", P(hores=n), r'{hores: (([§[] | select(.data >= "2026-11-30" and .data <= "2026-12-06") | .hores] | add) // 0)}', {"hores":14}),
("Quantes hores vam fer ahir?", P(hores=n), r'{hores: (([§[] | select(.data == "2026-12-02") | .hores] | add) // 0)}', {"hores":6.5}),
("Què s'ha treballat avui?", P(tasques=a), r'{tasques: [§[] | select(.data == "2026-12-03") | .tasca]}', {"tasques":["Revisió traducció","Manteniment web"]}),
("Quantes hores vam fer la setmana passada?", P(hores=n), r'{hores: (([§[] | select(.data >= "2026-11-23" and .data <= "2026-11-29") | .hores] | add) // 0)}', {"hores":15}),
("Quantes hores portem en total i quantes es poden cobrar?", P(total=n, facturables=n), r'{total: (([§[] | .hores] | add) // 0), facturables: (([§[] | select(.facturable) | .hores] | add) // 0)}', {"total":38,"facturables":34.5}),
("Quant ha fet l'Aina i quant el Pau?", P(aina=n, pau=n), r'{aina: (([§[] | select((.qui | ascii_downcase) == "aina") | .hores] | add) // 0), pau: (([§[] | select((.qui | ascii_downcase) == "pau") | .hores] | add) // 0)}', {"aina":25,"pau":13}),
("Quant cobro per hora?", P(euros=n), None, None)])
addx("Quantes hores he fet per a Ceràmiques Puig i quant els he facturat?", P(hores=n, euros=n), ["hores_registrades","factures_clients"],
 r'{hores: (([.hores_registrades[] | select((.projecte | ascii_downcase) == "ceràmiques puig") | .hores] | add) // 0), euros: (([.factures_clients[] | select((.client | ascii_downcase) == "ceràmiques puig") | .euros] | add) // 0)}', {"hores":9.5,"euros":1840})

# ---------- T4
f = "material_oficina"
add(f, [
("Quants bolígrafs ens queden?", P(quantitat=i), r'first(§[] | select(.article | ascii_downcase | contains("bolígraf"))) | {quantitat: .quantitat}', {"quantitat":24}),
("Qui ens ven el tòner?", P(proveidor=s), r'first(§[] | select(.article | ascii_downcase | contains("tòner"))) | {proveidor: .proveidor}', {"proveidor":"Tecnoprint"}),
("Quan vam comprar paper l'última vegada?", P(data=d), r'first(§[] | select(.article | ascii_downcase | contains("paper"))) | {data: .ultima_compra}', {"data":"2026-10-28"}),
("Quant costen les grapes?", P(euros=n), r'first(§[] | select(.article | ascii_downcase | contains("grapes"))) | {euros: .preu_unitat}', {"euros":1.5}),
("A qui comprem els post-its?", P(proveidor=s), r'first(§[] | select(.article | ascii_downcase | contains("post-it"))) | {proveidor: .proveidor}', {"proveidor":"Papereria Serra"}),
("Quants llapis n'hem de tenir com a mínim?", P(minim=i), r'first(§[] | select(.article | ascii_downcase | contains("llapis"))) | {minim: .minim}', {"minim":12}),
("Quan van arribar les carpetes?", P(data=d), r'first(§[] | select(.article | ascii_downcase | contains("carpetes"))) | {data: .ultima_compra}', {"data":"2026-11-18"}),
("Quantes coses diferents tenim controlades?", P(total=i), r'{total: (§ | length)}', {"total":10}),
("Quantes coses ens falten per reposar?", P(total=i), r'{total: ([§[] | select(.quantitat < .minim)] | length)}', {"total":3}),
("Quantes coses venen de la Papereria Serra?", P(total=i), r'{total: ([§[] | select((.proveidor | ascii_downcase) == "papereria serra")] | length)}', {"total":5}),
("Quants articles ens porta Tecnoprint?", P(total=i), r'{total: ([§[] | select((.proveidor | ascii_downcase) == "tecnoprint")] | length)}', {"total":2}),
("Quantes unitats tenim en total?", P(unitats=i), r'{unitats: (([§[] | .quantitat] | add) // 0)}', {"unitats":82}),
("Quant costaria comprar una unitat de tot el que falta?", P(euros=n), r'{euros: (([§[] | select(.quantitat < .minim) | .preu_unitat] | add) // 0)}', {"euros":9}),
("Quin és el preu mitjà del que tenim?", P(euros=n), r'{euros: ([§[] | .preu_unitat] | add / length)}', {"euros":7.875}),
("Quantes unitats tenim del que ens porta Suministres Vic?", P(unitats=i), r'{unitats: (([§[] | select((.proveidor | ascii_downcase) == "suministres vic") | .quantitat] | add) // 0)}', {"unitats":18}),
("Què hem de comprar?", P(articles=a), r'{articles: [§[] | select(.quantitat < .minim) | .article]}', {"articles":["Paper A4","Grapes","Retoladors fluorescents"]}),
("Què ens porta la Papereria Serra?", P(articles=a), r'{articles: [§[] | select((.proveidor | ascii_downcase) == "papereria serra") | .article]}', {"articles":["Bolígrafs blaus","Paper A4","Post-its","Carpetes d'anelles","Llapis"]}),
("Què no hem comprat des d'abans de novembre?", P(articles=a), r'{articles: [§[] | select(.ultima_compra < "2026-11-01") | .article]}', {"articles":["Paper A4","Grapes"]}),
("Quines coses valen més de 3 euros?", P(articles=a), r'{articles: [§[] | select(.preu_unitat > 3) | .article]}', {"articles":["Paper A4","Tòner impressora","Retoladors fluorescents"]}),
("Què és el més car de tot?", P(article=s, euros=n), r'§ | max_by(.preu_unitat) | {article: .article, euros: .preu_unitat}', {"article":"Tòner impressora","euros":62}),
("De què en tenim més?", P(article=s, quantitat=i), r'§ | max_by(.quantitat) | {article: .article, quantitat: .quantitat}', {"article":"Bolígrafs blaus","quantitat":24}),
("Què és l'última cosa que hem comprat?", P(article=s), r'[§[] | select(.ultima_compra <= "2026-12-03")] | max_by(.ultima_compra) | {article: .article}', {"article":"Llapis"}),
("Què es va comprar ahir?", P(articles=a), r'{articles: [§[] | select(.ultima_compra == "2026-12-02") | .article]}', {"articles":["Llapis"]}),
("Quantes compres hem fet aquest mes?", P(total=i), r'{total: ([§[] | select(.ultima_compra >= "2026-12-01" and .ultima_compra <= "2026-12-31")] | length)}', {"total":2}),
("Què vam comprar la setmana passada?", P(articles=a), r'{articles: [§[] | select(.ultima_compra >= "2026-11-23" and .ultima_compra <= "2026-11-29") | .article]}', {"articles":["Retoladors fluorescents"]}),
("Què ha entrat aquesta setmana?", P(articles=a), r'{articles: [§[] | select(.ultima_compra >= "2026-11-30" and .ultima_compra <= "2026-12-06") | .article]}', {"articles":["Cinta adhesiva","Llapis"]}),
("Quants retoladors fluorescents tenim i quants n'hi ha d'haver com a mínim?", P(quantitat=i, minim=i), r'first(§[] | select(.article | ascii_downcase | contains("retoladors"))) | {quantitat: .quantitat, minim: .minim}', {"quantitat":4,"minim":6}),
("Quantes coses falten i quines són?", P(total=i, articles=a), r'{total: ([§[] | select(.quantitat < .minim)] | length), articles: [§[] | select(.quantitat < .minim) | .article]}', {"total":3,"articles":["Paper A4","Grapes","Retoladors fluorescents"]}),
("Quantes caixes de bolígrafs vam comprar l'any passat?", P(caixes=i), None, None)])
addx("Quantes coses hem de reposar i quant paguem al mes en subscripcions?", P(total=i, euros=n), ["material_oficina","subscripcions_compartides"],
 r'{total: ([.material_oficina[] | select(.quantitat < .minim)] | length), euros: (([.subscripcions_compartides[] | .euros_mes] | add) // 0)}', {"total":3,"euros":90})

# ---------- T5
f = "subscripcions_compartides"
add(f, [
("Quant costa el Netflix al mes?", P(euros=n), r'first(§[] | select(.servei | ascii_downcase | contains("netflix"))) | {euros: .euros_mes}', {"euros":12.5}),
("Qui paga l'Spotify?", P(qui=s), r'first(§[] | select(.servei | ascii_downcase | contains("spotify"))) | {qui: .qui_paga}', {"qui":"Pol"}),
("Quan es cobra el Disney?", P(data=d), r'first(§[] | select(.servei | ascii_downcase | contains("disney"))) | {data: .proper_cobrament}', {"data":"2026-12-20"}),
("Qui hi ha al Dropbox?", P(persones=a), r'first(§[] | select(.servei | ascii_downcase | contains("dropbox"))) | {persones: .comparteixen}', {"persones":["Laia","Pol"]}),
("El HBO es cobra sol?", P(automatic=b), r'first(§[] | select(.servei | ascii_downcase | contains("hbo"))) | {automatic: .cobrament_automatic}', {"automatic":False}),
("Quan toca pagar el YouTube?", P(data=d), r'first(§[] | select(.servei | ascii_downcase | contains("youtube"))) | {data: .proper_cobrament}', {"data":"2026-12-28"}),
("Qui paga el gestor de contrasenyes?", P(qui=s), r'first(§[] | select(.servei | ascii_downcase | contains("contrasenyes"))) | {qui: .qui_paga}', {"qui":"Mireia"}),
("Quantes subscripcions tenim?", P(total=i), r'{total: (§ | length)}', {"total":9}),
("Quantes en paga la Laia?", P(total=i), r'{total: ([§[] | select((.qui_paga | ascii_downcase) == "laia")] | length)}', {"total":3}),
("Quantes no es paguen soles?", P(total=i), r'{total: ([§[] | select(.cobrament_automatic | not)] | length)}', {"total":2}),
("En quantes hi és el Pol?", P(total=i), r'{total: ([§[] | select(any(.comparteixen[]; ascii_downcase == "pol"))] | length)}', {"total":7}),
("Quant ens costen cada mes entre totes?", P(euros=n), r'{euros: (([§[] | .euros_mes] | add) // 0)}', {"euros":90}),
("Quant posa la Laia cada mes?", P(euros=n), r'{euros: (([§[] | select((.qui_paga | ascii_downcase) == "laia") | .euros_mes] | add) // 0)}', {"euros":36.5}),
("Quant val de mitjana una subscripció?", P(euros=n), r'{euros: ([§[] | .euros_mes] | add / length)}', {"euros":10}),
("Quant sumen les subscripcions on hi és la Mireia?", P(euros=n), r'{euros: (([§[] | select(any(.comparteixen[]; ascii_downcase == "mireia")) | .euros_mes] | add) // 0)}', {"euros":63.5}),
("Què paga el Pol?", P(serveis=a), r'{serveis: [§[] | select((.qui_paga | ascii_downcase) == "pol") | .servei]}', {"serveis":["Spotify Família","Canva"]}),
("Quines subscripcions passen de 10 euros?", P(serveis=a), r'{serveis: [§[] | select(.euros_mes > 10) | .servei]}', {"serveis":["Netflix","Spotify Família","Canva","YouTube Premium"]}),
("Qui s'encarrega de pagar alguna cosa?", P(persones=a), r'{persones: ([§[] | .qui_paga] | unique)}', {"persones":["Arnau","Laia","Mireia","Pol"]}),
("A quines subscripcions està apuntat l'Arnau?", P(serveis=a), r'{serveis: [§[] | select(any(.comparteixen[]; ascii_downcase == "arnau")) | .servei]}', {"serveis":["Spotify Família","Disney+","iCloud","HBO Max","Gestor de contrasenyes"]}),
("Quina és la subscripció més cara?", P(servei=s, euros=n), r'§ | max_by(.euros_mes) | {servei: .servei, euros: .euros_mes}', {"servei":"Spotify Família","euros":17.5}),
("I la més barata?", P(servei=s, euros=n), r'§ | min_by(.euros_mes) | {servei: .servei, euros: .euros_mes}', {"servei":"iCloud","euros":2.5}),
("Quina és la propera a cobrar-se?", P(servei=s, data=d), r'[§[] | select(.proper_cobrament >= "2026-12-03")] | min_by(.proper_cobrament) | {servei: .servei, data: .proper_cobrament}', {"servei":"iCloud","data":"2026-12-03"}),
("Què es cobra avui?", P(serveis=a), r'{serveis: [§[] | select(.proper_cobrament == "2026-12-03") | .servei]}', {"serveis":["iCloud"]}),
("Quant ens cobraran demà?", P(euros=n), r'{euros: (([§[] | select(.proper_cobrament == "2026-12-04") | .euros_mes] | add) // 0)}', {"euros":9.5}),
("Quantes subscripcions es cobren aquesta setmana?", P(total=i), r'{total: ([§[] | select(.proper_cobrament >= "2026-11-30" and .proper_cobrament <= "2026-12-06")] | length)}', {"total":3}),
("Què es cobrarà la setmana que ve?", P(serveis=a), r'{serveis: [§[] | select(.proper_cobrament >= "2026-12-07" and .proper_cobrament <= "2026-12-13") | .servei]}', {"serveis":["Netflix"]}),
("Quant paga la Laia i quantes subscripcions té?", P(euros=n, total=i), r'{euros: (([§[] | select((.qui_paga | ascii_downcase) == "laia") | .euros_mes] | add) // 0), total: ([§[] | select((.qui_paga | ascii_downcase) == "laia")] | length)}', {"euros":36.5,"total":3}),
("Quina és la més cara i qui la paga?", P(servei=s, qui=s), r'§ | max_by(.euros_mes) | {servei: .servei, qui: .qui_paga}', {"servei":"Spotify Família","qui":"Pol"}),
("Quant vam pagar de subscripcions el mes passat?", P(euros=n), None, None)])
addx("Quant paguem al mes en subscripcions i quant portem estalviat pel viatge a Madeira?", P(subscripcions=n, estalviat=n), ["subscripcions_compartides","objectius_estalvi"],
 r'{subscripcions: (([.subscripcions_compartides[] | .euros_mes] | add) // 0), estalviat: (first(.objectius_estalvi[] | select(.objectiu | ascii_downcase | contains("madeira"))) | .estalviat_euros)}', {"subscripcions":90,"estalviat":1250})

# ---------- T6
f = "objectius_estalvi"
add(f, [
("Quant portem estalviat per la bici?", P(euros=n), r'first(§[] | select(.objectiu | ascii_downcase | contains("bicicleta"))) | {euros: .estalviat_euros}', {"euros":480}),
("Quants diners cal arribar a tenir pel viatge a Madeira?", P(euros=n), r'first(§[] | select(.objectiu | ascii_downcase | contains("madeira"))) | {euros: .meta_euros}', {"euros":1800}),
("Qui porta el fons d'emergència?", P(qui=s), r'first(§[] | select(.objectiu | ascii_downcase | contains("emergència"))) | {qui: .qui_ho_porta}', {"qui":"Laia"}),
("Per quin dia ha d'estar l'ordinador?", P(data=d), r'first(§[] | select(.objectiu | ascii_downcase | contains("ordinador"))) | {data: .data_limit}', {"data":"2026-12-12"}),
("Quant s'hi posa cada mes per a l'excursió?", P(euros=n), r'first(§[] | select(.objectiu | ascii_downcase | contains("excursió"))) | {euros: .aportacio_mensual}', {"euros":25}),
("Ja tenim tots els diners del sopar de Cap d'Any?", P(complet=b), r'first(§[] | select(.objectiu | ascii_downcase | contains("sopar"))) | {complet: (.estalviat_euros >= .meta_euros)}', {"complet":True}),
("De qui és el regal de l'àvia?", P(qui=s), r'first(§[] | select(.objectiu | ascii_downcase | contains("àvia"))) | {qui: .qui_ho_porta}', {"qui":"Mireia"}),
("Quants objectius tenim?", P(total=i), r'{total: (§ | length)}', {"total":8}),
("Quants objectius du la Laia?", P(total=i), r'{total: ([§[] | select((.qui_ho_porta | ascii_downcase) == "laia")] | length)}', {"total":2}),
("Quants objectius ja s'han assolit?", P(total=i), r'{total: ([§[] | select(.estalviat_euros >= .meta_euros)] | length)}', {"total":1}),
("Quants objectius demanen més de 50 euros al mes?", P(total=i), r'{total: ([§[] | select(.aportacio_mensual > 50)] | length)}', {"total":4}),
("Quants diners tenim guardats entre tots?", P(euros=n), r'{euros: (([§[] | .estalviat_euros] | add) // 0)}', {"euros":5690}),
("Quant ha estalviat l'Arnau?", P(euros=n), r'{euros: (([§[] | select((.qui_ho_porta | ascii_downcase) == "arnau") | .estalviat_euros] | add) // 0)}', {"euros":850}),
("Quant val de mitjana el que volem aconseguir?", P(euros=n), r'{euros: ([§[] | .meta_euros] | add / length)}', {"euros":983.75}),
("Quant sumen les metes de la Laia?", P(euros=n), r'{euros: (([§[] | select((.qui_ho_porta | ascii_downcase) == "laia") | .meta_euros] | add) // 0)}', {"euros":4800}),
("Quant es posa cada mes en total?", P(euros=n), r'{euros: (([§[] | .aportacio_mensual] | add) // 0)}', {"euros":465}),
("Què du el Pol?", P(objectius=a), r'{objectius: [§[] | select((.qui_ho_porta | ascii_downcase) == "pol") | .objectiu]}', {"objectius":["Bicicleta elèctrica","Excursió a Andorra"]}),
("Quines coses són de més de mil euros?", P(objectius=a), r'{objectius: [§[] | select(.meta_euros > 1000) | .objectiu]}', {"objectius":["Viatge a Madeira","Bicicleta elèctrica","Fons d'emergència"]}),
("Què encara no arriba als 200 euros guardats?", P(objectius=a), r'{objectius: [§[] | select(.estalviat_euros < 200) | .objectiu]}', {"objectius":["Regal de Nadal per l'àvia","Entrades del concert","Excursió a Andorra"]}),
("Què s'allarga fins a l'any que ve?", P(objectius=a), r'{objectius: [§[] | select(.data_limit >= "2027-01-01") | .objectiu]}', {"objectius":["Viatge a Madeira","Bicicleta elèctrica"]}),
("Quin és l'objectiu més gran?", P(objectiu=s, meta=n), r'§ | max_by(.meta_euros) | {objectiu: .objectiu, meta: .meta_euros}', {"objectiu":"Fons d'emergència","meta":3000}),
("Quin és el que s'acaba primer?", P(objectiu=s, data=d), r'[§[] | select(.data_limit >= "2026-12-03")] | min_by(.data_limit) | {objectiu: .objectiu, data: .data_limit}', {"objectiu":"Entrades del concert","data":"2026-12-08"}),
("Quin objectiu té menys diners guardats?", P(objectiu=s, euros=n), r'§ | min_by(.estalviat_euros) | {objectiu: .objectiu, euros: .estalviat_euros}', {"objectiu":"Entrades del concert","euros":90}),
("Què s'ha de tenir llest la setmana que ve?", P(objectius=a), r'{objectius: [§[] | select(.data_limit >= "2026-12-07" and .data_limit <= "2026-12-13") | .objectiu]}', {"objectius":["Nou ordinador","Entrades del concert"]}),
("Quants objectius acaben aquest mes?", P(total=i), r'{total: ([§[] | select(.data_limit >= "2026-12-01" and .data_limit <= "2026-12-31")] | length)}', {"total":6}),
("Hi ha alguna cosa que s'hagi d'acabar aquesta setmana?", P(total=i), r'{total: ([§[] | select(.data_limit >= "2026-11-30" and .data_limit <= "2026-12-06")] | length)}', {"total":0}),
("Què ha de tenir el Pol abans que s'acabi el mes?", P(objectiu=s), r'first(§[] | select((.qui_ho_porta | ascii_downcase) == "pol" and .data_limit >= "2026-12-01" and .data_limit <= "2026-12-31")) | {objectiu: .objectiu}', {"objectiu":"Excursió a Andorra"}),
("Quant ha guardat la Laia i quants objectius porta?", P(euros=n, total=i), r'{euros: (([§[] | select((.qui_ho_porta | ascii_downcase) == "laia") | .estalviat_euros] | add) // 0), total: ([§[] | select((.qui_ho_porta | ascii_downcase) == "laia")] | length)}', {"euros":4000,"total":2}),
("Quin és el més car i quant en portem?", P(objectiu=s, euros=n), r'§ | max_by(.meta_euros) | {objectiu: .objectiu, euros: .estalviat_euros}', {"objectiu":"Fons d'emergència","euros":2750}),
("Quin interès ens dóna el banc pel fons d'emergència?", P(interes=n), None, None)])
addx("Quant ha estalviat la Laia i quant paga en subscripcions?", P(estalviat=n, subscripcions=n), ["objectius_estalvi","subscripcions_compartides"],
 r'{estalviat: (([.objectius_estalvi[] | select((.qui_ho_porta | ascii_downcase) == "laia") | .estalviat_euros] | add) // 0), subscripcions: (([.subscripcions_compartides[] | select((.qui_paga | ascii_downcase) == "laia") | .euros_mes] | add) // 0)}', {"estalviat":4000,"subscripcions":36.5})

# ---------- write + verify
def schema(props):
    out = {}
    for k, t in props.items():
        out[k] = {"type":"array","items":{"type":"string"}} if t=="a" else \
                 {"type":"string","description":"AAAA-MM-DD"} if t=="d" else \
                 {"type":{"s":"string","n":"number","i":"integer","b":"boolean"}[t]}
    return {"type":"object","properties":out,"required":list(props)}
def same(a, b):
    if isinstance(a, float) or isinstance(b, float):
        return abs(a-b) < 1e-9
    if isinstance(a, list): return len(a)==len(b) and all(same(x,y) for x,y in zip(a,b))
    if isinstance(a, dict): return a.keys()==b.keys() and all(same(a[k],b[k]) for k in a)
    return a == b
examples, dropped = [], 0
for q, props, qs, f, x in EX:
    ex = {"question": q, "schema": schema(props), "queries": qs, "filter": f}
    if f is None:
        examples.append(ex); continue
    inp = {k: T[k] for k in qs}
    p = subprocess.run(["jq","-c",f], input=json.dumps(inp), capture_output=True, text=True)
    ok = p.returncode == 0
    if ok:
        try:
            out = json.loads(p.stdout)
            ok = set(out) == set(props) and None not in out.values() and same(out, x)
        except Exception: ok = False
    if not ok:
        dropped += 1; print("FAIL", q, p.stderr.strip(), p.stdout.strip(), x, file=sys.stderr); continue
    examples.append(ex)
tools = [
 ("Factures de freelance", "factures_clients", "Torna les factures als clients, amb el client, el concepte, els euros, la data d'emissió, la data de venciment i si ja s'han cobrat.", FAC),
 ("Reunions amb clients", "reunions_clients", "Torna les reunions amb clients, amb el client, el dia, l'hora, el lloc, la gent que hi assisteix i la durada en minuts.", REU),
 ("Control d'hores", "hores_registrades", "Torna les hores apuntades, amb el projecte, el dia, les hores, qui les ha fetes, la tasca i si es poden facturar.", HOR),
 ("Material d'oficina", "material_oficina", "Torna el material d'oficina, amb l'article, la quantitat que en queda, el mínim que n'ha d'haver-hi, el proveïdor, el preu per unitat i la data de l'última compra.", MAT),
 ("Subscripcions compartides", "subscripcions_compartides", "Torna les subscripcions compartides, amb el servei, els euros al mes, qui les paga, amb qui es comparteixen, la data del proper cobrament i si es cobren soles.", SUB),
 ("Objectius d'estalvi", "objectius_estalvi", "Torna els objectius d'estalvi, amb l'objectiu, els euros que cal reunir, els euros ja estalviats, qui se n'encarrega, la data límit i l'aportació mensual.", OBJ)]
out = {"date":DATE,"tools":[{"name":t[0],"queries":[{"name":t[1],"description":t[2],"records":t[3]}]} for t in tools],"examples":examples}
json.dump(out, open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t09.json","w"), ensure_ascii=False, indent=1)
print("done", len(examples), "dropped", dropped)
