import json, subprocess, sys, re
DATE="2026-09-15"
def R(keys, rows):
    return [dict(zip(keys, r)) for r in rows]
Q={}
Q["tasques_pendents"]=("Tasques de l'hort que encara s'han de fer, amb la tasca, qui les fa, el dia previst i el lloc.",R(["tasca","qui","data","lloc"],[
["Regar els tomàquets","Èlia","2026-09-15","bancal 1"],
["Collir carabasses","Àngel","2026-09-16","bancal 3"],
["Sembrar enciams","Núria","2026-09-18","bancal 2"],
["Podar la parra","Òscar","2026-09-19","pèrgola"],
["Desherbar les mongetes","Èlia","2026-09-21","bancal 4"],
["Posar malla anti-ocells","Pau","2026-09-25","bancal 2"],
["Adobar amb compost","Àngel","2026-09-27","bancal 1"],
["Netejar l'aljub","Òscar","2026-10-03","caseta"],
["Plantar alls","Núria","2026-10-10","bancal 3"]]))
Q["tasques_fetes"]=("Tasques de l'hort que ja s'han fet, amb la tasca, qui l'ha feta, el dia i els minuts que ha durat.",R(["tasca","qui","data","minuts"],[
["Sembrar raves","Pau","2026-08-20",40],
["Regar els tomàquets","Èlia","2026-09-08",30],
["Collir pebrots","Núria","2026-09-09",50],
["Treure les males herbes","Àngel","2026-09-12",90],
["Reparar la tanca","Òscar","2026-09-12",120],
["Regar els tomàquets","Èlia","2026-09-11",35],
["Collir albergínies","Núria","2026-09-14",45],
["Muntar l'espantaocells","Pau","2026-09-03",60],
["Cavar el bancal 4","Àngel","2026-08-28",100]]))
Q["collita_sembrada"]=("Cultius que ja s'han sembrat, amb el cultiu, el bancal, el dia de sembra i qui l'ha sembrat.",R(["cultiu","bancal","data","qui"],[
["Espinacs","bancal 2","2026-08-12","Núria"],
["Raves","bancal 3","2026-08-20","Pau"],
["Bròquil","bancal 1","2026-08-25","Àngel"],
["Pastanaga","bancal 4","2026-09-02","Èlia"],
["Enciam","bancal 2","2026-09-07","Núria"],
["Naps","bancal 3","2026-09-10","Òscar"],
["Cols","bancal 1","2026-09-14","Àngel"],
["Faves","bancal 4","2026-09-15","Pau"]]))
Q["collita_recollida"]=("Collites ja fetes, amb el cultiu, els quilos recollits, el dia i qui l'ha collit.",R(["cultiu","quilos","data","qui"],[
["Tomàquet",12,"2026-08-10","Èlia"],
["Carabassa",8,"2026-08-18","Àngel"],
["Pebrot",3.5,"2026-08-30","Núria"],
["Tomàquet",15,"2026-09-03","Èlia"],
["Albergínia",4,"2026-09-06","Núria"],
["Raves",1.5,"2026-09-11","Pau"],
["Tomàquet",9,"2026-09-12","Pau"],
["Pebrot",2.5,"2026-09-13","Núria"],
["Espinacs",2,"2026-09-14","Núria"],
["Carabassa",11,"2026-09-09","Àngel"]]))
Q["eines_disponibles"]=("Eines que hi ha ara al cobert, amb el nom, les unitats, l'estat i on es guarden.",R(["eina","unitats","estat","lloc"],[
["Pala",3,"bon estat","prestatge A"],
["Rasclet",2,"bon estat","prestatge A"],
["Carretó",1,"cal arreglar","exterior"],
["Tisores de podar",4,"bon estat","calaix"],
["Aixada",2,"bon estat","prestatge B"],
["Mànega",1,"cal arreglar","exterior"],
["Serra de mà",1,"bon estat","calaix"],
["Regadora",5,"bon estat","prestatge B"],
["Forca",2,"nova","prestatge A"]]))
Q["eines_prestades"]=("Eines que han sortit del cobert i encara no han tornat, amb el nom, qui les té, el dia del préstec i el dia previst de retorn.",R(["eina","qui_ho_te","data_prestec","retorn_previst"],[
["Escarificador","Íngrid","2026-08-30","2026-09-10"],
["Motoserra","Úrsula","2026-09-05","2026-09-12"],
["Pala","Òscar","2026-09-08","2026-09-16"],
["Carretó gran","Àngel","2026-09-10","2026-09-17"],
["Trepant","Núria","2026-09-12","2026-09-20"],
["Tisores de podar","Èlia","2026-09-13","2026-09-22"],
["Motocultor","Pau","2026-09-14","2026-09-28"],
["Escala","Íngrid","2026-09-14","2026-10-05"]]))
Q["comandes_fetes"]=("Comandes del mercat que s'han fet i encara no s'han entregat, amb el producte, el client, els euros i el dia de la comanda.",R(["producte","client","euros","data_comanda"],[
["Cistell de verdura","Mercè Vidal",19,"2026-09-14"],
["Ous de pagès (dotze)","Jordi Pons",4.5,"2026-09-13"],
["Mel de romaní","Èlia Roca",9,"2026-09-12"],
["Formatge fresc","Núria Serra",7.5,"2026-09-15"],
["Pa de pagès","Àngel Mas",3.5,"2026-09-15"],
["Cistell de fruita","Mercè Vidal",15,"2026-09-10"],
["Oli d'oliva (litre)","Òscar Bosch",12,"2026-09-08"],
["Cistell de verdura","Jordi Pons",17.5,"2026-09-07"],
["Melmelada de figues","Úrsula Casals",5,"2026-09-05"]]))
Q["comandes_entregades"]=("Comandes del mercat que ja s'han entregat, amb el producte, el client, el dia d'entrega i si ja s'ha pagat.",R(["producte","client","data_entrega","pagat"],[
["Cistell de verdura","Núria Serra","2026-08-28",True],
["Ous de pagès (dotze)","Mercè Vidal","2026-09-01",True],
["Formatge fresc","Àngel Mas","2026-09-04",False],
["Pa de pagès","Úrsula Casals","2026-09-09",True],
["Mel de romaní","Jordi Pons","2026-09-11",False],
["Cistell de fruita","Èlia Roca","2026-09-12",True],
["Oli d'oliva (litre)","Mercè Vidal","2026-09-14",True],
["Cistell de verdura","Òscar Bosch","2026-09-13",False]]))
Q["compost_afegit"]=("Material que s'ha afegit al compostador, amb el material, els quilos, el dia i qui l'ha portat.",R(["material","quilos","data","qui"],[
["Pells de verdura",6,"2026-08-10","Núria"],
["Fulles seques",12,"2026-08-14","Òscar"],
["Marro de cafè",2,"2026-08-22","Èlia"],
["Herba tallada",15,"2026-08-29","Àngel"],
["Pells de verdura",5,"2026-09-02","Núria"],
["Closques d'ou",1.5,"2026-09-06","Pau"],
["Herba tallada",10,"2026-09-10","Àngel"],
["Marro de cafè",3,"2026-09-13","Èlia"],
["Fulles seques",8,"2026-09-14","Òscar"],
["Restes de poda",9,"2026-09-11","Pau"]]))
Q["compost_usat"]=("Compost que ja s'ha escampat als bancals, amb el bancal, els quilos, el dia i qui l'ha escampat.",R(["bancal","quilos","data","qui"],[
["bancal 1",20,"2026-08-18","Àngel"],
["bancal 3",15,"2026-08-30","Òscar"],
["bancal 2",10,"2026-09-05","Núria"],
["bancal 4",12,"2026-09-09","Èlia"],
["bancal 1",8,"2026-09-12","Àngel"],
["bancal 3",6,"2026-09-14","Òscar"],
["bancal 2",4,"2026-09-13","Núria"]]))
Q["aigua_lectures"]=("Lectures del nivell d'aigua dels dipòsits, amb el dia, el dipòsit, els litres que hi havia i qui l'ha mirat.",R(["data","diposit","litres","qui"],[
["2026-08-20","dipòsit gran",900,"Pau"],
["2026-08-28","cisterna",300,"Èlia"],
["2026-09-02","dipòsit gran",650,"Àngel"],
["2026-09-05","dipòsit petit",120,"Núria"],
["2026-09-08","cisterna",220,"Èlia"],
["2026-09-10","dipòsit gran",500,"Òscar"],
["2026-09-12","dipòsit petit",80,"Núria"],
["2026-09-13","cisterna",150,"Pau"],
["2026-09-14","dipòsit gran",420,"Àngel"]]))
Q["aigua_recarregues"]=("Vegades que s'ha omplert un dipòsit, amb el dia, el dipòsit, els litres afegits i d'on venia l'aigua.",R(["data","diposit","litres","origen"],[
["2026-08-22","dipòsit gran",500,"pluja"],
["2026-08-30","cisterna",180,"camió cisterna"],
["2026-09-03","dipòsit petit",100,"pou"],
["2026-09-07","dipòsit gran",300,"pou"],
["2026-09-11","cisterna",250,"camió cisterna"],
["2026-09-13","dipòsit petit",150,"pluja"],
["2026-09-14","dipòsit gran",600,"pluja"],
["2026-09-15","cisterna",120,"pou"]]))

