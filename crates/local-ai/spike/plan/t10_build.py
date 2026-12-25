import json, subprocess, sys

OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t10.json"
DATE = "2027-06-08"


def recs(fields, rows):
    return [dict(zip(fields, r)) for r in rows]


T = {"s": {"type": "string"}, "n": {"type": "number"}, "i": {"type": "integer"},
     "b": {"type": "boolean"}, "a": {"type": "array", "items": {"type": "string"}},
     "d": {"type": "string", "description": "AAAA-MM-DD"}}


def E(q, sch, qs, f):
    props = {k: dict(T[v]) for k, v in sch.items()}
    return {"question": q,
            "schema": {"type": "object", "properties": props, "required": list(props)},
            "queries": qs, "filter": f}


def U(q, sch):
    return E(q, sch, [], None)


Q = {}
tools = []

# ---------------- Tool 1: colla castellera ----------------
Q["assajos"] = recs(["data", "lloc", "tipus", "apuntats", "cap_de_colla"], [
    ["2027-05-14", "Pavelló Municipal", "pinya", 62, "Jordi Ferrer"],
    ["2027-05-21", "Local de la colla", "tronc", 34, "Marta Puig"],
    ["2027-05-28", "Pavelló Municipal", "general", 88, "Jordi Ferrer"],
    ["2027-06-02", "Plaça de l'Església", "general", 95, "Marta Puig"],
    ["2027-06-04", "Local de la colla", "tronc", 41, "Pere Soler"],
    ["2027-06-07", "Pavelló Municipal", "pinya", 70, "Jordi Ferrer"],
    ["2027-06-08", "Plaça de l'Església", "general", 102, "Marta Puig"],
    ["2027-06-11", "Local de la colla", "tronc", 37, "Pere Soler"],
    ["2027-06-15", "Pavelló Municipal", "general", 90, "Jordi Ferrer"],
    ["2027-06-22", "Plaça de l'Església", "pinya", 75, "Marta Puig"],
])
Q["actuacions"] = recs(["data", "placa", "castell_principal", "resultat", "colles"], [
    ["2027-05-16", "Plaça Major", "3de7", "descarregat", ["Colla Vella", "Nois del Pla"]],
    ["2027-05-30", "Plaça del Mercat", "4de7", "carregat", ["Colla Vella"]],
    ["2027-06-06", "Plaça Major", "2de7", "descarregat", ["Nois del Pla", "Castellers del Riu"]],
    ["2027-06-12", "Plaça Major", "3de7", "pendent", ["Colla Vella", "Nois del Pla"]],
    ["2027-06-27", "Plaça de la Vila", "4de7", "pendent", ["Colla Vella", "Castellers del Riu"]],
    ["2027-07-04", "Plaça del Mercat", "5de7", "pendent", ["Nois del Pla"]],
])
tools.append({"name": "Colla castellera", "queries": [
    {"name": "assajos", "description": "Els assajos de la colla: de cadascun torna la data, el lloc, el tipus (pinya, tronc o general), quanta gent s'hi ha apuntat i qui dirigeix l'assaig.", "records": Q["assajos"]},
    {"name": "actuacions", "description": "Les actuacions de la colla: de cadascuna torna la data, la plaça, el castell principal, com ha acabat (o si és pendent) i la llista de colles convidades.", "records": Q["actuacions"]},
]})

