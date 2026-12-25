import json, subprocess
D="2027-04-21"
def rng(f,a,b): return f'.{f} >= "{a}" and .{f} <= "{b}"'
WK=("2027-04-19","2027-04-25"); NX=("2027-04-26","2027-05-02"); LW=("2027-04-12","2027-04-18")
MO=("2027-04-01","2027-04-30"); L7=("2027-04-15","2027-04-21")
def r(rows, keys):
    return [dict(zip(keys,x)) for x in rows]

can = r([
("2027-03-14","Marta","Pau",4,8,True),("2027-03-20","Laia","Júlia",3,9,True),
("2027-03-27","Marta","Pau",5,8,True),("2027-04-03","Joan","Martí",3,10,True),
("2027-04-10","Laia","Júlia",4,9,True),("2027-04-16","Marta","Pau",3,8,False),
("2027-04-20","Joan","Martí",2,10,False),("2027-04-21","Laia","Júlia",3,9,False),
("2027-04-24","Marta","Pau",5,8,False),("2027-04-30","Núria","Martí",4,10,False),
("2027-05-08","Núria","Júlia",6,10,False)],["data","cangur","infant","hores","euros_hora","pagat"])
vis = r([
("2027-03-13","Montse","matí",90,True),("2027-03-17","Jordi","tarda",60,False),
("2027-03-24","Anna","tarda",120,True),("2027-03-31","Montse","matí",75,True),
("2027-04-04","Pere","tarda",45,False),("2027-04-11","Anna","matí",100,True),
("2027-04-15","Jordi","nit",30,False),("2027-04-19","Montse","tarda",80,True),
("2027-04-21","Pere","matí",60,False),("2027-04-23","Anna","tarda",110,True),
("2027-04-25","Jordi","matí",60,False),("2027-04-28","Montse","nit",40,True)],
["data","visitant","franja","minuts","porta_menjar"])
vol = r([
("2027-03-15","Montse","Banc d'Aliments","classificar",3),("2027-03-22","Marta","Menjador Social","servir",4),
("2027-03-29","Ramon","Banc d'Aliments","descarregar",2),("2027-04-05","Marta","Menjador Social","cuinar",5),
("2027-04-12","Ramon","Casal de Gent Gran","acompanyar",3),("2027-04-17","Montse","Banc d'Aliments","classificar",4),
("2027-04-21","Elisabet","Menjador Social","servir",3),("2027-04-26","Ramon","Banc d'Aliments","descarregar",2),
("2027-05-03","Marta","Casal de Gent Gran","acompanyar",3),("2027-05-10","Elisabet","Menjador Social","cuinar",4)],
["data","voluntari","lloc","tasca","hores"])
sang = r([
("2027-03-16","Ajuntament","16:00",["Laia","Marc","Pere"],45,False),
("2027-03-30","Escola Pia","17:30",["Marc","Carla"],25,False),
("2027-04-08","Centre Cívic","10:00",["Laia","Carla","Jordi","Gemma"],30,False),
("2027-04-14","Mercat Municipal","11:00",["Pere"],20,True),
("2027-04-21","Ajuntament","16:00",["Laia","Jordi"],40,False),
("2027-04-28","Escola Pia","17:30",["Marc","Gemma","Pere","Carla"],25,False),
("2027-05-06","Centre Cívic","10:00",["Laia","Gemma"],30,True),
("2027-05-19","Mercat Municipal","11:00",["Jordi","Marc"],15,False)],
["data","lloc","hora","inscrits","places","urgent"])
idi = r([
("Laia","Hugo","francès","2027-04-14","2027-04-28",8),("Marc","Sofia","italià","2027-04-09","2027-04-23",5),
("Carla","Tom","anglès","2027-04-18","2027-04-25",12),("Jordi","Amina","àrab","2027-03-26","2027-04-22",3),
("Gemma","Lena","alemany","2027-04-20","2027-04-27",6),("Pere","Ivan","rus","2027-03-15","2027-05-05",2),
("Laia","Ana","portuguès","2027-04-11","2027-04-21",4),("Marc","Chen","xinès","2027-04-02","2027-05-02",7),
("Carla","Yuki","japonès","2027-04-21","2027-05-12",10)],
["persona","company","idioma","ultima_trobada","propera_trobada","sessions"])
cla = r([
("2027-03-15","Pau","matemàtiques","Marta",15,True),("2027-03-22","Júlia","anglès","Sergi",18,True),
("2027-03-29","Martí","matemàtiques","Neus",10,True),("2027-04-05","Pau","matemàtiques","Marta",15,True),
("2027-04-09","Júlia","anglès","Sergi",18,True),("2027-04-14","Martí","química","Neus",14,True),
("2027-04-19","Pau","física","Marta",15,True),("2027-04-21","Júlia","anglès","Sergi",18,False),
("2027-04-23","Martí","matemàtiques","Neus",12,False),("2027-04-27","Pau","matemàtiques","Marta",15,False),
("2027-05-04","Júlia","història","Neus",22,False),("2027-05-11","Martí","química","Neus",14,False)],
["data","alumne","assignatura","professor","euros","feta"])