TOOLS=[("Hort comunitari",["tasques_pendents","tasques_fetes"]),("Collita",["collita_sembrada","collita_recollida"]),
("Cobert d'eines",["eines_disponibles","eines_prestades"]),("Comandes del mercat",["comandes_fetes","comandes_entregades"]),
("Compostador",["compost_afegit","compost_usat"]),("Aigua de reg",["aigua_lectures","aigua_recarregues"])]

EX=[]
def q(question, props, queries, f):
    EX.append((question, props, queries, f))
def wk(a,b,field="data"): return f'.{field} >= "{a}" and .{field} <= "{b}"'

# ---- T1
P="tasques_pendents"; F="tasques_fetes"
q("Què toca fer demà a l'hort?",["tasca:s"],[P],'first(.tasques_pendents[] | select(.data == "2026-09-16")) | {tasca: .tasca}')
q("Qui ha de podar la parra?",["qui:s"],[P],'first(.tasques_pendents[] | select(.tasca | ascii_downcase | contains("parra"))) | {qui: .qui}')
q("On va la malla anti-ocells?",["lloc:s"],[P],'first(.tasques_pendents[] | select(.tasca | ascii_downcase | contains("malla"))) | {lloc: .lloc}')
q("Quantes coses queden per fer?",["total:i"],[P],'{total: (.tasques_pendents | length)}')
q("Quantes feines portem fetes?",["total:i"],[F],'{total: (.tasques_fetes | length)}')
q("Què hi ha apuntat per fer?",["tasques:a"],[P],'{tasques: [.tasques_pendents[] | .tasca]}')
q("Quants minuts hem dedicat a l'hort en total?",["minuts:n"],[F],'{minuts: (([.tasques_fetes[] | .minuts] | add) // 0)}')
q("Quants minuts ha treballat l'Èlia?",["minuts:n"],[F],'{minuts: (([.tasques_fetes[] | select((.qui | ascii_downcase) == "èlia") | .minuts] | add) // 0)}')
q("Quantes feines ha fet l'Àngel?",["total:i"],[F],'{total: ([.tasques_fetes[] | select((.qui | ascii_downcase) == "àngel")] | length)}')
q("Què ha fet en Pau?",["tasques:a"],[F],'{tasques: [.tasques_fetes[] | select((.qui | ascii_downcase) == "pau") | .tasca]}')
q("Quin dia vam sembrar les raves?",["dia:d"],[F],'first(.tasques_fetes[] | select(.tasca | ascii_downcase | contains("raves"))) | {dia: .data}')
q("Ja s'han regat els tomàquets avui?",["fet:b"],[F],'{fet: (([.tasques_fetes[] | select((.tasca | ascii_downcase | contains("tomàquets")) and .data == "2026-09-15")] | length) > 0)}')
q("Què es va fer dissabte passat?",["tasques:a"],[F],'{tasques: [.tasques_fetes[] | select(.data == "2026-09-12") | .tasca]}')
q("Què s'ha de fer divendres que ve?",["tasca:s"],[P],'first(.tasques_pendents[] | select(.data == "2026-09-18")) | {tasca: .tasca}')
q("Qui té feina d'aquí a tres dies?",["qui:s"],[P],'first(.tasques_pendents[] | select(.data == "2026-09-18")) | {qui: .qui}')
q("Quantes feines vam fer abans-d'ahir?",["total:i"],[F],'{total: ([.tasques_fetes[] | select(.data == "2026-09-13")] | length)}')
q("Què cal fer a finals de mes?",["tasques:a"],[P],'{tasques: [.tasques_pendents[] | select(.data >= "2026-09-25" and .data <= "2026-09-30") | .tasca]}')
q("Què hi ha previst la setmana que ve?",["tasques:a"],[P],'{tasques: [.tasques_pendents[] | select(.data >= "2026-09-21" and .data <= "2026-09-27") | .tasca]}')
q("Què hem fet aquesta setmana?",["tasques:a"],[F],'{tasques: [.tasques_fetes[] | select(.data >= "2026-09-14" and .data <= "2026-09-20") | .tasca]}')
q("Quants minuts hem treballat els últims 7 dies?",["minuts:n"],[F],'{minuts: (([.tasques_fetes[] | select(.data >= "2026-09-09" and .data <= "2026-09-15") | .minuts] | add) // 0)}')
q("Quina ha estat la feina més llarga?",["tasca:s","minuts:n"],[F],'.tasques_fetes | max_by(.minuts) | {tasca: .tasca, minuts: .minuts}')
q("Qui ha fet la feina més curta?",["qui:s"],[F],'.tasques_fetes | min_by(.minuts) | {qui: .qui}')
q("Quina és la propera feina?",["tasca:s","dia:d"],[P],'[.tasques_pendents[] | select(.data >= "2026-09-15")] | min_by(.data) | {tasca: .tasca, dia: .data}')
q("Quina va ser l'última cosa que es va fer?",["tasca:s","qui:s"],[F],'[.tasques_fetes[] | select(.data <= "2026-09-15")] | max_by(.data) | {tasca: .tasca, qui: .qui}')
q("Qui s'encarrega de netejar l'aljub i quin dia?",["qui:s","dia:d"],[P],'first(.tasques_pendents[] | select(.tasca | ascii_downcase | contains("aljub"))) | {qui: .qui, dia: .data}')
q("Qui s'ocupa de la zona de la pèrgola?",["qui:s"],[P],'first(.tasques_pendents[] | select(.lloc | ascii_downcase | contains("pèrgola"))) | {qui: .qui}')
q("Quin dia s'ha d'adobar?",["dia:d"],[P],'first(.tasques_pendents[] | select(.tasca | ascii_downcase | contains("adobar"))) | {dia: .data}')
q("Quantes tasques té pendents l'Àngel?",["total:i"],[P],'{total: ([.tasques_pendents[] | select((.qui | ascii_downcase) == "àngel")] | length)}')
q("Quan es va arreglar la tanca?",["dia:d"],[F],'first(.tasques_fetes[] | select(.tasca | ascii_downcase | contains("tanca"))) | {dia: .data}')
q("Quants minuts de feina portem i quants quilos de compost hem afegit?",["minuts:n","quilos:n"],[F,"compost_afegit"],'{minuts: (([.tasques_fetes[] | .minuts] | add) // 0), quilos: (([.compost_afegit[] | .quilos] | add) // 0)}')
q("Quin temps farà demà a l'hort?",[ "previsio:s"],[],None)
q("Quant val la malla anti-ocells?",["euros:n"],[],None)