ex1 = [
    E("On assagem el divendres 11 de juny?", {"lloc": "s"}, ["assajos"],
      r'''first(.assajos[] | select(.data == "2027-06-11")) | {lloc: .lloc}'''),
    E("Quanta gent s'havia apuntat a l'assaig del 2 de juny?", {"apuntats": "i"}, ["assajos"],
      r'''first(.assajos[] | select(.data == "2027-06-02")) | {apuntats: .apuntats}'''),
    E("Qui porta l'assaig del 22 de juny?", {"responsable": "s"}, ["assajos"],
      r'''first(.assajos[] | select(.data == "2027-06-22")) | {responsable: .cap_de_colla}'''),
    E("Quin castell hem de provar a l'actuació del 30 de maig?", {"castell": "s"}, ["actuacions"],
      r'''first(.actuacions[] | select(.data == "2027-05-30")) | {castell: .castell_principal}'''),
    E("Com va anar l'actuació del 16 de maig?", {"resultat": "s"}, ["actuacions"],
      r'''first(.actuacions[] | select(.data == "2027-05-16")) | {resultat: .resultat}'''),
    E("Quines colles vénen el 27 de juny?", {"colles": "a"}, ["actuacions"],
      r'''first(.actuacions[] | select(.data == "2027-06-27")) | {colles: .colles}'''),
    E("A quina plaça actuem el 4 de juliol?", {"placa": "s"}, ["actuacions"],
      r'''first(.actuacions[] | select(.data == "2027-07-04")) | {placa: .placa}'''),
    E("Quants assajos tenim a la plaça de l'Església?", {"total": "i"}, ["assajos"],
      r'''{total: ([.assajos[] | select((.lloc | ascii_downcase) == "plaça de l'església")] | length)}'''),
    E("Quantes actuacions tenim apuntades en total?", {"total": "i"}, ["actuacions"],
      r'''{total: (.actuacions | length)}'''),
    E("Quants dels assajos són de tronc?", {"total": "i"}, ["assajos"],
      r'''{total: ([.assajos[] | select((.tipus | ascii_downcase) == "tronc")] | length)}'''),
    E("Quantes actuacions han acabat descarregades?", {"total": "i"}, ["actuacions"],
      r'''{total: ([.actuacions[] | select((.resultat | ascii_downcase) == "descarregat")] | length)}'''),
    E("Sumant tots els assajos generals, quanta gent s'hi ha apuntat?", {"apuntats": "n"}, ["assajos"],
      r'''{apuntats: (([.assajos[] | select((.tipus | ascii_downcase) == "general") | .apuntats] | add) // 0)}'''),
    E("Quina és la mitjana d'apuntats als assajos de pinya?", {"mitjana": "n"}, ["assajos"],
      r'''{mitjana: ([.assajos[] | select((.tipus | ascii_downcase) == "pinya") | .apuntats] | add / length)}'''),
    E("Quanta gent hi ha apuntada en total als assajos que porta en Jordi?", {"apuntats": "n"}, ["assajos"],
      r'''{apuntats: (([.assajos[] | select(.cap_de_colla | ascii_downcase | contains("jordi")) | .apuntats] | add) // 0)}'''),
    E("De mitjana, quants apuntats tenen els assajos de la Marta?", {"mitjana": "n"}, ["assajos"],
      r'''{mitjana: ([.assajos[] | select(.cap_de_colla | ascii_downcase | contains("marta")) | .apuntats] | add / length)}'''),
    E("Passa'm les dates dels assajos que fem al pavelló", {"dates": "a"}, ["assajos"],
      r'''{dates: [.assajos[] | select(.lloc | ascii_downcase | contains("pavelló")) | .data]}'''),
    E("En quines actuacions ve la Colla Vella? Digues-me els dies", {"dies": "a"}, ["actuacions"],
      r'''{dies: [.actuacions[] | select(any(.colles[]; ascii_downcase == "colla vella")) | .data]}'''),
    E("A quines places ens queden actuacions per fer?", {"places": "a"}, ["actuacions"],
      r'''{places: ([.actuacions[] | select((.resultat | ascii_downcase) == "pendent") | .placa] | unique)}'''),
    E("Qui ha portat assajos de tronc?", {"noms": "a"}, ["assajos"],
      r'''{noms: ([.assajos[] | select((.tipus | ascii_downcase) == "tronc") | .cap_de_colla] | unique)}'''),
    E("Quin ha estat l'assaig amb més gent?", {"data": "d", "apuntats": "i"}, ["assajos"],
      r'''.assajos | max_by(.apuntats) | {data: .data, apuntats: .apuntats}'''),
    E("Quan és el pròxim assaig i on?", {"data": "d", "lloc": "s"}, ["assajos"],
      r'''[.assajos[] | select(.data >= "2027-06-08")] | min_by(.data) | {data: .data, lloc: .lloc}'''),
    E("Quan va ser l'últim assaig de pinya?", {"data": "d"}, ["assajos"],
      r'''[.assajos[] | select((.tipus | ascii_downcase) == "pinya" and .data <= "2027-06-08")] | max_by(.data) | {data: .data}'''),
    E("Assagem avui?", {"assaig_avui": "b"}, ["assajos"],
      r'''{assaig_avui: any(.assajos[]; .data == "2027-06-08")}'''),
    E("Quants assajos tenim aquesta setmana?", {"total": "i"}, ["assajos"],
      r'''{total: ([.assajos[] | select(.data >= "2027-06-07" and .data <= "2027-06-13")] | length)}'''),
    E("On assagem la setmana que ve?", {"llocs": "a"}, ["assajos"],
      r'''{llocs: [.assajos[] | select(.data >= "2027-06-14" and .data <= "2027-06-20") | .lloc]}'''),
    E("Quanta gent s'ha apuntat als assajos dels últims 7 dies?", {"apuntats": "n"}, ["assajos"],
      r'''{apuntats: (([.assajos[] | select(.data >= "2027-06-02" and .data <= "2027-06-08") | .apuntats] | add) // 0)}'''),
    E("On és l'assaig d'avui i quanta gent hi ha apuntada?", {"lloc": "s", "apuntats": "i"}, ["assajos"],
      r'''first(.assajos[] | select(.data == "2027-06-08")) | {lloc: .lloc, apuntats: .apuntats}'''),
    E("Quants assajos de pinya hi ha i quina mitjana d'apuntats tenen?", {"total": "i", "mitjana": "n"}, ["assajos"],
      r'''{total: ([.assajos[] | select((.tipus | ascii_downcase) == "pinya")] | length), mitjana: ([.assajos[] | select((.tipus | ascii_downcase) == "pinya") | .apuntats] | add / length)}'''),
    E("Quan toquen els castells de la festa major i quin castell hi fem?", {"dia": "d", "castell": "s"}, ["programa", "actuacions"],
      r'''{dia: (first(.programa[] | select(.acte | ascii_downcase | contains("castells"))) | .data), castell: (first(.actuacions[] | select(.data == "2027-06-12")) | .castell_principal)}'''),
    U("Qui porta la senyera a l'actuació de la plaça Major?", {"portador": "s"}),
]

# ---------------- Tool 2: festa major ----------------
Q["programa"] = recs(["data", "hora", "acte", "lloc", "preu"], [
    ["2027-06-04", "20:00", "Pregó de la festa major", "Balcó de l'Ajuntament", 0],
    ["2027-06-05", "12:00", "Gegants i capgrossos", "Plaça Major", 0],
    ["2027-06-06", "22:30", "Ball de nit amb orquestra", "Pavelló Municipal", 8],
    ["2027-06-09", "19:00", "Concurs de paelles", "Parc de la Font", 6],
    ["2027-06-10", "11:00", "Taller de circ per a infants", "Parc de la Font", 0],
    ["2027-06-11", "23:00", "Concert de rumba", "Pavelló Municipal", 10],
    ["2027-06-12", "12:30", "Actuació de castells", "Plaça Major", 0],
    ["2027-06-12", "22:00", "Sopar popular", "Pavelló Municipal", 12],
    ["2027-06-13", "18:30", "Cercavila de bèsties", "Carrer Gran", 0],
    ["2027-06-13", "23:45", "Castell de focs", "Platja", 0],
    ["2027-06-19", "17:00", "Torneig de futbolí", "Casal de Joves", 3],
    ["2027-07-03", "21:00", "Havaneres", "Plaça Major", 4],
])
tools.append({"name": "Festa major", "queries": [
    {"name": "programa", "description": "El programa de la festa major: de cada acte torna el dia, l'hora, el nom de l'acte, el lloc on es fa i el preu de l'entrada en euros (0 si és gratuït).", "records": Q["programa"]}]})