DATA={"canguratges":can,"visites_avia":vis,"torns_voluntariat":vol,"jornades_sang":sang,"intercanvis_idiomes":idi,"classes_reforc":cla}
TY={"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},"a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
EX=[]
def E(q,props,qs,f):
    p={}
    for it in props.split(","):
        n,t=it.split(":"); p[n]=TY[t]
    EX.append({"question":q,"schema":{"type":"object","properties":p,"required":list(p)},"queries":qs if f else [],"filter":f})
def U(q,props): E(q,props,[],None)

# ---------- T1 canguratges
C=".canguratges"; c=["canguratges"]
def cg(n): return f'(.cangur | ascii_downcase) == "{n}"'
def ci(n): return f'(.infant | ascii_downcase) == "{n}"'
E("Quantes hores es va quedar la Laia el 10 d'abril?","hores:i",c,f'first({C}[] | select({cg("laia")} and .data == "2027-04-10")) | {{hores: .hores}}')
E("A qui cuidava el Joan el 3 d'abril?","infant:s",c,f'first({C}[] | select({cg("joan")} and .data == "2027-04-03")) | {{infant: .infant}}')
E("El canguratge del 16 d'abril ja està pagat?","esta_pagat:b",c,f'first({C}[] | select(.data == "2027-04-16")) | {{esta_pagat: .pagat}}')
E("Quant cobra per hora la Núria?","euros_per_hora:n",c,f'first({C}[] | select({cg("núria")})) | {{euros_per_hora: .euros_hora}}')
E("Qui es queda amb la Júlia el 8 de maig?","cangur:s",c,f'first({C}[] | select({ci("júlia")} and .data == "2027-05-08")) | {{cangur: .cangur}}')
E("Quantes hores va fer la Marta el 27 de març?","hores:i",c,f'first({C}[] | select({cg("marta")} and .data == "2027-03-27")) | {{hores: .hores}}')
E("Qui fa de cangur el 30 d'abril i quantes hores?","cangur:s,hores:i",c,f'first({C}[] | select(.data == "2027-04-30")) | {{cangur: .cangur, hores: .hores}}')
E("Quin preu per hora té el canguratge del 24 d'abril?","euros_per_hora:n",c,f'first({C}[] | select(.data == "2027-04-24")) | {{euros_per_hora: .euros_hora}}')
E("Quants canguratges hem fet en total?","total:i",c,f'{{total: ({C} | length)}}')
E("Quantes vegades s'ha quedat el Pau amb cangur?","total:i",c,f'{{total: ([{C}[] | select({ci("pau")})] | length)}}')
E("Quants canguratges falten per pagar?","total:i",c,f'{{total: ([{C}[] | select(.pagat == false)] | length)}}')
E("Quantes hores de cangur ha fet la Marta en total?","hores:i",c,f'{{hores: (([{C}[] | select({cg("marta")}) | .hores] | add) // 0)}}')
E("Quantes hores queden per pagar?","hores:i",c,f'{{hores: (([{C}[] | select(.pagat == false) | .hores] | add) // 0)}}')
E("Quant val de mitjana l'hora de cangur?","euros_per_hora:n",c,f'{{euros_per_hora: ([{C}[] | .euros_hora] | add / length)}}')
E("I el Joan, quantes hores ha fet?","hores:i",c,f'{{hores: (([{C}[] | select({cg("joan")}) | .hores] | add) // 0)}}')
E("Quins dies ha vingut la Laia?","dies:a",c,f'{{dies: [{C}[] | select({cg("laia")}) | .data]}}')
E("Quins cangurs s'han quedat amb el Martí?","cangurs:a",c,f'{{cangurs: ([{C}[] | select({ci("martí")}) | .cangur] | unique)}}')
E("Digues-me els canguratges de més de 4 hores","dies:a",c,f'{{dies: [{C}[] | select(.hores > 4) | .data]}}')
E("Quins dies té pendent de cobrar la Marta?","dies:a",c,f'{{dies: [{C}[] | select({cg("marta")} and .pagat == false) | .data]}}')
E("Quin va ser el canguratge més llarg?","cangur:s,hores:i",c,f'{C} | max_by(.hores) | {{cangur: .cangur, hores: .hores}}')
E("Quin és el més curt de tots?","cangur:s,data:d",c,f'{C} | min_by(.hores) | {{cangur: .cangur, data: .data}}')
E("Qui ha fet l'últim canguratge fins ara?","cangur:s",c,f'[{C}[] | select(.data <= "{D}")] | max_by(.data) | {{cangur: .cangur}}')
E("Quants canguratges tenim aquesta setmana?","total:i",c,f'{{total: ([{C}[] | select({rng("data",*WK)})] | length)}}')
E("Qui va fer de cangur ahir?","cangur:s",c,f'first({C}[] | select(.data == "2027-04-20")) | {{cangur: .cangur}}')
E("Quantes hores de cangur toquen la setmana que ve?","hores:i",c,f'{{hores: (([{C}[] | select({rng("data",*NX)}) | .hores] | add) // 0)}}')
E("Quins dies hi ha hagut canguratge els últims 7 dies?","dies:a",c,f'{{dies: [{C}[] | select({rng("data",*L7)}) | .data]}}')
E("Quantes hores ha fet la Laia i a quant l'hora cobra?","hores:i,euros_per_hora:n",c,f'{{hores: (([{C}[] | select({cg("laia")}) | .hores] | add) // 0), euros_per_hora: (first({C}[] | select({cg("laia")})) | .euros_hora)}}')
E("Quants canguratges hi ha i quantes hores sumen?","total:i,hores:i",c,f'{{total: ({C} | length), hores: (([{C}[] | .hores] | add) // 0)}}')
E("Quantes hores ha fet la Marta de cangur i quantes de voluntària?","hores_cangur:i,hores_voluntariat:i",["canguratges","torns_voluntariat"],f'{{hores_cangur: (([{C}[] | select({cg("marta")}) | .hores] | add) // 0), hores_voluntariat: (([.torns_voluntariat[] | select((.voluntari | ascii_downcase) == "marta") | .hores] | add) // 0)}}')
U("Quin és el telèfon de la Marta?","telefon:s")

# ---------- T2 visites
V=".visites_avia"; v=["visites_avia"]
def vv(n): return f'(.visitant | ascii_downcase) == "{n}"'
E("Qui va a veure l'àvia el 23 d'abril?","visitant:s",v,f'first({V}[] | select(.data == "2027-04-23")) | {{visitant: .visitant}}')
E("Quants minuts es va quedar el Pere el 4 d'abril?","minuts:i",v,f'first({V}[] | select({vv("pere")} and .data == "2027-04-04")) | {{minuts: .minuts}}')
E("El dia 19 li van portar menjar?","ha_portat_menjar:b",v,f'first({V}[] | select(.data == "2027-04-19")) | {{ha_portat_menjar: .porta_menjar}}')
E("A quina franja del dia va anar la Montse el 31 de març?","franja:s",v,f'first({V}[] | select({vv("montse")} and .data == "2027-03-31")) | {{franja: .franja}}')
E("Quin dia hi va anar de nit el Jordi?","data:d",v,f'first({V}[] | select({vv("jordi")} and .franja == "nit")) | {{data: .data}}')
E("Qui hi va el 28 d'abril i quant de temps?","visitant:s,minuts:i",v,f'first({V}[] | select(.data == "2027-04-28")) | {{visitant: .visitant, minuts: .minuts}}')
E("La visita del 25 d'abril és de matí o de tarda?","franja:s",v,f'first({V}[] | select(.data == "2027-04-25")) | {{franja: .franja}}')
E("Quanta estona va estar-hi l'Anna el 24 de març?","minuts:i",v,f'first({V}[] | select({vv("anna")} and .data == "2027-03-24")) | {{minuts: .minuts}}')
E("Quantes visites hi ha apuntades?","total:i",v,f'{{total: ({V} | length)}}')
E("Quantes vegades hi ha anat la Montse?","total:i",v,f'{{total: ([{V}[] | select({vv("montse")})] | length)}}')
E("Quantes visites han estat de nit?","total:i",v,f'{{total: ([{V}[] | select(.franja == "nit")] | length)}}')
E("Quants minuts ha passat amb l'àvia l'Anna en total?","minuts:i",v,f'{{minuts: (([{V}[] | select({vv("anna")}) | .minuts] | add) // 0)}}')
E("Quants minuts sumen les visites on s'ha portat menjar?","minuts:i",v,f'{{minuts: (([{V}[] | select(.porta_menjar == true) | .minuts] | add) // 0)}}')
E("Quant dura de mitjana una visita?","minuts:n",v,f'{{minuts: ([{V}[] | .minuts] | add / length)}}')
E("Quants minuts ha fet de visita el Jordi?","minuts:i",v,f'{{minuts: (([{V}[] | select({vv("jordi")}) | .minuts] | add) // 0)}}')
E("Quins dies ha anat el Pere?","dies:a",v,f'{{dies: [{V}[] | select({vv("pere")}) | .data]}}')
E("Digues els dies que s'hi va a la tarda","dies:a",v,f'{{dies: [{V}[] | select(.franja == "tarda") | .data]}}')
E("Qui s'ha estat més d'una hora amb ella?","visitants:a",v,f'{{visitants: ([{V}[] | select(.minuts > 60) | .visitant] | unique)}}')
E("Quines visites no han portat menjar?","dies:a",v,f'{{dies: [{V}[] | select(.porta_menjar == false) | .data]}}')
E("Qui ha fet la visita més curta?","visitant:s,minuts:i",v,f'{V} | min_by(.minuts) | {{visitant: .visitant, minuts: .minuts}}')
E("Qui hi va la propera vegada?","visitant:s,data:d",v,f'[{V}[] | select(.data >= "{D}")] | min_by(.data) | {{visitant: .visitant, data: .data}}')
E("Quan va ser l'última vegada que hi va anar l'Anna?","data:d",v,f'[{V}[] | select({vv("anna")} and .data <= "{D}")] | max_by(.data) | {{data: .data}}')
E("Quantes visites té aquesta setmana?","total:i",v,f'{{total: ([{V}[] | select({rng("data",*WK)})] | length)}}')
E("Qui hi va anar la setmana passada?","visitants:a",v,f'{{visitants: [{V}[] | select({rng("data",*LW)}) | .visitant]}}')
E("Quants minuts de visita hi ha aquest mes?","minuts:i",v,f'{{minuts: (([{V}[] | select({rng("data",*MO)}) | .minuts] | add) // 0)}}')
E("Qui hi va avui i a quina franja?","visitant:s,franja:s",v,f'first({V}[] | select(.data == "{D}")) | {{visitant: .visitant, franja: .franja}}')
E("Quantes visites hi ha hagut i quants minuts sumen?","total:i,minuts:i",v,f'{{total: ({V} | length), minuts: (([{V}[] | .minuts] | add) // 0)}}')
E("El 28 d'abril qui hi va i li porta menjar?","visitant:s,porta_menjar:b",v,f'first({V}[] | select(.data == "2027-04-28")) | {{visitant: .visitant, porta_menjar: .porta_menjar}}')
E("Quantes vegades ha vist l'àvia la Montse i quants torns de voluntariat ha fet?","visites:i,torns:i",["visites_avia","torns_voluntariat"],f'{{visites: ([{V}[] | select({vv("montse")})] | length), torns: ([.torns_voluntariat[] | select((.voluntari | ascii_downcase) == "montse")] | length)}}')
U("Quant costa el menjar que li porten?","euros:n")

# ---------- T3 voluntariat
T=".torns_voluntariat"; t=["torns_voluntariat"]
def tv(n): return f'(.voluntari | ascii_downcase) == "{n}"'
E("On fa voluntariat la Montse el 17 d'abril?","lloc:s",t,f'first({T}[] | select({tv("montse")} and .data == "2027-04-17")) | {{lloc: .lloc}}')
E("Què fa el Ramon el dia 26?","tasca:s",t,f'first({T}[] | select({tv("ramon")} and .data == "2027-04-26")) | {{tasca: .tasca}}')
E("Quantes hores fa la Marta el 5 d'abril?","hores:i",t,f'first({T}[] | select({tv("marta")} and .data == "2027-04-05")) | {{hores: .hores}}')
E("Qui fa de voluntari el 10 de maig?","voluntari:s",t,f'first({T}[] | select(.data == "2027-05-10")) | {{voluntari: .voluntari}}')
E("El 12 d'abril on era el Ramon?","lloc:s",t,f'first({T}[] | select({tv("ramon")} and .data == "2027-04-12")) | {{lloc: .lloc}}')
E("Qui serveix avui al menjador?","voluntari:s",t,f'first({T}[] | select((.lloc | ascii_downcase | contains("menjador")) and .data == "{D}")) | {{voluntari: .voluntari}}')
E("Què va fer la Marta el 22 de març i quantes hores?","tasca:s,hores:i",t,f'first({T}[] | select({tv("marta")} and .data == "2027-03-22")) | {{tasca: .tasca, hores: .hores}}')
E("Quin dia cuina l'Elisabet?","data:d",t,f'first({T}[] | select({tv("elisabet")} and .tasca == "cuinar")) | {{data: .data}}')
E("Quants torns de voluntariat hi ha?","total:i",t,f'{{total: ({T} | length)}}')
E("Quants torns ha fet el Ramon?","total:i",t,f'{{total: ([{T}[] | select({tv("ramon")})] | length)}}')
E("Quants torns hi ha hagut al menjador?","total:i",t,f'{{total: ([{T}[] | select(.lloc | ascii_downcase | contains("menjador"))] | length)}}')
E("Quantes hores ha fet de voluntària la Marta?","hores:i",t,f'{{hores: (([{T}[] | select({tv("marta")}) | .hores] | add) // 0)}}')
E("Quantes hores s'han fet al banc d'aliments?","hores:i",t,f'{{hores: (([{T}[] | select(.lloc | ascii_downcase | contains("banc d\'aliments")) | .hores] | add) // 0)}}')
E("Quantes hores dura de mitjana un torn?","hores:n",t,f'{{hores: ([{T}[] | .hores] | add / length)}}')
E("Quantes hores suma en total el Ramon?","hores:i",t,f'{{hores: (([{T}[] | select({tv("ramon")}) | .hores] | add) // 0)}}')
E("Quins dies hi ha torn de cuina?","dies:a",t,f'{{dies: [{T}[] | select(.tasca == "cuinar") | .data]}}')
E("Qui ha fet voluntariat al casal de gent gran?","voluntaris:a",t,f'{{voluntaris: ([{T}[] | select(.lloc | ascii_downcase | contains("casal")) | .voluntari] | unique)}}')
E("A quins llocs hi ha torns de més de 3 hores?","llocs:a",t,f'{{llocs: ([{T}[] | select(.hores > 3) | .lloc] | unique)}}')
E("Digues els dies de la Montse","dies:a",t,f'{{dies: [{T}[] | select({tv("montse")}) | .data]}}')
E("Qui ha fet el torn més llarg?","voluntari:s,hores:i",t,f'{T} | max_by(.hores) | {{voluntari: .voluntari, hores: .hores}}')
E("Quin és el pròxim torn?","data:d,voluntari:s,lloc:s",t,f'[{T}[] | select(.data >= "{D}")] | min_by(.data) | {{data: .data, voluntari: .voluntari, lloc: .lloc}}')
E("On va fer l'últim torn la Marta?","lloc:s",t,f'[{T}[] | select({tv("marta")} and .data <= "{D}")] | max_by(.data) | {{lloc: .lloc}}')
E("Quants torns tenim aquesta setmana?","total:i",t,f'{{total: ([{T}[] | select({rng("data",*WK)})] | length)}}')
E("Quantes hores de voluntariat hi ha la setmana que ve?","hores:i",t,f'{{hores: (([{T}[] | select({rng("data",*NX)}) | .hores] | add) // 0)}}')
E("Qui va fer voluntariat la setmana passada?","voluntaris:a",t,f'{{voluntaris: [{T}[] | select({rng("data",*LW)}) | .voluntari]}}')
E("Quantes hores de voluntariat hi ha aquest mes?","hores:i",t,f'{{hores: (([{T}[] | select({rng("data",*MO)}) | .hores] | add) // 0)}}')
E("Quants torns hi ha i quantes hores sumen?","total:i,hores:i",t,f'{{total: ({T} | length), hores: (([{T}[] | .hores] | add) // 0)}}')
E("Quants torns i quantes hores ha fet la Montse?","torns:i,hores:i",t,f'{{torns: ([{T}[] | select({tv("montse")})] | length), hores: (([{T}[] | select({tv("montse")}) | .hores] | add) // 0)}}')
E("Quants torns de voluntariat i quantes jornades de sang hi ha aquest mes?","torns:i,jornades:i",["torns_voluntariat","jornades_sang"],f'{{torns: ([{T}[] | select({rng("data",*MO)})] | length), jornades: ([.jornades_sang[] | select({rng("data",*MO)})] | length)}}')
U("Quants voluntaris falten al banc d'aliments?","voluntaris_que_falten:i")

# ---------- T4 sang
S=".jornades_sang"; s=["jornades_sang"]
E("A quina hora és la donació del 28 d'abril?","hora:s",s,f'first({S}[] | select(.data == "2027-04-28")) | {{hora: .hora}}')
E("On és la jornada del 6 de maig?","lloc:s",s,f'first({S}[] | select(.data == "2027-05-06")) | {{lloc: .lloc}}')
E("Quantes places hi ha el 14 d'abril?","places:i",s,f'first({S}[] | select(.data == "2027-04-14")) | {{places: .places}}')
E("La jornada del 6 de maig és urgent?","es_urgent:b",s,f'first({S}[] | select(.data == "2027-05-06")) | {{es_urgent: .urgent}}')
E("Qui s'ha apuntat a la donació del 14 d'abril?","inscrits:a",s,f'first({S}[] | select(.data == "2027-04-14")) | {{inscrits: .inscrits}}')
E("Quan va ser la donació urgent al mercat?","data:d",s,f'first({S}[] | select((.lloc | ascii_downcase | contains("mercat")) and .urgent == true)) | {{data: .data}}')
E("Quanta gent s'ha apuntat el 8 d'abril?","apuntats:i",s,f'first({S}[] | select(.data == "2027-04-08")) | {{apuntats: (.inscrits | length)}}')
E("On donem sang el 19 de maig i a quina hora?","lloc:s,hora:s",s,f'first({S}[] | select(.data == "2027-05-19")) | {{lloc: .lloc, hora: .hora}}')
E("Quantes jornades de donació hi ha?","total:i",s,f'{{total: ({S} | length)}}')
E("Quantes jornades són urgents?","total:i",s,f'{{total: ([{S}[] | select(.urgent == true)] | length)}}')
E("A quantes jornades s'ha apuntat la Laia?","total:i",s,f'{{total: ([{S}[] | select(any(.inscrits[]; ascii_downcase == "laia"))] | length)}}')
E("Quantes places hi ha en total?","places:i",s,f'{{places: (([{S}[] | .places] | add) // 0)}}')
E("Quantes places té de mitjana cada jornada?","places:n",s,f'{{places: ([{S}[] | .places] | add / length)}}')
E("Quantes places sumen les jornades de l'Escola Pia?","places:i",s,f'{{places: (([{S}[] | select(.lloc | ascii_downcase | contains("escola pia")) | .places] | add) // 0)}}')
E("Quanta gent apuntada hi ha entre totes les jornades?","apuntats:i",s,f'{{apuntats: (([{S}[] | (.inscrits | length)] | add) // 0)}}')
E("Quins dies hi ha jornada a l'ajuntament?","dies:a",s,f'{{dies: [{S}[] | select(.lloc | ascii_downcase | contains("ajuntament")) | .data]}}')
E("Quines jornades són urgents?","dies:a",s,f'{{dies: [{S}[] | select(.urgent == true) | .data]}}')
E("En quines jornades hi és el Marc?","dies:a",s,f'{{dies: [{S}[] | select(any(.inscrits[]; ascii_downcase == "marc")) | .data]}}')
E("Quins llocs tenen 30 places o més?","llocs:a",s,f'{{llocs: ([{S}[] | select(.places >= 30) | .lloc] | unique)}}')
E("Quina jornada té més places?","data:d,lloc:s,places:i",s,f'{S} | max_by(.places) | {{data: .data, lloc: .lloc, places: .places}}')
E("Quina és la propera donació?","data:d,lloc:s,hora:s",s,f'[{S}[] | select(.data >= "{D}")] | min_by(.data) | {{data: .data, lloc: .lloc, hora: .hora}}')
E("On hi ha menys places?","lloc:s,places:i",s,f'{S} | min_by(.places) | {{lloc: .lloc, places: .places}}')
E("Hi ha donació aquesta setmana?","hi_ha_donacio:b",s,f'{{hi_ha_donacio: ([{S}[] | select({rng("data",*WK)})] | length > 0)}}')
E("On és la donació de la setmana que ve?","lloc:s",s,f'first({S}[] | select({rng("data",*NX)})) | {{lloc: .lloc}}')
E("Quantes jornades hi va haver la setmana passada?","total:i",s,f'{{total: ([{S}[] | select({rng("data",*LW)})] | length)}}')
E("Quantes jornades de sang tenim aquest mes?","total:i",s,f'{{total: ([{S}[] | select({rng("data",*MO)})] | length)}}')
E("Quantes places hi ha el 28 d'abril i qui s'hi ha apuntat?","places:i,inscrits:a",s,f'first({S}[] | select(.data == "2027-04-28")) | {{places: .places, inscrits: .inscrits}}')
E("Quantes jornades hi ha i quantes són urgents?","total:i,urgents:i",s,f'{{total: ({S} | length), urgents: ([{S}[] | select(.urgent == true)] | length)}}')
E("A quantes jornades de sang s'ha apuntat la Laia i quantes parelles d'intercanvi té?","jornades:i,parelles:i",["jornades_sang","intercanvis_idiomes"],f'{{jornades: ([{S}[] | select(any(.inscrits[]; ascii_downcase == "laia"))] | length), parelles: ([.intercanvis_idiomes[] | select((.persona | ascii_downcase) == "laia")] | length)}}')
U("Quin grup sanguini necessiten?","grup_sanguini:s")

# ---------- T5 idiomes
I=".intercanvis_idiomes"; i=["intercanvis_idiomes"]
def ip(n): return f'(.persona | ascii_downcase) == "{n}"'
E("Amb qui fa l'intercanvi de francès la Laia?","company:s",i,f'first({I}[] | select({ip("laia")} and .idioma == "francès")) | {{company: .company}}')
E("Quan toca trobar-se el Jordi amb la seva parella?","data:d",i,f'first({I}[] | select({ip("jordi")})) | {{data: .propera_trobada}}')
E("Quantes sessions portem d'alemany?","sessions:i",i,f'first({I}[] | select(.idioma == "alemany")) | {{sessions: .sessions}}')
E("Quin idioma practica el Pere?","idioma:s",i,f'first({I}[] | select({ip("pere")})) | {{idioma: .idioma}}')
E("Quan va ser l'última trobada de la Carla amb en Tom?","data:d",i,f'first({I}[] | select({ip("carla")} and (.company | ascii_downcase) == "tom")) | {{data: .ultima_trobada}}')
E("Qui és la parella de la Gemma?","company:s",i,f'first({I}[] | select({ip("gemma")})) | {{company: .company}}')
E("Amb qui practica xinès el Marc i quantes sessions porten?","company:s,sessions:i",i,f'first({I}[] | select({ip("marc")} and .idioma == "xinès")) | {{company: .company, sessions: .sessions}}')
E("Quin dia es veuen la Carla i la Yuki la propera vegada?","data:d",i,f'first({I}[] | select({ip("carla")} and (.company | ascii_downcase) == "yuki")) | {{data: .propera_trobada}}')
E("Quantes parelles d'intercanvi hi ha?","total:i",i,f'{{total: ({I} | length)}}')
E("Quantes parelles té la Laia?","total:i",i,f'{{total: ([{I}[] | select({ip("laia")})] | length)}}')
E("Quants intercanvis tenen més de 5 sessions?","total:i",i,f'{{total: ([{I}[] | select(.sessions > 5)] | length)}}')
E("Quantes sessions sumen totes les parelles?","sessions:i",i,f'{{sessions: (([{I}[] | .sessions] | add) // 0)}}')
E("Quantes sessions porta de mitjana cada parella?","sessions:n",i,f'{{sessions: ([{I}[] | .sessions] | add / length)}}')
E("Quantes sessions ha fet la Carla en total?","sessions:i",i,f'{{sessions: (([{I}[] | select({ip("carla")}) | .sessions] | add) // 0)}}')
E("Quantes sessions sumen les parelles del Marc?","sessions:i",i,f'{{sessions: (([{I}[] | select({ip("marc")}) | .sessions] | add) // 0)}}')
E("Quins idiomes practica la Laia?","idiomes:a",i,f'{{idiomes: [{I}[] | select({ip("laia")}) | .idioma]}}')
E("Qui té més de 6 sessions?","persones:a",i,f'{{persones: ([{I}[] | select(.sessions > 6) | .persona] | unique)}}')
E("Quins idiomes s'han practicat des del 16 d'abril?","idiomes:a",i,f'{{idiomes: [{I}[] | select(.ultima_trobada >= "2027-04-16") | .idioma]}}')
E("Amb qui intercanvia idiomes el Marc?","companys:a",i,f'{{companys: [{I}[] | select({ip("marc")}) | .company]}}')
E("Quina parella porta més sessions?","persona:s,company:s",i,f'{I} | max_by(.sessions) | {{persona: .persona, company: .company}}')
E("Quina és la propera trobada?","persona:s,company:s,data:d",i,f'[{I}[] | select(.propera_trobada >= "{D}")] | min_by(.propera_trobada) | {{persona: .persona, company: .company, data: .propera_trobada}}')
E("Qui s'ha trobat per última vegada?","persona:s,company:s",i,f'[{I}[] | select(.ultima_trobada <= "{D}")] | max_by(.ultima_trobada) | {{persona: .persona, company: .company}}')
E("Qui s'ha trobat aquesta setmana?","persones:a",i,f'{{persones: [{I}[] | select({rng("ultima_trobada",*WK)}) | .persona]}}')
E("Quantes trobades hi ha la setmana que ve?","total:i",i,f'{{total: ([{I}[] | select({rng("propera_trobada",*NX)})] | length)}}')
E("Amb qui s'han vist els últims 7 dies?","companys:a",i,f'{{companys: [{I}[] | select({rng("ultima_trobada",*L7)}) | .company]}}')
E("Hi ha trobades demà?","total:i",i,f'{{total: ([{I}[] | select(.propera_trobada == "2027-04-22")] | length)}}')
E("Quantes parelles hi ha i quantes sessions sumen?","total:i,sessions:i",i,f'{{total: ({I} | length), sessions: (([{I}[] | .sessions] | add) // 0)}}')
E("Amb qui queda la Gemma i quan?","company:s,data:d",i,f'first({I}[] | select({ip("gemma")})) | {{company: .company, data: .propera_trobada}}')
E("Quantes parelles d'intercanvi hi ha i quantes classes de reforç?","intercanvis:i,classes:i",["intercanvis_idiomes","classes_reforc"],f'{{intercanvis: ({I} | length), classes: (.classes_reforc | length)}}')
U("Quin nivell d'idioma té el Marc?","nivell:s")

# ---------- T6 classes
K=".classes_reforc"; k=["classes_reforc"]
def ka(n): return f'(.alumne | ascii_downcase) == "{n}"'
def kp(n): return f'(.professor | ascii_downcase) == "{n}"'
E("Qui fa la classe de química del 14 d'abril?","professor:s",k,f'first({K}[] | select(.assignatura == "química" and .data == "2027-04-14")) | {{professor: .professor}}')
E("Quant costa la classe del 27 d'abril?","euros:n",k,f'first({K}[] | select(.data == "2027-04-27")) | {{euros: .euros}}')
E("De què té classe el Martí el 23?","assignatura:s",k,f'first({K}[] | select({ka("martí")} and .data == "2027-04-23")) | {{assignatura: .assignatura}}')
E("La classe d'anglès del 9 d'abril ja s'ha fet?","feta:b",k,f'first({K}[] | select(.assignatura == "anglès" and .data == "2027-04-09")) | {{feta: .feta}}')
E("Qui fa classe a la Júlia el 4 de maig?","professor:s",k,f'first({K}[] | select({ka("júlia")} and .data == "2027-05-04")) | {{professor: .professor}}')
E("Quin dia té història la Júlia?","data:d",k,f'first({K}[] | select({ka("júlia")} and .assignatura == "història")) | {{data: .data}}')
E("Quant paguem per la classe de física i qui la fa?","euros:n,professor:s",k,f'first({K}[] | select(.assignatura == "física")) | {{euros: .euros, professor: .professor}}')
E("Què fa el Pau el 5 d'abril i quant val?","assignatura:s,euros:n",k,f'first({K}[] | select({ka("pau")} and .data == "2027-04-05")) | {{assignatura: .assignatura, euros: .euros}}')
E("Quantes classes hi ha?","total:i",k,f'{{total: ({K} | length)}}')
E("Quantes classes dóna la Marta?","total:i",k,f'{{total: ([{K}[] | select({kp("marta")})] | length)}}')
E("Quantes classes encara no s'han fet?","total:i",k,f'{{total: ([{K}[] | select(.feta == false)] | length)}}')
E("Quants euros hem gastat en classes del Pau?","euros:n",k,f'{{euros: (([{K}[] | select({ka("pau")}) | .euros] | add) // 0)}}')
E("Quant ha de cobrar la Neus en total?","euros:n",k,f'{{euros: (([{K}[] | select({kp("neus")}) | .euros] | add) // 0)}}')
E("Quant val de mitjana una classe?","euros:n",k,f'{{euros: ([{K}[] | .euros] | add / length)}}')
E("Quant queda per pagar de les classes que falten?","euros:n",k,f'{{euros: (([{K}[] | select(.feta == false) | .euros] | add) // 0)}}')
E("Quines assignatures fa el Pau?","assignatures:a",k,f'{{assignatures: ([{K}[] | select({ka("pau")}) | .assignatura] | unique)}}')
E("Quins dies té classe la Júlia?","dies:a",k,f'{{dies: [{K}[] | select({ka("júlia")}) | .data]}}')
E("Quins professors cobren més de 15 euros per classe?","professors:a",k,f'{{professors: ([{K}[] | select(.euros > 15) | .professor] | unique)}}')
E("Quines classes de matemàtiques queden per fer?","dies:a",k,f'{{dies: [{K}[] | select((.assignatura | ascii_downcase | contains("matemàtiques")) and .feta == false) | .data]}}')
E("Quina és la classe més cara?","assignatura:s,alumne:s,euros:n",k,f'{K} | max_by(.euros) | {{assignatura: .assignatura, alumne: .alumne, euros: .euros}}')
E("Quan és la propera classe?","data:d,alumne:s",k,f'[{K}[] | select(.data >= "{D}")] | min_by(.data) | {{data: .data, alumne: .alumne}}')
E("Què va fer l'últim cop el Martí?","assignatura:s",k,f'[{K}[] | select({ka("martí")} and .data <= "{D}")] | max_by(.data) | {{assignatura: .assignatura}}')
E("Quantes classes tenim aquesta setmana?","total:i",k,f'{{total: ([{K}[] | select({rng("data",*WK)})] | length)}}')
E("Quants euros de classes toquen la setmana que ve?","euros:n",k,f'{{euros: (([{K}[] | select({rng("data",*NX)}) | .euros] | add) // 0)}}')
E("Qui va tenir classe la setmana passada?","alumnes:a",k,f'{{alumnes: [{K}[] | select({rng("data",*LW)}) | .alumne]}}')
E("Quantes classes hi ha avui?","total:i",k,f'{{total: ([{K}[] | select(.data == "{D}")] | length)}}')
E("Quantes classes tenim i quant sumen?","total:i,euros:n",k,f'{{total: ({K} | length), euros: (([{K}[] | .euros] | add) // 0)}}')
E("Qui fa la classe de la Júlia avui i quant costa?","professor:s,euros:n",k,f'first({K}[] | select({ka("júlia")} and .data == "{D}")) | {{professor: .professor, euros: .euros}}')
E("Quantes classes de reforç i quants canguratges hi ha apuntats?","classes:i,canguratges:i",["classes_reforc","canguratges"],f'{{classes: ({K} | length), canguratges: (.canguratges | length)}}')
U("Quina nota ha tret el Pau?","nota:n")

# ---------- write + verify
tools=[("Canguratges",[("canguratges","Llista de canguratges amb la data, qui fa de cangur, a quin infant cuida, les hores, els euros per hora i si ja s'ha pagat.")]),
("Visites a l'àvia",[("visites_avia","Llista de visites a l'àvia amb la data, qui hi va, la franja del dia, els minuts que s'hi ha estat i si li ha portat menjar.")]),
("Voluntariat",[("torns_voluntariat","Llista de torns de voluntariat amb la data, el voluntari, el lloc, la tasca i les hores.")]),
("Donació de sang",[("jornades_sang","Llista de jornades de donació de sang amb la data, el lloc, l'hora, les persones inscrites, les places i si és urgent.")]),
("Intercanvi d'idiomes",[("intercanvis_idiomes","Llista de parelles d'intercanvi amb la persona, la seva parella, l'idioma, la darrera i la propera trobada i les sessions fetes.")]),
("Classes de reforç",[("classes_reforc","Llista de classes de reforç amb la data, l'alumne, l'assignatura, el professor, el preu en euros i si ja s'ha fet.")])]
out={"date":D,"tools":[{"name":n,"queries":[{"name":qn,"description":d,"records":DATA[qn]} for qn,d in qs]} for n,qs in tools],"examples":[]}
kept=[];dropped=0
for e in EX:
    if e["filter"] is None: kept.append(e); print("U",e["question"]); continue
    inp={q:DATA[q] for q in e["queries"]}
    p=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    ok=p.returncode==0
    if ok:
        o=json.loads(p.stdout)
        ok=isinstance(o,dict) and set(o)==set(e["schema"]["properties"]) and all(x is not None for x in o.values())
    if ok: kept.append(e); print(e["question"],"=>",p.stdout.strip())
    else: dropped+=1; print("DROP",e["question"],p.stderr,p.stdout)
out["examples"]=kept
json.dump(out,open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t08.json","w"),ensure_ascii=False,indent=1)
print("done",len(kept),"dropped",dropped)