# ---- T2
S="collita_sembrada"; C="collita_recollida"
q("Quan es va sembrar el bròquil?",["dia:d"],[S],'first(.collita_sembrada[] | select(.cultiu | ascii_downcase | contains("bròquil"))) | {dia: .data}')
q("On hem posat les faves?",["bancal:s"],[S],'first(.collita_sembrada[] | select(.cultiu | ascii_downcase | contains("faves"))) | {bancal: .bancal}')
q("Qui va sembrar les raves?",["qui:s"],[S],'first(.collita_sembrada[] | select(.cultiu | ascii_downcase | contains("raves"))) | {qui: .qui}')
q("Quants quilos de tomàquet s'han collit en total?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | select(.cultiu | ascii_downcase | contains("tomàquet")) | .quilos] | add) // 0)}')
q("Quants quilos hem portat de l'hort?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | .quilos] | add) // 0)}')
q("Quantes llavors hem posat en terra?",["total:i"],[S],'{total: (.collita_sembrada | length)}')
q("Quantes collites hi ha apuntades?",["total:i"],[C],'{total: (.collita_recollida | length)}')
q("Què hem sembrat aquesta setmana?",["cultius:a"],[S],'{cultius: [.collita_sembrada[] | select(.data >= "2026-09-14" and .data <= "2026-09-20") | .cultiu]}')
q("Què vam sembrar dilluns passat?",["cultiu:s"],[S],'first(.collita_sembrada[] | select(.data == "2026-09-14")) | {cultiu: .cultiu}')
q("Què es va collir dissabte passat?",["cultiu:s"],[C],'first(.collita_recollida[] | select(.data == "2026-09-12")) | {cultiu: .cultiu}')
q("Quants quilos es van collir ahir?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | select(.data == "2026-09-14") | .quilos] | add) // 0)}')
q("Quants quilos hem collit els últims 7 dies?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | select(.data >= "2026-09-09" and .data <= "2026-09-15") | .quilos] | add) // 0)}')
q("Quants quilos es van collir al setembre?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | select(.data >= "2026-09-01" and .data <= "2026-09-30") | .quilos] | add) // 0)}')
q("Quant ha collit la Núria?",["quilos:n"],[C],'{quilos: (([.collita_recollida[] | select((.qui | ascii_downcase) == "núria") | .quilos] | add) // 0)}')
q("Qui ha fet la collita més gran?",["qui:s","quilos:n"],[C],'.collita_recollida | max_by(.quilos) | {qui: .qui, quilos: .quilos}')
q("Quina ha estat l'última collita?",["cultiu:s","dia:d"],[C],'[.collita_recollida[] | select(.data <= "2026-09-15")] | max_by(.data) | {cultiu: .cultiu, dia: .data}')
q("Quin és l'últim cultiu que hem sembrat?",["cultiu:s"],[S],'[.collita_sembrada[] | select(.data <= "2026-09-15")] | max_by(.data) | {cultiu: .cultiu}')
q("Què va ser el primer que vam sembrar?",["cultiu:s"],[S],'.collita_sembrada | min_by(.data) | {cultiu: .cultiu}')
q("Els naps estan al bancal 3?",["al_bancal_3:b"],[S],'first(.collita_sembrada[] | select(.cultiu | ascii_downcase | contains("naps"))) | {al_bancal_3: ((.bancal | ascii_downcase) == "bancal 3")}')
q("S'ha collit alguna carabassa aquest mes?",["collida:b"],[C],'{collida: (([.collita_recollida[] | select((.cultiu | ascii_downcase | contains("carabassa")) and .data >= "2026-09-01")] | length) > 0)}')
q("Ja hem pogut collir pastanagues?",["collida:b"],[C],'{collida: (([.collita_recollida[] | select(.cultiu | ascii_downcase | contains("pastanag"))] | length) > 0)}')
q("Quants bancals diferents fem servir?",["total:i"],[S],'{total: ([.collita_sembrada[] | .bancal] | unique | length)}')
q("Quins bancals tenen alguna cosa plantada?",["bancals:a"],[S],'{bancals: ([.collita_sembrada[] | .bancal] | unique)}')
q("Quants quilos de pebrot i quants de tomàquet portem?",["pebrots:n","tomaquets:n"],[C],'{pebrots: (([.collita_recollida[] | select(.cultiu | ascii_downcase | contains("pebrot")) | .quilos] | add) // 0), tomaquets: (([.collita_recollida[] | select(.cultiu | ascii_downcase | contains("tomàquet")) | .quilos] | add) // 0)}')
q("Quants quilos pesa de mitjana cada collita?",["mitjana:n"],[C],'{mitjana: ([.collita_recollida[] | .quilos] | add / length)}')
q("Quantes coses ha sembrat la Núria?",["total:i"],[S],'{total: ([.collita_sembrada[] | select((.qui | ascii_downcase) == "núria")] | length)}')
q("Què vam sembrar la setmana passada?",["cultius:a"],[S],'{cultius: [.collita_sembrada[] | select(.data >= "2026-09-07" and .data <= "2026-09-13") | .cultiu]}')
q("Quan vam collir l'última carabassa?",["dia:d"],[C],'[.collita_recollida[] | select(.cultiu | ascii_downcase | contains("carabassa"))] | max_by(.data) | {dia: .data}')
q("Quants quilos hem collit i quantes tasques hem fet a l'hort?",["quilos:n","tasques:i"],[C,F],'{quilos: (([.collita_recollida[] | .quilos] | add) // 0), tasques: (.tasques_fetes | length)}')
q("Quin preu té el quilo de tomàquet?",["euros:n"],[],None)
q("De quin color són les faves?",["color:s"],[],None)

# ---- T3
D="eines_disponibles"; L="eines_prestades"
q("Qui té la motoserra?",["qui:s"],[L],'first(.eines_prestades[] | select(.eina | ascii_downcase | contains("motoserra"))) | {qui: .qui_ho_te}')
q("Qui s'ha quedat el trepant?",["qui:s"],[L],'first(.eines_prestades[] | select(.eina | ascii_downcase | contains("trepant"))) | {qui: .qui_ho_te}')
q("Quan s'ha de tornar l'escala?",["dia:d"],[L],'first(.eines_prestades[] | select(.eina | ascii_downcase | contains("escala"))) | {dia: .retorn_previst}')
q("Des de quan té l'Íngrid l'escarificador?",["dia:d"],[L],'first(.eines_prestades[] | select((.qui_ho_te | ascii_downcase) == "íngrid" and (.eina | ascii_downcase | contains("escarificador")))) | {dia: .data_prestec}')
q("On guardem la regadora?",["lloc:s"],[D],'first(.eines_disponibles[] | select(.eina | ascii_downcase | contains("regadora"))) | {lloc: .lloc}')
q("Com està el carretó?",["estat:s"],[D],'first(.eines_disponibles[] | select(.eina | ascii_downcase | contains("carretó"))) | {estat: .estat}')
q("Quants tipus d'eines hi ha al cobert?",["total:i"],[D],'{total: (.eines_disponibles | length)}')
q("Quantes peces tenim al cobert?",["total:i"],[D],'{total: (([.eines_disponibles[] | .unitats] | add) // 0)}')
q("Quantes coses han sortit del cobert?",["total:i"],[L],'{total: (.eines_prestades | length)}')
q("Quines eines ens falten ara?",["eines:a"],[L],'{eines: [.eines_prestades[] | .eina]}')
q("Quines eines cal arreglar?",["eines:a"],[D],'{eines: [.eines_disponibles[] | select(.estat | ascii_downcase | contains("arreglar")) | .eina]}')
q("Quantes eines estan en bon estat?",["total:i"],[D],'{total: ([.eines_disponibles[] | select((.estat | ascii_downcase) == "bon estat")] | length)}')
q("Quantes eines té l'Íngrid?",["total:i"],[L],'{total: ([.eines_prestades[] | select((.qui_ho_te | ascii_downcase) == "íngrid")] | length)}')
q("Què té l'Íngrid?",["eines:a"],[L],'{eines: [.eines_prestades[] | select((.qui_ho_te | ascii_downcase) == "íngrid") | .eina]}')
q("Qui s'ho ha deixat per tornar?",["persones:a"],[L],'{persones: [.eines_prestades[] | select(.retorn_previst < "2026-09-15") | .qui_ho_te]}')
q("Quantes eines s'haurien d'haver tornat ja?",["total:i"],[L],'{total: ([.eines_prestades[] | select(.retorn_previst < "2026-09-15")] | length)}')
q("Què s'ha de tornar demà?",["eina:s"],[L],'first(.eines_prestades[] | select(.retorn_previst == "2026-09-16")) | {eina: .eina}')
q("Què s'ha de tornar aquesta setmana?",["eines:a"],[L],'{eines: [.eines_prestades[] | select(.retorn_previst >= "2026-09-14" and .retorn_previst <= "2026-09-20") | .eina]}')
q("Quines eines han de tornar la setmana que ve?",["eines:a"],[L],'{eines: [.eines_prestades[] | select(.retorn_previst >= "2026-09-21" and .retorn_previst <= "2026-09-27") | .eina]}')
q("Què es va deixar dissabte passat?",["eina:s"],[L],'first(.eines_prestades[] | select(.data_prestec == "2026-09-12")) | {eina: .eina}')
q("Què van agafar abans-d'ahir?",["eina:s"],[L],'first(.eines_prestades[] | select(.data_prestec == "2026-09-13")) | {eina: .eina}')
q("Quines eines han sortit els últims 7 dies?",["eines:a"],[L],'{eines: [.eines_prestades[] | select(.data_prestec >= "2026-09-09" and .data_prestec <= "2026-09-15") | .eina]}')
q("Quina eina fa més temps que és fora?",["eina:s","qui:s"],[L],'.eines_prestades | min_by(.data_prestec) | {eina: .eina, qui: .qui_ho_te}')
q("Quina serà la propera eina a tornar?",["eina:s"],[L],'[.eines_prestades[] | select(.retorn_previst >= "2026-09-15")] | min_by(.retorn_previst) | {eina: .eina}')
q("De quina eina tenim més unitats?",["eina:s","unitats:i"],[D],'.eines_disponibles | max_by(.unitats) | {eina: .eina, unitats: .unitats}')
q("Queda alguna pala al cobert?",["hi_ha:b"],[D],'{hi_ha: (([.eines_disponibles[] | select((.eina | ascii_downcase | contains("pala")) and .unitats > 0)] | length) > 0)}')
q("Ja ha tornat l'Òscar la pala?",["tornada:b"],[L],'{tornada: (([.eines_prestades[] | select((.qui_ho_te | ascii_downcase) == "òscar" and (.eina | ascii_downcase | contains("pala")))] | length) == 0)}')
q("Qui té el motocultor i fins quan?",["qui:s","dia:d"],[L],'first(.eines_prestades[] | select(.eina | ascii_downcase | contains("motocultor"))) | {qui: .qui_ho_te, dia: .retorn_previst}')
q("Quantes unitats de mitjana tenim de cada eina?",["mitjana:n"],[D],'{mitjana: ([.eines_disponibles[] | .unitats] | add / length)}')
q("Quantes eines estan fora i quantes tasques queden a l'hort?",["eines:i","tasques:i"],[L,P],'{eines: (.eines_prestades | length), tasques: (.tasques_pendents | length)}')
q("Quant val una motoserra nova?",["euros:n"],[],None)
q("Qui va comprar el carretó?",["qui:s"],[],None)

# ---- T4
CF="comandes_fetes"; CE="comandes_entregades"
q("Quant ha de pagar la Mercè pel cistell de fruita?",["euros:n"],[CF],'first(.comandes_fetes[] | select((.client | ascii_downcase | contains("mercè")) and (.producte | ascii_downcase | contains("fruita")))) | {euros: .euros}')
q("Quan va demanar l'oli l'Òscar?",["dia:d"],[CF],'first(.comandes_fetes[] | select((.client | ascii_downcase | contains("òscar")) and (.producte | ascii_downcase | contains("oli")))) | {dia: .data_comanda}')
q("Què ha demanat la Núria?",["producte:s"],[CF],'first(.comandes_fetes[] | select(.client | ascii_downcase | contains("núria"))) | {producte: .producte}')
q("Quin dia es va portar la mel a en Jordi?",["dia:d"],[CE],'first(.comandes_entregades[] | select((.client | ascii_downcase | contains("jordi")) and (.producte | ascii_downcase | contains("mel")))) | {dia: .data_entrega}')
q("Ja ha pagat l'Àngel el formatge?",["ha_pagat:b"],[CE],'first(.comandes_entregades[] | select((.client | ascii_downcase | contains("àngel")) and (.producte | ascii_downcase | contains("formatge")))) | {ha_pagat: .pagat}')
q("Qui s'ha deixat de pagar?",["clients:a"],[CE],'{clients: [.comandes_entregades[] | select(.pagat == false) | .client]}')
q("Quantes comandes hi ha per portar?",["total:i"],[CF],'{total: (.comandes_fetes | length)}')
q("Quantes comandes hem repartit ja?",["total:i"],[CE],'{total: (.comandes_entregades | length)}')
q("Quant val tot el que queda per portar?",["euros:n"],[CF],'{euros: (([.comandes_fetes[] | .euros] | add) // 0)}')
q("Quantes comandes de cistell de verdura hi ha pendents?",["total:i"],[CF],'{total: ([.comandes_fetes[] | select(.producte | ascii_downcase | contains("verdura"))] | length)}')
q("Quantes comandes ha fet la Mercè?",["total:i"],[CF],'{total: ([.comandes_fetes[] | select(.client | ascii_downcase | contains("mercè"))] | length)}')
q("Quant ha demanat en Jordi en total?",["euros:n"],[CF],'{euros: (([.comandes_fetes[] | select(.client | ascii_downcase | contains("jordi")) | .euros] | add) // 0)}')
q("Quantes comandes s'han portat sense cobrar?",["total:i"],[CE],'{total: ([.comandes_entregades[] | select(.pagat == false)] | length)}')
q("Què es va demanar ahir?",["productes:a"],[CF],'{productes: [.comandes_fetes[] | select(.data_comanda == "2026-09-14") | .producte]}')
q("Què s'ha demanat avui?",["productes:a"],[CF],'{productes: [.comandes_fetes[] | select(.data_comanda == "2026-09-15") | .producte]}')
q("Què es va demanar dissabte passat?",["producte:s"],[CF],'first(.comandes_fetes[] | select(.data_comanda == "2026-09-12")) | {producte: .producte}')
q("Quantes comandes hem entregat aquesta setmana?",["total:i"],[CE],'{total: ([.comandes_entregades[] | select(.data_entrega >= "2026-09-14" and .data_entrega <= "2026-09-20")] | length)}')
q("Què es va entregar abans-d'ahir?",["producte:s"],[CE],'first(.comandes_entregades[] | select(.data_entrega == "2026-09-13")) | {producte: .producte}')
q("Quantes comandes hem portat els últims 7 dies?",["total:i"],[CE],'{total: ([.comandes_entregades[] | select(.data_entrega >= "2026-09-09" and .data_entrega <= "2026-09-15")] | length)}')
q("Quants diners es van demanar la setmana passada?",["euros:n"],[CF],'{euros: (([.comandes_fetes[] | select(.data_comanda >= "2026-09-07" and .data_comanda <= "2026-09-13") | .euros] | add) // 0)}')
q("Quina és la comanda més cara?",["producte:s","client:s"],[CF],'.comandes_fetes | max_by(.euros) | {producte: .producte, client: .client}')
q("Qui ha fet la comanda més barata?",["client:s"],[CF],'.comandes_fetes | min_by(.euros) | {client: .client}')
q("Quina va ser l'última entrega?",["producte:s","client:s"],[CE],'[.comandes_entregades[] | select(.data_entrega <= "2026-09-15")] | max_by(.data_entrega) | {producte: .producte, client: .client}')
q("Quina comanda fa més dies que espera?",["producte:s","client:s"],[CF],'.comandes_fetes | min_by(.data_comanda) | {producte: .producte, client: .client}')
q("Quants euros val una comanda de mitjana?",["mitjana:n"],[CF],'{mitjana: ([.comandes_fetes[] | .euros] | add / length)}')
q("Ja s'ha dut el pa a la Úrsula?",["entregat:b"],[CE],'{entregat: (([.comandes_entregades[] | select((.client | ascii_downcase | contains("úrsula")) and (.producte | ascii_downcase | contains("pa de")))] | length) > 0)}')
q("L'Èlia té alguna comanda per rebre?",["pendent:b"],[CF],'{pendent: (([.comandes_fetes[] | select(.client | ascii_downcase | contains("èlia"))] | length) > 0)}')
q("Quant val la mel de l'Èlia i quan la va demanar?",["euros:n","dia:d"],[CF],'first(.comandes_fetes[] | select((.client | ascii_downcase | contains("èlia")) and (.producte | ascii_downcase | contains("mel")))) | {euros: .euros, dia: .data_comanda}')
q("Quants quilos de tomàquet hem collit i quantes comandes falta portar?",["quilos:n","comandes:i"],[C,CF],'{quilos: (([.collita_recollida[] | select(.cultiu | ascii_downcase | contains("tomàquet")) | .quilos] | add) // 0), comandes: (.comandes_fetes | length)}')
q("Quanta gent vindrà al mercat dissabte?",["persones:i"],[],None)

# ---- T5
A="compost_afegit"; U="compost_usat"
q("Qui va portar les closques d'ou?",["qui:s"],[A],'first(.compost_afegit[] | select(.material | ascii_downcase | contains("closques"))) | {qui: .qui}')
q("Quants quilos de fulles seques s'han afegit?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | select(.material | ascii_downcase | contains("fulles")) | .quilos] | add) // 0)}')
q("Quant marro de cafè hem aportat?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | select(.material | ascii_downcase | contains("marro")) | .quilos] | add) // 0)}')
q("Quant compost ha anat al bancal 1?",["quilos:n"],[U],'{quilos: (([.compost_usat[] | select((.bancal | ascii_downcase) == "bancal 1") | .quilos] | add) // 0)}')
q("Quin dia vam abonar el bancal 4?",["dia:d"],[U],'first(.compost_usat[] | select((.bancal | ascii_downcase) == "bancal 4")) | {dia: .data}')
q("Qui va escampar compost ahir?",["qui:s"],[U],'first(.compost_usat[] | select(.data == "2026-09-14")) | {qui: .qui}')
q("Quants quilos hem aportat en total?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | .quilos] | add) // 0)}')
q("Quants quilos hem gastat en total?",["quilos:n"],[U],'{quilos: (([.compost_usat[] | .quilos] | add) // 0)}')
q("Quantes vegades hem tirat coses al compostador?",["total:i"],[A],'{total: (.compost_afegit | length)}')
q("Quants cops hem tret compost?",["total:i"],[U],'{total: (.compost_usat | length)}')
q("Què ha portat la Núria?",["materials:a"],[A],'{materials: ([.compost_afegit[] | select((.qui | ascii_downcase) == "núria") | .material] | unique)}')
q("Quins materials hi tirem?",["materials:a"],[A],'{materials: ([.compost_afegit[] | .material] | unique)}')
q("Quins bancals han rebut compost?",["bancals:a"],[U],'{bancals: ([.compost_usat[] | .bancal] | unique)}')
q("Quantes vegades ha portat herba l'Àngel?",["total:i"],[A],'{total: ([.compost_afegit[] | select(((.qui | ascii_downcase) == "àngel") and (.material | ascii_downcase | contains("herba")))] | length)}')
q("Quant s'ha afegit la setmana passada?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | select(.data >= "2026-09-07" and .data <= "2026-09-13") | .quilos] | add) // 0)}')
q("Quant vam portar ahir?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | select(.data == "2026-09-14") | .quilos] | add) // 0)}')
q("Quants quilos hem escampat els últims 7 dies?",["quilos:n"],[U],'{quilos: (([.compost_usat[] | select(.data >= "2026-09-09" and .data <= "2026-09-15") | .quilos] | add) // 0)}')
q("Quant es va afegir el mes passat?",["quilos:n"],[A],'{quilos: (([.compost_afegit[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .quilos] | add) // 0)}')
q("Quin material ha pesat més en una aportació?",["material:s","quilos:n"],[A],'.compost_afegit | max_by(.quilos) | {material: .material, quilos: .quilos}')
q("Qui va treure més compost d'un cop?",["qui:s"],[U],'.compost_usat | max_by(.quilos) | {qui: .qui}')
q("Quina va ser l'última aportació?",["material:s","qui:s"],[A],'[.compost_afegit[] | select(.data <= "2026-09-15")] | max_by(.data) | {material: .material, qui: .qui}')
q("A quin bancal vam abonar per última vegada?",["bancal:s","quilos:n"],[U],'[.compost_usat[] | select(.data <= "2026-09-15")] | max_by(.data) | {bancal: .bancal, quilos: .quilos}')
q("Quin bancal en va rebre menys?",["bancal:s"],[U],'.compost_usat | min_by(.quilos) | {bancal: .bancal}')
q("Quants quilos s'afegeixen de mitjana cada cop?",["mitjana:n"],[A],'{mitjana: ([.compost_afegit[] | .quilos] | add / length)}')
q("S'ha afegit res al compostador avui?",["afegit:b"],[A],'{afegit: (([.compost_afegit[] | select(.data == "2026-09-15")] | length) > 0)}')
q("L'Èlia ja ha escampat compost?",["escampat:b"],[U],'{escampat: (([.compost_usat[] | select((.qui | ascii_downcase) == "èlia")] | length) > 0)}')
q("Quant ha portat la Núria i quantes vegades?",["quilos:n","vegades:i"],[A],'{quilos: (([.compost_afegit[] | select((.qui | ascii_downcase) == "núria") | .quilos] | add) // 0), vegades: ([.compost_afegit[] | select((.qui | ascii_downcase) == "núria")] | length)}')
q("Quants quilos de compost hem aportat i quants litres hem recarregat d'aigua?",["quilos:n","litres:n"],[A,"aigua_recarregues"],'{quilos: (([.compost_afegit[] | .quilos] | add) // 0), litres: (([.aigua_recarregues[] | .litres] | add) // 0)}')
q("Quina temperatura fa el munt de compost?",["graus:n"],[],None)
q("Quant compost queda al munt ara?",["quilos:n"],[],None)

# ---- T6
LE="aigua_lectures"; RE="aigua_recarregues"
q("Quants litres va apuntar l'Àngel ahir?",["litres:n"],[LE],'first(.aigua_lectures[] | select((.qui | ascii_downcase) == "àngel" and .data == "2026-09-14")) | {litres: .litres}')
q("Quants litres hi havia a la cisterna el 28 d'agost?",["litres:n"],[LE],'first(.aigua_lectures[] | select((.diposit | ascii_downcase) == "cisterna" and .data == "2026-08-28")) | {litres: .litres}')
q("Qui va mirar el dipòsit petit el 5 de setembre?",["qui:s"],[LE],'first(.aigua_lectures[] | select((.diposit | ascii_downcase) == "dipòsit petit" and .data == "2026-09-05")) | {qui: .qui}')
q("D'on venia l'aigua que es va posar ahir?",["origen:s"],[RE],'first(.aigua_recarregues[] | select(.data == "2026-09-14")) | {origen: .origen}')
q("Quants litres es van posar a la cisterna el 30 d'agost?",["litres:n"],[RE],'first(.aigua_recarregues[] | select((.diposit | ascii_downcase) == "cisterna" and .data == "2026-08-30")) | {litres: .litres}')
q("Qui va llegir el dipòsit gran el 10 de setembre?",["qui:s"],[LE],'first(.aigua_lectures[] | select((.diposit | ascii_downcase) == "dipòsit gran" and .data == "2026-09-10")) | {qui: .qui}')
q("Quantes vegades s'ha mirat el nivell?",["total:i"],[LE],'{total: (.aigua_lectures | length)}')
q("Quantes vegades hem omplert dipòsits?",["total:i"],[RE],'{total: (.aigua_recarregues | length)}')
q("Quants litres hem afegit en total?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | .litres] | add) // 0)}')
q("Quanta aigua de pluja hem recollit?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.origen | ascii_downcase | contains("pluja")) | .litres] | add) // 0)}')
q("Quants cops ha vingut el camió?",["total:i"],[RE],'{total: ([.aigua_recarregues[] | select(.origen | ascii_downcase | contains("camió"))] | length)}')
q("Quantes lectures ha fet la Núria?",["total:i"],[LE],'{total: ([.aigua_lectures[] | select((.qui | ascii_downcase) == "núria")] | length)}')
q("Quins dipòsits s'han omplert amb aigua de pou?",["dipositos:a"],[RE],'{dipositos: ([.aigua_recarregues[] | select(.origen | ascii_downcase | contains("pou")) | .diposit] | unique)}')
q("Quants litres vam afegir la setmana passada?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.data >= "2026-09-07" and .data <= "2026-09-13") | .litres] | add) // 0)}')
q("Quants litres hem afegit aquesta setmana?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.data >= "2026-09-14" and .data <= "2026-09-20") | .litres] | add) // 0)}')
q("Quants litres vam recarregar els últims 7 dies?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.data >= "2026-09-09" and .data <= "2026-09-15") | .litres] | add) // 0)}')
q("Quants litres hem afegit a l'agost?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .litres] | add) // 0)}')
q("Quants litres es van afegir divendres passat?",["litres:n"],[RE],'{litres: (([.aigua_recarregues[] | select(.data == "2026-09-11") | .litres] | add) // 0)}')
q("Quin dipòsit ha tingut la lectura més baixa?",["diposit:s","litres:n"],[LE],'.aigua_lectures | min_by(.litres) | {diposit: .diposit, litres: .litres}')
q("Quin dia es va veure el nivell més alt?",["dia:d","litres:n"],[LE],'.aigua_lectures | max_by(.litres) | {dia: .data, litres: .litres}')
q("Quina ha estat l'última lectura?",["diposit:s","litres:n"],[LE],'[.aigua_lectures[] | select(.data <= "2026-09-15")] | max_by(.data) | {diposit: .diposit, litres: .litres}')
q("Quina és la darrera recàrrega?",["diposit:s","litres:n"],[RE],'[.aigua_recarregues[] | select(.data <= "2026-09-15")] | max_by(.data) | {diposit: .diposit, litres: .litres}')
q("Quan va ser la recàrrega més gran i d'on venia?",["dia:d","origen:s"],[RE],'.aigua_recarregues | max_by(.litres) | {dia: .data, origen: .origen}')
q("Quan es va omplir per última vegada el dipòsit petit?",["dia:d"],[RE],'[.aigua_recarregues[] | select((.diposit | ascii_downcase) == "dipòsit petit")] | max_by(.data) | {dia: .data}')
q("Avui s'ha afegit aigua?",["afegida:b"],[RE],'{afegida: (([.aigua_recarregues[] | select(.data == "2026-09-15")] | length) > 0)}')
q("Algú ha mirat la cisterna aquesta setmana?",["mirada:b"],[LE],'{mirada: (([.aigua_lectures[] | select((.diposit | ascii_downcase) == "cisterna" and .data >= "2026-09-14" and .data <= "2026-09-20")] | length) > 0)}')
q("Van carregar aigua de pou dissabte passat?",["carregada:b"],[RE],'{carregada: (([.aigua_recarregues[] | select(.data == "2026-09-12" and (.origen | ascii_downcase | contains("pou")))] | length) > 0)}')
q("Quants litres hi havia de mitjana a les lectures?",["mitjana:n"],[LE],'{mitjana: ([.aigua_lectures[] | .litres] | add / length)}')
q("Qui va mirar el nivell abans-d'ahir?",["qui:s"],[LE],'first(.aigua_lectures[] | select(.data == "2026-09-13")) | {qui: .qui}')
q("Quan va venir l'últim camió i quants litres va deixar?",["dia:d","litres:n"],[RE],'[.aigua_recarregues[] | select(.origen | ascii_downcase | contains("camió"))] | max_by(.data) | {dia: .data, litres: .litres}')
q("Quant val el camió d'aigua?",["euros:n"],[],None)
q("Quan plourà?",["dia:d"],[],None)

def schema(props):
    ps={}
    for p in props:
        n,t=p.split(":")
        if t=="d": ps[n]={"type":"string","description":"AAAA-MM-DD"}
        elif t=="s": ps[n]={"type":"string"}
        elif t=="n": ps[n]={"type":"number"}
        elif t=="i": ps[n]={"type":"integer"}
        elif t=="b": ps[n]={"type":"boolean"}
        elif t=="a": ps[n]={"type":"array","items":{"type":"string"}}
    return {"type":"object","properties":ps,"required":list(ps)}

def lowacc(x):
    if isinstance(x,str): return x.translate(str.maketrans("ÈÉÀÁÒÓÚÍÏÜ","èéàáòóúíïü"))
    if isinstance(x,list): return [lowacc(i) for i in x]
    if isinstance(x,dict): return {k:lowacc(v) for k,v in x.items()}
    return x
JQ=["nix","run","nixpkgs#jq","--"]
kept=[];dropped=0
for (question,props,queries,f) in EX:
    sc=schema(props)
    if f is None:
        kept.append({"question":question,"schema":sc,"queries":[],"filter":None}); continue
    inp={n:lowacc(Q[n][1]) for n in queries}
    r=subprocess.run(JQ+["-c",f],input=json.dumps(inp),capture_output=True,text=True)
    ok=False
    if r.returncode==0:
        try:
            o=json.loads(r.stdout)
            ok=isinstance(o,dict) and list(o)==list(sc["properties"]) and all(v is not None for v in o.values())
        except Exception: pass
    print(("OK  " if ok else "FAIL"),question,"->",r.stdout.strip(),r.stderr.strip()[:100])
    if ok: kept.append({"question":question,"schema":sc,"queries":queries,"filter":f})
    else: dropped+=1
out={"date":DATE,"tools":[{"name":n,"queries":[{"name":k,"description":Q[k][0],"records":Q[k][1]} for k in qs]} for n,qs in TOOLS],"examples":kept}
json.dump(out,open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t35.json","w"),ensure_ascii=False,indent=1)
print("done",len(kept),"dropped",dropped)