ex2 = [
    E("A quina hora és el concurs de paelles?", {"hora": "s"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("paelles"))) | {hora: .hora}'''),
    E("On fan el ball de nit?", {"lloc": "s"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("ball de nit"))) | {lloc: .lloc}'''),
    E("Quant val l'entrada del concert de rumba?", {"euros": "n"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("rumba"))) | {euros: .preu}'''),
    E("Quin dia hi ha el castell de focs?", {"dia": "d"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("castell de focs"))) | {dia: .data}'''),
    E("Què hi ha el 19 de juny?", {"acte": "s"}, ["programa"],
      r'''first(.programa[] | select(.data == "2027-06-19")) | {acte: .acte}'''),
    E("A quina hora surt la cercavila?", {"hora": "s"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("cercavila"))) | {hora: .hora}'''),
    E("On és el taller de circ?", {"lloc": "s"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("circ"))) | {lloc: .lloc}'''),
    E("Quants actes hi ha en total al programa?", {"total": "i"}, ["programa"],
      r'''{total: (.programa | length)}'''),
    E("Quants actes són gratuïts?", {"total": "i"}, ["programa"],
      r'''{total: ([.programa[] | select(.preu == 0)] | length)}'''),
    E("Quants actes es fan al pavelló?", {"total": "i"}, ["programa"],
      r'''{total: ([.programa[] | select(.lloc | ascii_downcase | contains("pavelló"))] | length)}'''),
    E("Quants actes hi ha a la plaça Major?", {"total": "i"}, ["programa"],
      r'''{total: ([.programa[] | select((.lloc | ascii_downcase) == "plaça major")] | length)}'''),
    E("Quant costaria anar a tots els actes de pagament?", {"euros": "n"}, ["programa"],
      r'''{euros: (([.programa[] | select(.preu > 0) | .preu] | add) // 0)}'''),
    E("Quin és el preu mitjà dels actes del pavelló?", {"mitjana": "n"}, ["programa"],
      r'''{mitjana: ([.programa[] | select(.lloc | ascii_downcase | contains("pavelló")) | .preu] | add / length)}'''),
    E("Si vaig al ball de nit i al sopar popular, quant em gasto?", {"euros": "n"}, ["programa"],
      r'''{euros: (([.programa[] | select(.acte | ascii_downcase | (contains("ball de nit") or contains("sopar"))) | .preu] | add) // 0)}'''),
    E("Quant val tot el que hi ha dissabte i diumenge d'aquesta setmana?", {"euros": "n"}, ["programa"],
      r'''{euros: (([.programa[] | select(.data >= "2027-06-12" and .data <= "2027-06-13") | .preu] | add) // 0)}'''),
    E("Quins actes gratuïts hi ha a la plaça Major?", {"actes": "a"}, ["programa"],
      r'''{actes: [.programa[] | select((.lloc | ascii_downcase) == "plaça major" and .preu == 0) | .acte]}'''),
    E("Digues-me els actes que costen més de 5 euros", {"actes": "a"}, ["programa"],
      r'''{actes: [.programa[] | select(.preu > 5) | .acte]}'''),
    E("En quins llocs hi ha activitats?", {"llocs": "a"}, ["programa"],
      r'''{llocs: ([.programa[] | .lloc] | unique)}'''),
    E("Quins actes comencen a partir de dos quarts d'onze de la nit?", {"actes": "a"}, ["programa"],
      r'''{actes: [.programa[] | select(.hora >= "22:30") | .acte]}'''),
    E("Quin és l'acte més car?", {"acte": "s", "euros": "n"}, ["programa"],
      r'''.programa | max_by(.preu) | {acte: .acte, euros: .preu}'''),
    E("Quin és el següent acte i quin dia és?", {"acte": "s", "dia": "d"}, ["programa"],
      r'''[.programa[] | select(.data >= "2027-06-08")] | min_by(.data) | {acte: .acte, dia: .data}'''),
    E("Quin va ser l'últim acte que ja s'ha fet?", {"acte": "s", "dia": "d"}, ["programa"],
      r'''[.programa[] | select(.data <= "2027-06-08")] | max_by(.data) | {acte: .acte, dia: .data}'''),
    E("Què hi ha demà?", {"actes": "a"}, ["programa"],
      r'''{actes: [.programa[] | select(.data == "2027-06-09") | .acte]}'''),
    E("Quins actes hi ha aquesta setmana?", {"actes": "a"}, ["programa"],
      r'''{actes: [.programa[] | select(.data >= "2027-06-07" and .data <= "2027-06-13") | .acte]}'''),
    E("Quants actes hi ha la setmana que ve?", {"total": "i"}, ["programa"],
      r'''{total: ([.programa[] | select(.data >= "2027-06-14" and .data <= "2027-06-20")] | length)}'''),
    E("Quants actes es van fer la setmana passada?", {"total": "i"}, ["programa"],
      r'''{total: ([.programa[] | select(.data >= "2027-05-31" and .data <= "2027-06-06")] | length)}'''),
    E("A quina hora i on és el sopar popular?", {"hora": "s", "lloc": "s"}, ["programa"],
      r'''first(.programa[] | select(.acte | ascii_downcase | contains("sopar"))) | {hora: .hora, lloc: .lloc}'''),
    E("Quants actes hi ha dissabte 12 i quant costen en total?", {"total": "i", "euros": "n"}, ["programa"],
      r'''{total: ([.programa[] | select(.data == "2027-06-12")] | length), euros: (([.programa[] | select(.data == "2027-06-12") | .preu] | add) // 0)}'''),
    E("On és la ballada del 13 de juny i a quina hora surt la cercavila?", {"lloc": "s", "hora": "s"}, ["ballades", "programa"],
      r'''{lloc: (first(.ballades[] | select(.data == "2027-06-13")) | .lloc), hora: (first(.programa[] | select(.acte | ascii_downcase | contains("cercavila"))) | .hora)}'''),
    U("Quin grup toca al concert de rumba?", {"grup": "s"}),
]

# ---------------- Tool 3: sardanes ----------------
Q["ballades"] = recs(["data", "lloc", "cobla", "balladors", "euros_cobla"], [
    ["2027-05-02", "Plaça Nova", "Cobla Tramuntana", 48, 900],
    ["2027-05-09", "Parc del Riu", "Cobla Rosada", 35, 850],
    ["2027-05-16", "Plaça Nova", "Cobla Tramuntana", 52, 900],
    ["2027-05-30", "Passeig Marítim", "Cobla Mediterrània", 60, 1100],
    ["2027-06-06", "Plaça Nova", "Cobla Rosada", 44, 850],
    ["2027-06-13", "Casal d'Avis", "Cobla Els Segadors", 28, 700],
    ["2027-06-20", "Parc del Riu", "Cobla Tramuntana", 40, 900],
    ["2027-06-27", "Passeig Marítim", "Cobla Mediterrània", 65, 1200],
    ["2027-07-04", "Plaça Nova", "Cobla Rosada", 50, 850],
    ["2027-07-11", "Casal d'Avis", "Cobla Els Segadors", 30, 700],
])
tools.append({"name": "Ballades de sardanes", "queries": [
    {"name": "ballades", "description": "Les ballades de sardanes: de cadascuna torna el dia, el lloc, la cobla que toca, quants balladors hi ha (comptats o previstos) i quant cobra la cobla en euros.", "records": Q["ballades"]}]})

ex3 = [
    E("Quina cobla toca el 20 de juny?", {"cobla": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-06-20")) | {cobla: .cobla}'''),
    E("On és la ballada del 13 de juny?", {"lloc": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-06-13")) | {lloc: .lloc}'''),
    E("Quanta gent va ballar el 30 de maig?", {"balladors": "i"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-05-30")) | {balladors: .balladors}'''),
    E("Quant cobra la cobla de la ballada del 4 de juliol?", {"euros": "n"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-07-04")) | {euros: .euros_cobla}'''),
    E("On ballàvem el 9 de maig?", {"lloc": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-05-09")) | {lloc: .lloc}'''),
    E("Quants balladors s'esperen el 27 de juny?", {"balladors": "i"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-06-27")) | {balladors: .balladors}'''),
    E("Qui tocarà l'11 de juliol?", {"cobla": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-07-11")) | {cobla: .cobla}'''),
    E("Quantes ballades tenim apuntades?", {"total": "i"}, ["ballades"],
      r'''{total: (.ballades | length)}'''),
    E("Quantes vegades toca la Tramuntana?", {"total": "i"}, ["ballades"],
      r'''{total: ([.ballades[] | select(.cobla | ascii_downcase | contains("tramuntana"))] | length)}'''),
    E("Quantes ballades fem a la plaça Nova?", {"total": "i"}, ["ballades"],
      r'''{total: ([.ballades[] | select((.lloc | ascii_downcase) == "plaça nova")] | length)}'''),
    E("En quantes ballades hi ha més de 50 balladors?", {"total": "i"}, ["ballades"],
      r'''{total: ([.ballades[] | select(.balladors > 50)] | length)}'''),
    E("Quant ens costen les cobles en total?", {"euros": "n"}, ["ballades"],
      r'''{euros: (([.ballades[] | .euros_cobla] | add) // 0)}'''),
    E("Quants balladors hi ha de mitjana a cada ballada?", {"mitjana": "n"}, ["ballades"],
      r'''{mitjana: ([.ballades[] | .balladors] | add / length)}'''),
    E("Quants diners paguem a la Rosada entre totes les ballades?", {"euros": "n"}, ["ballades"],
      r'''{euros: (([.ballades[] | select(.cobla | ascii_downcase | contains("rosada")) | .euros_cobla] | add) // 0)}'''),
    E("Quants balladors sumen les ballades del passeig marítim?", {"balladors": "n"}, ["ballades"],
      r'''{balladors: (([.ballades[] | select(.lloc | ascii_downcase | contains("passeig")) | .balladors] | add) // 0)}'''),
    E("Quines dates tenim ballada al parc del Riu?", {"dates": "a"}, ["ballades"],
      r'''{dates: [.ballades[] | select((.lloc | ascii_downcase) == "parc del riu") | .data]}'''),
    E("Quines cobles han de tocar?", {"cobles": "a"}, ["ballades"],
      r'''{cobles: ([.ballades[] | .cobla] | unique)}'''),
    E("En quins dies la cobla cobra menys de 800 euros?", {"dies": "a"}, ["ballades"],
      r'''{dies: [.ballades[] | select(.euros_cobla < 800) | .data]}'''),
    E("Quines cobles toquen a la plaça Nova?", {"cobles": "a"}, ["ballades"],
      r'''{cobles: ([.ballades[] | select((.lloc | ascii_downcase) == "plaça nova") | .cobla] | unique)}'''),
    E("Quina és la ballada amb més balladors?", {"data": "d", "balladors": "i"}, ["ballades"],
      r'''.ballades | max_by(.balladors) | {data: .data, balladors: .balladors}'''),
    E("Quina és la ballada més cara de pagar?", {"data": "d", "euros": "n"}, ["ballades"],
      r'''.ballades | max_by(.euros_cobla) | {data: .data, euros: .euros_cobla}'''),
    E("Quina va ser l'última ballada i on?", {"data": "d", "lloc": "s"}, ["ballades"],
      r'''[.ballades[] | select(.data <= "2027-06-08")] | max_by(.data) | {data: .data, lloc: .lloc}'''),
    E("Aquesta setmana hi ha sardanes?", {"hi_ha_ballada": "b"}, ["ballades"],
      r'''{hi_ha_ballada: any(.ballades[]; .data >= "2027-06-07" and .data <= "2027-06-13")}'''),
    E("Quina cobla toca la setmana que ve?", {"cobla": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data >= "2027-06-14" and .data <= "2027-06-20")) | {cobla: .cobla}'''),
    E("Quanta gent va ballar la setmana passada?", {"balladors": "n"}, ["ballades"],
      r'''{balladors: (([.ballades[] | select(.data >= "2027-05-31" and .data <= "2027-06-06") | .balladors] | add) // 0)}'''),
    E("Quantes ballades hi ha aquest mes?", {"total": "i"}, ["ballades"],
      r'''{total: ([.ballades[] | select(.data >= "2027-06-01" and .data <= "2027-06-30")] | length)}'''),
    E("On i amb quina cobla ballem el 27 de juny?", {"lloc": "s", "cobla": "s"}, ["ballades"],
      r'''first(.ballades[] | select(.data == "2027-06-27")) | {lloc: .lloc, cobla: .cobla}'''),
    E("Quantes ballades fem a la plaça Nova i quant ens costen les cobles allà?", {"total": "i", "euros": "n"}, ["ballades"],
      r'''{total: ([.ballades[] | select((.lloc | ascii_downcase) == "plaça nova")] | length), euros: (([.ballades[] | select((.lloc | ascii_downcase) == "plaça nova") | .euros_cobla] | add) // 0)}'''),
    E("Quina cobla toca el 13 de juny i a quina hora comença el pregó?", {"cobla": "s", "hora": "s"}, ["ballades", "programa"],
      r'''{cobla: (first(.ballades[] | select(.data == "2027-06-13")) | .cobla), hora: (first(.programa[] | select(.acte | ascii_downcase | contains("pregó"))) | .hora)}'''),
    U("Quines sardanes ballarem el 20 de juny?", {"sardanes": "a"}),
]

# ---------------- Tool 4: correfoc ----------------
Q["voluntaris"] = recs(["nom", "tasca", "data", "hores", "confirmat"], [
    ["Anna Vidal", "tallafocs", "2027-06-23", 5, True],
    ["Oriol Camps", "muntatge de tanques", "2027-06-21", 4, True],
    ["Laia Ribas", "primers auxilis", "2027-06-23", 6, False],
    ["Quim Roca", "tallafocs", "2027-06-23", 5, True],
    ["Núria Pons", "control d'accés", "2027-06-23", 4, True],
    ["Oriol Camps", "neteja", "2027-06-24", 3, True],
    ["Mireia Solé", "neteja", "2027-06-24", 3, False],
    ["Pau Vidal", "muntatge de tanques", "2027-06-21", 4, True],
    ["Anna Vidal", "reunió de seguretat", "2027-06-10", 2, True],
    ["Jaume Ferrer", "primers auxilis", "2027-06-23", 7, True],
    ["Berta Puig", "repartir samarretes", "2027-06-08", 2, True],
    ["Marc Llull", "repartir cartells", "2027-06-03", 3, True],
])
Q["material"] = recs(["element", "quantitat", "qui_ho_porta", "comprat"], [
    ["Extintors", 12, "Anna Vidal", True],
    ["Cascos", 20, "Jaume Ferrer", False],
    ["Tanques", 30, "Oriol Camps", True],
    ["Guants", 25, "Núria Pons", True],
    ["Cinta de balisar", 10, "Pau Vidal", False],
    ["Farmaciola", 3, "Laia Ribas", True],
    ["Samarretes", 40, "Berta Puig", False],
])
tools.append({"name": "Voluntaris del correfoc", "queries": [
    {"name": "voluntaris", "description": "Les tasques dels voluntaris del correfoc: de cadascuna torna el nom de la persona, la tasca, el dia, les hores que dura i si la persona ha confirmat.", "records": Q["voluntaris"]},
    {"name": "material", "description": "El material del correfoc: de cada cosa torna el nom de l'element, quantes unitats en calen, qui les porta i si ja s'han comprat.", "records": Q["material"]}]})

ex4 = [
    E("Quantes hores fa la Núria?", {"hores": "i"}, ["voluntaris"],
      r'''first(.voluntaris[] | select(.nom | ascii_downcase | contains("núria"))) | {hores: .hores}'''),
    E("Quina tasca té en Jaume?", {"tasca": "s"}, ["voluntaris"],
      r'''first(.voluntaris[] | select(.nom | ascii_downcase | contains("jaume"))) | {tasca: .tasca}'''),
    E("La Laia ha confirmat ja?", {"confirmat": "b"}, ["voluntaris"],
      r'''first(.voluntaris[] | select(.nom | ascii_downcase | contains("laia"))) | {confirmat: .confirmat}'''),
    E("Quin dia ve la Mireia?", {"dia": "d"}, ["voluntaris"],
      r'''first(.voluntaris[] | select(.nom | ascii_downcase | contains("mireia"))) | {dia: .data}'''),
    E("Qui porta els extintors?", {"persona": "s"}, ["material"],
      r'''first(.material[] | select(.element | ascii_downcase | contains("extintors"))) | {persona: .qui_ho_porta}'''),
    E("Quants cascos hem de tenir?", {"quantitat": "i"}, ["material"],
      r'''first(.material[] | select(.element | ascii_downcase | contains("cascos"))) | {quantitat: .quantitat}'''),
    E("Ja hem comprat la cinta de balisar?", {"comprat": "b"}, ["material"],
      r'''first(.material[] | select(.element | ascii_downcase | contains("cinta"))) | {comprat: .comprat}'''),
    E("Quantes tasques hi ha repartides en total?", {"total": "i"}, ["voluntaris"],
      r'''{total: (.voluntaris | length)}'''),
    E("Quanta gent encara no ha confirmat?", {"total": "i"}, ["voluntaris"],
      r'''{total: ([.voluntaris[] | select(.confirmat | not)] | length)}'''),
    E("Quantes coses ens queden per comprar?", {"total": "i"}, ["material"],
      r'''{total: ([.material[] | select(.comprat | not)] | length)}'''),
    E("Quanta gent fa de primers auxilis?", {"total": "i"}, ["voluntaris"],
      r'''{total: ([.voluntaris[] | select((.tasca | ascii_downcase) == "primers auxilis")] | length)}'''),
    E("Quantes hores sumen totes les tasques?", {"hores": "n"}, ["voluntaris"],
      r'''{hores: (([.voluntaris[] | .hores] | add) // 0)}'''),
    E("Quantes hores dura de mitjana una tasca?", {"mitjana": "n"}, ["voluntaris"],
      r'''{mitjana: ([.voluntaris[] | .hores] | add / length)}'''),
    E("Quantes hores fa en total l'Oriol?", {"hores": "n"}, ["voluntaris"],
      r'''{hores: (([.voluntaris[] | select(.nom | ascii_downcase | contains("oriol")) | .hores] | add) // 0)}'''),
    E("Quantes peces de material hi ha entre tot?", {"peces": "n"}, ["material"],
      r'''{peces: (([.material[] | .quantitat] | add) // 0)}'''),
    E("Qui fa de tallafocs?", {"noms": "a"}, ["voluntaris"],
      r'''{noms: [.voluntaris[] | select((.tasca | ascii_downcase) == "tallafocs") | .nom]}'''),
    E("Què falta per comprar?", {"elements": "a"}, ["material"],
      r'''{elements: [.material[] | select(.comprat | not) | .element]}'''),
    E("Quines persones no han dit que sí encara?", {"noms": "a"}, ["voluntaris"],
      r'''{noms: [.voluntaris[] | select(.confirmat | not) | .nom]}'''),
    E("Qui fa més de 4 hores?", {"noms": "a"}, ["voluntaris"],
      r'''{noms: [.voluntaris[] | select(.hores > 4) | .nom]}'''),
    E("Qui és el voluntari que més hores fa?", {"nom": "s", "hores": "i"}, ["voluntaris"],
      r'''.voluntaris | max_by(.hores) | {nom: .nom, hores: .hores}'''),
    E("De què en tenim menys unitats?", {"element": "s", "quantitat": "i"}, ["material"],
      r'''.material | min_by(.quantitat) | {element: .element, quantitat: .quantitat}'''),
    E("Qui té el primer torn a partir d'avui i què ha de fer?", {"nom": "s", "tasca": "s"}, ["voluntaris"],
      r'''[.voluntaris[] | select(.data >= "2027-06-08")] | min_by(.data) | {nom: .nom, tasca: .tasca}'''),
    E("Què s'ha de fer avui?", {"tasques": "a"}, ["voluntaris"],
      r'''{tasques: [.voluntaris[] | select(.data == "2027-06-08") | .tasca]}'''),
    E("Quanta gent té tasca aquesta setmana?", {"total": "i"}, ["voluntaris"],
      r'''{total: ([.voluntaris[] | select(.data >= "2027-06-07" and .data <= "2027-06-13")] | length)}'''),
    E("Quantes hores de voluntariat s'han fet els últims 7 dies?", {"hores": "n"}, ["voluntaris"],
      r'''{hores: (([.voluntaris[] | select(.data >= "2027-06-02" and .data <= "2027-06-08") | .hores] | add) // 0)}'''),
    E("Què es va fer la setmana passada?", {"tasques": "a"}, ["voluntaris"],
      r'''{tasques: [.voluntaris[] | select(.data >= "2027-05-31" and .data <= "2027-06-06") | .tasca]}'''),
    E("Qui porta les samarretes i quantes en calen?", {"persona": "s", "quantitat": "i"}, ["material"],
      r'''first(.material[] | select(.element | ascii_downcase | contains("samarretes"))) | {persona: .qui_ho_porta, quantitat: .quantitat}'''),
    E("Quanta gent no ha confirmat i quantes hores sumen les seves tasques?", {"total": "i", "hores": "n"}, ["voluntaris"],
      r'''{total: ([.voluntaris[] | select(.confirmat | not)] | length), hores: (([.voluntaris[] | select(.confirmat | not) | .hores] | add) // 0)}'''),
    E("Qui porta les samarretes i a quina hora és el concert de rumba?", {"persona": "s", "hora": "s"}, ["material", "programa"],
      r'''{persona: (first(.material[] | select(.element | ascii_downcase | contains("samarretes"))) | .qui_ho_porta), hora: (first(.programa[] | select(.acte | ascii_downcase | contains("rumba"))) | .hora)}'''),
    U("Quin és el telèfon de l'Anna?", {"telefon": "s"}),
]

# ---------------- Tool 5: disfresses ----------------
Q["disfresses"] = recs(["persona", "disfressa", "talla", "preu_lloguer", "data_prova", "feta"], [
    ["Carla Mas", "Pirata", "M", 18, "2027-05-20", True],
    ["Jan Roig", "Mosqueter", "L", 22, "2027-05-22", True],
    ["Eva Serra", "Bruixa", "S", 15, "2027-06-01", True],
    ["Biel Costa", "Pirata", "XL", 18, "2027-06-03", False],
    ["Sílvia Vila", "Fada", "M", 20, "2027-06-08", False],
    ["Arnau Ferrer", "Pallasso", "L", 12, "2027-06-10", False],
    ["Marta Bosch", "Fada", "S", 20, "2027-06-12", False],
    ["Pol Ribes", "Pirata", "M", 18, "2027-06-15", False],
    ["Júlia Canal", "Pallasso", "S", 12, "2027-06-17", False],
    ["Roger Mas", "Mosqueter", "XL", 24, "2027-06-25", False],
])
tools.append({"name": "Disfresses de carnaval", "queries": [
    {"name": "disfresses", "description": "Les disfresses de la comparsa: de cadascuna torna la persona, quina disfressa porta, la talla, el preu del lloguer en euros, el dia que es prova i si la disfressa ja està feta.", "records": Q["disfresses"]}]})

ex5 = [
    E("Quina talla porta la Carla?", {"talla": "s"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("carla"))) | {talla: .talla}'''),
    E("De què es disfressa l'Eva?", {"disfressa": "s"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("eva"))) | {disfressa: .disfressa}'''),
    E("Quan es prova el Biel?", {"dia": "d"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("biel"))) | {dia: .data_prova}'''),
    E("Quant val el lloguer del Jan?", {"euros": "n"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("jan"))) | {euros: .preu_lloguer}'''),
    E("La Sílvia ja té la disfressa feta?", {"feta": "b"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("sílvia"))) | {feta: .feta}'''),
    E("Qui ve a provar-se el 17 de juny?", {"persona": "s"}, ["disfresses"],
      r'''first(.disfresses[] | select(.data_prova == "2027-06-17")) | {persona: .persona}'''),
    E("Quin dia ha de venir la Marta?", {"dia": "d"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("marta"))) | {dia: .data_prova}'''),
    E("Quantes disfresses hi ha encarregades?", {"total": "i"}, ["disfresses"],
      r'''{total: (.disfresses | length)}'''),
    E("Quanta gent va de pirata?", {"total": "i"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select((.disfressa | ascii_downcase) == "pirata")] | length)}'''),
    E("Quantes disfresses falten per acabar?", {"total": "i"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select(.feta | not)] | length)}'''),
    E("Quanta gent porta talla M?", {"total": "i"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select((.talla | ascii_downcase) == "m")] | length)}'''),
    E("Quant sumen tots els lloguers?", {"euros": "n"}, ["disfresses"],
      r'''{euros: (([.disfresses[] | .preu_lloguer] | add) // 0)}'''),
    E("De mitjana, quant val el lloguer d'una disfressa?", {"mitjana": "n"}, ["disfresses"],
      r'''{mitjana: ([.disfresses[] | .preu_lloguer] | add / length)}'''),
    E("Quants euros són les disfresses de fada?", {"euros": "n"}, ["disfresses"],
      r'''{euros: (([.disfresses[] | select((.disfressa | ascii_downcase) == "fada") | .preu_lloguer] | add) // 0)}'''),
    E("Quant sumen els lloguers de les que encara no estan fetes?", {"euros": "n"}, ["disfresses"],
      r'''{euros: (([.disfresses[] | select(.feta | not) | .preu_lloguer] | add) // 0)}'''),
    E("Qui són els pirates?", {"persones": "a"}, ["disfresses"],
      r'''{persones: [.disfresses[] | select((.disfressa | ascii_downcase) == "pirata") | .persona]}'''),
    E("Quines disfresses costen més de 18 euros?", {"disfresses": "a"}, ["disfresses"],
      r'''{disfresses: ([.disfresses[] | select(.preu_lloguer > 18) | .disfressa] | unique)}'''),
    E("Qui porta la talla S?", {"persones": "a"}, ["disfresses"],
      r'''{persones: [.disfresses[] | select((.talla | ascii_downcase) == "s") | .persona]}'''),
    E("En quins dies es proven els que encara no tenen la disfressa feta?", {"dies": "a"}, ["disfresses"],
      r'''{dies: [.disfresses[] | select(.feta | not) | .data_prova]}'''),
    E("Quina és la disfressa més cara i de qui és?", {"persona": "s", "euros": "n"}, ["disfresses"],
      r'''.disfresses | max_by(.preu_lloguer) | {persona: .persona, euros: .preu_lloguer}'''),
    E("Qui és el següent a provar-se?", {"persona": "s", "dia": "d"}, ["disfresses"],
      r'''[.disfresses[] | select(.data_prova >= "2027-06-08")] | min_by(.data_prova) | {persona: .persona, dia: .data_prova}'''),
    E("Quan va ser l'última prova d'una disfressa de pirata?", {"persona": "s", "dia": "d"}, ["disfresses"],
      r'''[.disfresses[] | select((.disfressa | ascii_downcase) == "pirata" and .data_prova <= "2027-06-08")] | max_by(.data_prova) | {persona: .persona, dia: .data_prova}'''),
    E("Qui es prova avui?", {"persones": "a"}, ["disfresses"],
      r'''{persones: [.disfresses[] | select(.data_prova == "2027-06-08") | .persona]}'''),
    E("Quantes proves hi ha aquesta setmana?", {"total": "i"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select(.data_prova >= "2027-06-07" and .data_prova <= "2027-06-13")] | length)}'''),
    E("Qui es prova la setmana que ve?", {"persones": "a"}, ["disfresses"],
      r'''{persones: [.disfresses[] | select(.data_prova >= "2027-06-14" and .data_prova <= "2027-06-20") | .persona]}'''),
    E("Quanta gent es va provar la setmana passada?", {"total": "i"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select(.data_prova >= "2027-05-31" and .data_prova <= "2027-06-06")] | length)}'''),
    E("Quina disfressa porta la Marta i de quina talla?", {"disfressa": "s", "talla": "s"}, ["disfresses"],
      r'''first(.disfresses[] | select(.persona | ascii_downcase | contains("marta"))) | {disfressa: .disfressa, talla: .talla}'''),
    E("Quants pirates hi ha i quants euros sumen els seus lloguers?", {"total": "i", "euros": "n"}, ["disfresses"],
      r'''{total: ([.disfresses[] | select((.disfressa | ascii_downcase) == "pirata")] | length), euros: (([.disfresses[] | select((.disfressa | ascii_downcase) == "pirata") | .preu_lloguer] | add) // 0)}'''),
    E("De què va la Marta i a quina hora surt la cercavila?", {"disfressa": "s", "hora": "s"}, ["disfresses", "programa"],
      r'''{disfressa: (first(.disfresses[] | select(.persona | ascii_downcase | contains("marta"))) | .disfressa), hora: (first(.programa[] | select(.acte | ascii_downcase | contains("cercavila"))) | .hora)}'''),
    U("De quin color és la disfressa de la Carla?", {"color": "s"}),
]

# ---------------- Tool 6: loteria ----------------
Q["participacions"] = recs(["comprador", "numero", "quantitat", "euros", "pagat", "data_compra"], [
    ["Montse Riera", "05812", 5, 25, True, "2027-05-03"],
    ["Ramon Bosch", "21947", 10, 50, True, "2027-05-10"],
    ["Ferran Soler", "49663", 12, 60, True, "2027-05-17"],
    ["Elena Puig", "05812", 3, 15, False, "2027-05-24"],
    ["Joan Riera", "33310", 8, 40, True, "2027-05-31"],
    ["Clara Font", "49663", 1, 5, False, "2027-06-01"],
    ["Pilar Sala", "21947", 2, 10, False, "2027-06-02"],
    ["Josep Mir", "78025", 20, 100, True, "2027-06-04"],
    ["Anna Mir", "78025", 4, 20, True, "2027-06-07"],
    ["Dolors Vidal", "33310", 6, 30, False, "2027-06-08"],
])
tools.append({"name": "Loteria de Nadal", "queries": [
    {"name": "participacions", "description": "Les participacions de loteria de Nadal que ha comprat cada persona: torna el nom del comprador, el número, quantes participacions, els euros, si ja ha pagat i el dia de la compra.", "records": Q["participacions"]}]})

ex6 = [
    E("Quin número té el Ramon?", {"numero": "s"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("ramon"))) | {numero: .numero}'''),
    E("Quantes participacions va comprar la Montse?", {"participacions": "i"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("montse"))) | {participacions: .quantitat}'''),
    E("Quant ha de pagar l'Elena?", {"euros": "n"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("elena"))) | {euros: .euros}'''),
    E("El Joan ja ha pagat?", {"pagat": "b"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("joan"))) | {pagat: .pagat}'''),
    E("Quan va comprar el Ferran?", {"dia": "d"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("ferran"))) | {dia: .data_compra}'''),
    E("Qui va comprar participacions el 7 de juny?", {"comprador": "s"}, ["participacions"],
      r'''first(.participacions[] | select(.data_compra == "2027-06-07")) | {comprador: .comprador}'''),
    E("Quants euros ha posat el Josep?", {"euros": "n"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("josep"))) | {euros: .euros}'''),
    E("Quanta gent ha comprat participacions?", {"total": "i"}, ["participacions"],
      r'''{total: (.participacions | length)}'''),
    E("Quanta gent no ha pagat encara?", {"total": "i"}, ["participacions"],
      r'''{total: ([.participacions[] | select(.pagat | not)] | length)}'''),
    E("Quanta gent té el 05812?", {"total": "i"}, ["participacions"],
      r'''{total: ([.participacions[] | select(.numero == "05812")] | length)}'''),
    E("Quantes persones han agafat més de 5 participacions?", {"total": "i"}, ["participacions"],
      r'''{total: ([.participacions[] | select(.quantitat > 5)] | length)}'''),
    E("Quants euros hem recollit en total?", {"euros": "n"}, ["participacions"],
      r'''{euros: (([.participacions[] | .euros] | add) // 0)}'''),
    E("Quantes participacions s'han venut en total?", {"participacions": "n"}, ["participacions"],
      r'''{participacions: (([.participacions[] | .quantitat] | add) // 0)}'''),
    E("Quant posa de mitjana cada persona?", {"mitjana": "n"}, ["participacions"],
      r'''{mitjana: ([.participacions[] | .euros] | add / length)}'''),
    E("Quants diners falten per cobrar?", {"euros": "n"}, ["participacions"],
      r'''{euros: (([.participacions[] | select(.pagat | not) | .euros] | add) // 0)}'''),
    E("Digues qui no ha pagat", {"noms": "a"}, ["participacions"],
      r'''{noms: [.participacions[] | select(.pagat | not) | .comprador]}'''),
    E("Quins números tenim?", {"numeros": "a"}, ["participacions"],
      r'''{numeros: ([.participacions[] | .numero] | unique)}'''),
    E("Qui té participacions del 33310?", {"noms": "a"}, ["participacions"],
      r'''{noms: [.participacions[] | select(.numero == "33310") | .comprador]}'''),
    E("Qui ha posat més de 40 euros?", {"noms": "a"}, ["participacions"],
      r'''{noms: [.participacions[] | select(.euros > 40) | .comprador]}'''),
    E("Qui ha comprat més participacions?", {"comprador": "s", "participacions": "i"}, ["participacions"],
      r'''.participacions | max_by(.quantitat) | {comprador: .comprador, participacions: .quantitat}'''),
    E("Qui ha comprat menys participacions?", {"comprador": "s", "participacions": "i"}, ["participacions"],
      r'''.participacions | min_by(.quantitat) | {comprador: .comprador, participacions: .quantitat}'''),
    E("Qui ha estat l'últim a comprar participacions?", {"comprador": "s", "dia": "d"}, ["participacions"],
      r'''[.participacions[] | select(.data_compra <= "2027-06-08")] | max_by(.data_compra) | {comprador: .comprador, dia: .data_compra}'''),
    E("Qui ha comprat avui?", {"compradors": "a"}, ["participacions"],
      r'''{compradors: [.participacions[] | select(.data_compra == "2027-06-08") | .comprador]}'''),
    E("Quants euros s'han recollit aquesta setmana?", {"euros": "n"}, ["participacions"],
      r'''{euros: (([.participacions[] | select(.data_compra >= "2027-06-07" and .data_compra <= "2027-06-13") | .euros] | add) // 0)}'''),
    E("Quantes compres vam fer la setmana passada?", {"total": "i"}, ["participacions"],
      r'''{total: ([.participacions[] | select(.data_compra >= "2027-05-31" and .data_compra <= "2027-06-06")] | length)}'''),
    E("Quants euros hem cobrat els últims 7 dies?", {"euros": "n"}, ["participacions"],
      r'''{euros: (([.participacions[] | select(.data_compra >= "2027-06-02" and .data_compra <= "2027-06-08") | .euros] | add) // 0)}'''),
    E("Quant ha posat l'Anna i quin número té?", {"euros": "n", "numero": "s"}, ["participacions"],
      r'''first(.participacions[] | select(.comprador | ascii_downcase | contains("anna"))) | {euros: .euros, numero: .numero}'''),
    E("Quanta gent no ha pagat i quant deuen entre tots?", {"total": "i", "euros": "n"}, ["participacions"],
      r'''{total: ([.participacions[] | select(.pagat | not)] | length), euros: (([.participacions[] | select(.pagat | not) | .euros] | add) // 0)}'''),
    E("Quant ha pagat el Josep i a quina hora és el sopar popular?", {"euros": "n", "hora": "s"}, ["participacions", "programa"],
      r'''{euros: (first(.participacions[] | select(.comprador | ascii_downcase | contains("josep"))) | .euros), hora: (first(.programa[] | select(.acte | ascii_downcase | contains("sopar"))) | .hora)}'''),
    U("Quin premi ha tocat?", {"premi": "s"}),
]

examples = ex1 + ex2 + ex3 + ex4 + ex5 + ex6

# ---------------- verify ----------------
kept, dropped = [], 0
for e in examples:
    if e["filter"] is None:
        kept.append(e)
        print("UNANS", e["question"])
        continue
    inp = {n: Q[n] for n in e["queries"]}
    r = subprocess.run(["jq", "-c", e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    msg = r.stdout.strip() if ok else r.stderr.strip()
    if ok:
        try:
            out = json.loads(r.stdout)
            ok = isinstance(out, dict) and set(out) == set(e["schema"]["properties"]) and all(v is not None for v in out.values())
        except Exception:
            ok = False
    print(("OK  " if ok else "BAD ") + e["question"] + "  ->  " + msg)
    if ok:
        kept.append(e)
    else:
        dropped += 1

# names must be ones the example reads; make sure queries all exist
names = set()
for t in tools:
    for q in t["queries"]:
        assert q["name"] not in names
        names.add(q["name"])
for e in examples:
    for q in e["queries"]:
        assert q in names, q

json.dump({"date": DATE, "tools": tools, "examples": kept}, open(OUT, "w"), ensure_ascii=False, indent=1)
print("done", len(kept), "dropped", dropped)
