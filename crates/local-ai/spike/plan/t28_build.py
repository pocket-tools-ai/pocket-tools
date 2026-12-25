import json, subprocess

DATE = "2027-03-23"
TYPES = {"s": "string", "n": "number", "i": "integer", "b": "boolean", "d": "string"}

R = {}  # query name -> records
TOOLS = []


def tool(name, queries):
    TOOLS.append({"name": name, "queries": queries})
    for q in queries:
        R[q["name"]] = q["records"]


def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]


# ---------- data ----------
tool("Marcador de cartes", [{
    "name": "partides_cartes",
    "description": "Torna les partides de cartes jugades, cadascuna amb la data, el joc, qui ha guanyat, els punts del guanyador, el lloc i la llista de jugadors.",
    "records": rec(["data", "joc", "guanyador", "punts", "lloc", "jugadors"], [
        ["2027-02-14", "Botifarra", "Marta", 112, "Casa de l'avi", ["Marta", "Pau", "Jordi", "Núria"]],
        ["2027-02-21", "Truc", "Jordi", 30, "Bar del Centre", ["Jordi", "Pau"]],
        ["2027-02-28", "Botifarra", "Pau", 98, "Casa de l'avi", ["Pau", "Marta", "Jordi", "Núria"]],
        ["2027-03-02", "Truc", "Núria", 30, "Casal d'avis", ["Núria", "Rosa"]],
        ["2027-03-06", "Escala 40", "Núria", 215, "Casal d'avis", ["Núria", "Rosa", "Marta"]],
        ["2027-03-12", "Botifarra", "Marta", 105, "Bar del Centre", ["Marta", "Pau", "Jordi", "Rosa"]],
        ["2027-03-17", "Truc", "Pau", 24, "Casa de l'avi", ["Pau", "Jordi"]],
        ["2027-03-20", "Escala 40", "Rosa", 187, "Casal d'avis", ["Rosa", "Núria", "Marta"]],
        ["2027-03-22", "Botifarra", "Jordi", 120, "Bar del Centre", ["Jordi", "Núria", "Pau", "Marta"]],
        ["2027-03-23", "Truc", "Marta", 30, "Casa de l'avi", ["Marta", "Pau"]],
    ])}])

tool("Reserves de l'escape room", [{
    "name": "reserves_escape",
    "description": "Torna les reserves de l'escape room, cadascuna amb el dia, l'hora, qui l'ha feta, la sala, quantes persones són i si ja està pagada.",
    "records": rec(["data", "hora", "qui_reserva", "sala", "persones", "pagat"], [
        ["2027-02-20", "17:00", "Laia", "La Masia Maleïda", 4, True],
        ["2027-03-05", "19:30", "Oriol", "El Tresor del Pirata", 6, True],
        ["2027-03-13", "16:00", "Carles", "La Masia Maleïda", 3, True],
        ["2027-03-19", "20:00", "Montse", "Missió Final", 5, True],
        ["2027-03-22", "18:00", "Laia", "El Tresor del Pirata", 4, True],
        ["2027-03-23", "21:00", "Oriol", "Missió Final", 6, False],
        ["2027-03-26", "17:30", "Ferran", "La Masia Maleïda", 2, False],
        ["2027-03-27", "19:00", "Montse", "El Tresor del Pirata", 5, True],
        ["2027-04-02", "18:30", "Carles", "Missió Final", 4, False],
        ["2027-04-10", "16:30", "Laia", "La Masia Maleïda", 3, False],
        ["2027-04-17", "20:30", "Ferran", "El Tresor del Pirata", 6, False],
    ])}])

tool("Lliga de trivial", [
    {"name": "classificacio_trivial",
     "description": "Torna la classificació de la lliga de trivial, cada equip amb els punts, els partits jugats, qui n'és el capità i la llista de membres.",
     "records": rec(["equip", "punts", "partits", "capita", "membres"], [
         ["Els Savis del Poble", 24, 8, "Anna", ["Anna", "Quim", "Berta"]],
         ["Cervells Fosos", 21, 8, "Pere", ["Pere", "Mireia", "Joan"]],
         ["Pregunta i Gat", 18, 7, "Clara", ["Clara", "Dídac"]],
         ["Neurones en Vaga", 15, 8, "Sergi", ["Sergi", "Aina", "Roger"]],
         ["Els Enciclopèdics", 12, 7, "Neus", ["Neus", "Biel", "Ona"]],
         ["Trivials Pursuit", 9, 8, "Marc", ["Marc", "Eva"]],
         ["Resposta Incorrecta", 6, 7, "Ivet", ["Ivet", "Gerard", "Judit"]],
         ["Cap Idea", 3, 8, "Pol", ["Pol", "Carlota"]],
     ])},
    {"name": "jornades_trivial",
     "description": "Torna les jornades de la lliga de trivial, cadascuna amb el dia, l'equip local, l'equip visitant, el bar on es juga i el tema de la ronda.",
     "records": rec(["data", "local", "visitant", "bar", "tema"], [
         ["2027-03-02", "Els Savis del Poble", "Cap Idea", "Bar Cal Pep", "Història"],
         ["2027-03-09", "Cervells Fosos", "Pregunta i Gat", "Bar Cal Pep", "Cinema"],
         ["2027-03-16", "Neurones en Vaga", "Els Enciclopèdics", "Cafè de la Plaça", "Geografia"],
         ["2027-03-23", "Trivials Pursuit", "Resposta Incorrecta", "Cafè de la Plaça", "Música"],
         ["2027-03-26", "Cervells Fosos", "Els Enciclopèdics", "Bar Cal Pep", "Gastronomia"],
         ["2027-03-30", "Els Savis del Poble", "Cervells Fosos", "Bar Cal Pep", "Esports"],
         ["2027-04-06", "Pregunta i Gat", "Neurones en Vaga", "Cafè de la Plaça", "Ciència"],
         ["2027-04-13", "Els Enciclopèdics", "Trivials Pursuit", "Bar Cal Pep", "Literatura"],
         ["2027-04-20", "Cap Idea", "Resposta Incorrecta", "Cafè de la Plaça", "Cinema"],
     ])},
])

tool("Construccions de Lego", [{
    "name": "construccions_lego",
    "description": "Torna les construccions de Lego, cadascuna amb el nom, qui la fa, quantes peces té, si ja està acabada, el dia que es va començar i el tema.",
    "records": rec(["nom", "constructor", "peces", "acabada", "data_inici", "tema"], [
        ["Castell Medieval", "Nil", 2300, True, "2027-02-12", "Castells"],
        ["Nau Espacial", "Júlia", 1200, True, "2027-02-25", "Espai"],
        ["Far Marítim", "Júlia", 800, True, "2027-02-18", "Pirates"],
        ["Tren Exprés", "Nil", 1800, False, "2027-03-04", "Trens"],
        ["Dragó de Foc", "Nil", 1100, True, "2027-03-10", "Castells"],
        ["Torre Eiffel", "Júlia", 3400, False, "2027-03-15", "Monuments"],
        ["Parc d'Atraccions", "Arnau", 2700, True, "2027-03-18", "Ciutat"],
        ["Vaixell Pirata", "Mia", 900, True, "2027-03-21", "Pirates"],
        ["Estació Lunar", "Arnau", 1500, False, "2027-03-22", "Espai"],
        ["Casa del Bosc", "Mia", 650, False, "2027-03-23", "Ciutat"],
    ])}])

tool("Préstec de còmics", [{
    "name": "comics_prestats",
    "description": "Torna els còmics prestats, cadascun amb el títol, qui el té, quantes pàgines fa, el dia que s'ha de tornar, si ja s'ha tornat i la sèrie.",
    "records": rec(["titol", "qui_el_te", "pagines", "data_retorn", "retornat", "serie"], [
        ["Tintín al Tibet", "Eloi", 62, "2027-02-26", True, "Tintín"],
        ["El Lotus Blau", "Sílvia", 62, "2027-03-06", True, "Tintín"],
        ["Lucky Luke i els Dalton", "Valentí", 46, "2027-03-01", True, "Lucky Luke"],
        ["Astèrix i Cleòpatra", "Marcel", 48, "2027-03-15", False, "Astèrix"],
        ["Mortadel·lo i Filemó", "Rita", 46, "2027-03-22", True, "Mortadel·lo"],
        ["Astèrix el Gladiador", "Eloi", 48, "2027-03-26", False, "Astèrix"],
        ["Les Aventures de Spirou", "Sílvia", 64, "2027-03-30", False, "Spirou"],
        ["El Cetre d'Ottokar", "Marcel", 62, "2027-04-02", False, "Tintín"],
        ["Mafalda 1", "Rita", 124, "2027-04-05", False, "Mafalda"],
        ["Mafalda 2", "Valentí", 120, "2027-04-06", False, "Mafalda"],
    ])}])

tool("Cua de karaoke", [
    {"name": "cua_karaoke",
     "description": "Torna les cançons apuntades a les nits de karaoke, cadascuna amb el dia, el torn, qui la canta, el títol de la cançó i si ja s'ha cantat.",
     "records": rec(["data", "ordre", "cantant", "canco", "cantada"], [
         ["2027-03-12", 1, "Carla", "Boig per tu", True],
         ["2027-03-12", 2, "Xavi", "Bohemian Rhapsody", True],
         ["2027-03-19", 1, "Ariadna", "Dancing Queen", True],
         ["2027-03-19", 2, "Xavi", "L'Estaca", True],
         ["2027-03-19", 3, "Dani", "Livin' on a Prayer", True],
         ["2027-03-23", 1, "Carla", "Al mar!", True],
         ["2027-03-23", 2, "Dani", "Bohemian Rhapsody", False],
         ["2027-03-23", 3, "Ariadna", "Jean-Luc", False],
         ["2027-03-23", 4, "Sònia", "Dancing Queen", False],
         ["2027-03-26", 1, "Xavi", "Boig per tu", False],
         ["2027-03-26", 2, "Sònia", "L'Estaca", False],
         ["2027-04-02", 1, "Carla", "Livin' on a Prayer", False],
     ])},
    {"name": "repertori_karaoke",
     "description": "Torna les cançons que hi ha al repertori del karaoke, cadascuna amb el títol, l'artista, la durada en minuts i l'idioma.",
     "records": rec(["canco", "artista", "durada_min", "idioma"], [
         ["Boig per tu", "Sau", 4, "català"],
         ["Bohemian Rhapsody", "Queen", 6, "anglès"],
         ["Dancing Queen", "ABBA", 4, "anglès"],
         ["L'Estaca", "Lluís Llach", 5, "català"],
         ["Livin' on a Prayer", "Bon Jovi", 5, "anglès"],
         ["Al mar!", "Manel", 3.5, "català"],
         ["Jean-Luc", "Els Amics de les Arts", 3, "català"],
         ["Waterloo", "ABBA", 2.5, "anglès"],
     ])},
])

# ---------- examples ----------
EX = []


def maker(prim, sec=None):
    def e(question, props, f, qs=None):
        used = []
        if f is not None:
            if "§" in f:
                used.append(prim)
            if "¤" in f:
                used.append(sec)
            f = f.replace("§", "." + prim).replace("¤", "." + (sec or ""))
        EX.append((question, props, qs if qs is not None else used, f))
    return e


def sch(props):
    p = {}
    for k, t in props.items():
        if t == "a":
            p[k] = {"type": "array", "items": {"type": "string"}}
        elif t == "d":
            p[k] = {"type": "string", "description": "AAAA-MM-DD"}
        else:
            p[k] = {"type": TYPES[t]}
    return {"type": "object", "properties": p, "required": list(props)}


def nm(field, value):
    return f'(.{field} | ascii_downcase) == "{value}"'


NM_AVI = "(.lloc | ascii_downcase) == \"casa de l'avi\""
NM_ESTACA = "(.canco | ascii_downcase) == \"l'estaca\""


def week(a, b, f="data"):
    return f'.{f} >= "{a}" and .{f} <= "{b}"'


THIS_W = ("2027-03-22", "2027-03-28")
NEXT_W = ("2027-03-29", "2027-04-04")
LAST_W = ("2027-03-15", "2027-03-21")
MONTH = ("2027-03-01", "2027-03-31")
L7 = ("2027-03-17", "2027-03-23")

# ----- cards -----
e = maker("partides_cartes")
e("Qui va guanyar la botifarra del 12 de març?", {"guanyador": "s"}, 'first(§[] | select(.data == "2027-03-12")) | {guanyador: .guanyador}')
e("Lloc on es va jugar l'escala 40 del 20 de març", {"lloc": "s"}, 'first(§[] | select(.data == "2027-03-20")) | {lloc: .lloc}')
e("Quants punts va fer la Núria el 6 de març?", {"punts": "i"}, f'first(§[] | select(.data == "2027-03-06" and {nm("guanyador","núria")})) | {{punts: .punts}}')
e("Qui jugava el truc del 21 de febrer?", {"jugadors": "a"}, 'first(§[] | select(.data == "2027-02-21")) | {jugadors: .jugadors}')
e("Amb quants punts va guanyar un truc el Jordi?", {"punts": "i"}, f'first(§[] | select({nm("guanyador","jordi")} and {nm("joc","truc")})) | {{punts: .punts}}')
e("Joc de la partida jugada ahir", {"joc": "s"}, 'first(§[] | select(.data == "2027-03-22")) | {joc: .joc}')
e("Quanta gent va jugar el 28 de febrer?", {"total_jugadors": "i"}, 'first(§[] | select(.data == "2027-02-28")) | {total_jugadors: (.jugadors | length)}')
e("Quantes botifarres hem jugat?", {"total": "i"}, f'{{total: ([§[] | select({nm("joc","botifarra")})] | length)}}')
e("Quantes partides hi ha en total?", {"total": "i"}, '{total: (§ | length)}')
e("Nombre de partides guanyades per la Marta", {"total": "i"}, f'{{total: ([§[] | select({nm("guanyador","marta")})] | length)}}')
e("Quantes vegades hem jugat al Bar del Centre?", {"total": "i"}, f'{{total: ([§[] | select({nm("lloc","bar del centre")})] | length)}}')
e("Total de punts de les partides guanyades per la Marta", {"punts": "n"}, f'{{punts: (([§[] | select({nm("guanyador","marta")}) | .punts] | add) // 0)}}')
e("Quants punts es fan de mitjana en una botifarra?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("joc","botifarra")}) | .punts] | add / length)}}')
e("Suma de punts de les partides d'escala 40", {"punts": "n"}, f'{{punts: (([§[] | select({nm("joc","escala 40")}) | .punts] | add) // 0)}}')
e("I el Pau, de mitjana, quants punts fa quan guanya?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("guanyador","pau")}) | .punts] | add / length)}}')
e("Quins dies hem jugat a casa de l'avi?", {"dies": "a"}, f'{{dies: [§[] | select({NM_AVI}) | .data]}}')
e("Quins guanyadors de botifarra hi ha hagut?", {"guanyadors": "a"}, f'{{guanyadors: ([§[] | select({nm("joc","botifarra")}) | .guanyador] | unique)}}')
e("A què juga la Rosa?", {"jocs": "a"}, '{jocs: ([§[] | select(any(.jugadors[]; ascii_downcase == "rosa")) | .joc] | unique)}')
e("Dates de les partides de més de 100 punts", {"dies": "a"}, '{dies: [§[] | select(.punts > 100) | .data]}')
e("Qui ha fet la puntuació més alta?", {"guanyador": "s"}, '§ | max_by(.punts) | {guanyador: .guanyador}')
e("Quin joc té la partida amb menys punts?", {"joc": "s"}, '§ | min_by(.punts) | {joc: .joc}')
e("Guanyador de l'última partida", {"guanyador": "s"}, '[§[] | select(.data <= "2027-03-23")] | max_by(.data) | {guanyador: .guanyador}')
e("Hem jugat avui?", {"ha_jugat": "b"}, '{ha_jugat: any(§[]; .data == "2027-03-23")}')
e("Quantes partides hem fet aquesta setmana?", {"total": "i"}, f'{{total: ([§[] | select({week(*THIS_W)})] | length)}}')
e("Total de punts de les partides dels últims 7 dies", {"punts": "n"}, f'{{punts: (([§[] | select({week(*L7)}) | .punts] | add) // 0)}}')
e("Qui va guanyar la setmana passada?", {"guanyadors": "a"}, f'{{guanyadors: ([§[] | select({week(*LAST_W)}) | .guanyador] | unique)}}')
e("Ahir, a què vam jugar i quants punts va fer el guanyador?", {"joc": "s", "punts": "i"}, 'first(§[] | select(.data == "2027-03-22")) | {joc: .joc, punts: .punts}')
e("Quin és el rècord de punts i en quin joc?", {"guanyador": "s", "joc": "s"}, '§ | max_by(.punts) | {guanyador: .guanyador, joc: .joc}')
e("Qui va guanyar ahir a cartes i a quina hora és l'escape d'avui?", {"guanyador": "s", "hora": "s"},
  '{guanyador: (first(.partides_cartes[] | select(.data == "2027-03-22")) | .guanyador), hora: (first(.reserves_escape[] | select(.data == "2027-03-23")) | .hora)}',
  ["partides_cartes", "reserves_escape"])
e("Quant va durar la partida d'ahir?", {"minuts": "n"}, None)

# ----- escape -----
e = maker("reserves_escape")
e("A quina hora tenim l'escape avui?", {"hora": "s"}, 'first(§[] | select(.data == "2027-03-23")) | {hora: .hora}')
e("Quina sala té reservada el Ferran el 26?", {"sala": "s"}, f'first(§[] | select({nm("qui_reserva","ferran")} and .data == "2027-03-26")) | {{sala: .sala}}')
e("Nombre de persones de la reserva del 27 de març", {"persones": "i"}, 'first(§[] | select(.data == "2027-03-27")) | {persones: .persones}')
e("La Montse ja ha pagat la reserva del 27?", {"ha_pagat": "b"}, f'first(§[] | select({nm("qui_reserva","montse")} and .data == "2027-03-27")) | {{ha_pagat: .pagat}}')
e("A nom de qui està la reserva del 2 d'abril?", {"nom": "s"}, 'first(§[] | select(.data == "2027-04-02")) | {nom: .qui_reserva}')
e("A quina sala va anar la Laia el 22 de març?", {"sala": "s"}, f'first(§[] | select({nm("qui_reserva","laia")} and .data == "2027-03-22")) | {{sala: .sala}}')
e("Hora de la reserva del Carles del 13 de març", {"hora": "s"}, f'first(§[] | select({nm("qui_reserva","carles")} and .data == "2027-03-13")) | {{hora: .hora}}')
e("Quantes reserves té la Laia?", {"total": "i"}, f'{{total: ([§[] | select({nm("qui_reserva","laia")})] | length)}}')
e("Quantes reserves hi ha en total?", {"total": "i"}, '{total: (§ | length)}')
e("Nombre de reserves sense pagar", {"total": "i"}, '{total: ([§[] | select(.pagat | not)] | length)}')
e("Quantes reserves hi ha a la sala del pirata?", {"total": "i"}, '{total: ([§[] | select(.sala | ascii_downcase | contains("pirata"))] | length)}')
e("Total de persones de totes les reserves de la Masia Maleïda", {"persones": "i"}, '{persones: (([§[] | select(.sala | ascii_downcase | contains("masia")) | .persones] | add) // 0)}')
e("Quanta gent tenim reservada a partir d'avui?", {"persones": "i"}, '{persones: (([§[] | select(.data >= "2027-03-23") | .persones] | add) // 0)}')
e("Quantes persones porta de mitjana el Carles a cada reserva?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("qui_reserva","carles")}) | .persones] | add / length)}}')
e("Total de persones de les reserves pagades", {"persones": "i"}, '{persones: (([§[] | select(.pagat) | .persones] | add) // 0)}')
e("Quins dies té reserva la Laia?", {"dies": "a"}, f'{{dies: [§[] | select({nm("qui_reserva","laia")}) | .data]}}')
e("Quines sales té l'escape?", {"sales": "a"}, '{sales: ([§[] | .sala] | unique)}')
e("Noms de les persones amb reserves pendents de pagar", {"noms": "a"}, '{noms: ([§[] | select(.pagat | not) | .qui_reserva] | unique)}')
e("Quins dies venen grups de més de quatre persones?", {"dies": "a"}, '{dies: [§[] | select(.persones > 4) | .data]}')
e("Qui té la propera reserva?", {"qui_reserva": "s"}, '[§[] | select(.data >= "2027-03-23")] | min_by(.data) | {qui_reserva: .qui_reserva}')
e("Qui ha fet la reserva més petita?", {"qui_reserva": "s"}, '§ | min_by(.persones) | {qui_reserva: .qui_reserva}')
e("Quin dia és l'última reserva apuntada?", {"data": "d"}, '§ | max_by(.data) | {data: .data}')
e("Hi ha escape demà?", {"hi_ha_reserva": "b"}, '{hi_ha_reserva: any(§[]; .data == "2027-03-24")}')
e("Quantes reserves hi ha aquesta setmana?", {"total": "i"}, f'{{total: ([§[] | select({week(*THIS_W)})] | length)}}')
e("Quanta gent ve a l'escape la setmana que ve?", {"persones": "i"}, f'{{persones: (([§[] | select({week(*NEXT_W)}) | .persones] | add) // 0)}}')
e("Total de persones amb reserva els últims 7 dies", {"persones": "i"}, f'{{persones: (([§[] | select({week(*L7)}) | .persones] | add) // 0)}}')
e("A quina sala i a quina hora anem avui?", {"sala": "s", "hora": "s"}, 'first(§[] | select(.data == "2027-03-23")) | {sala: .sala, hora: .hora}')
e("Aquest mes, quantes reserves hi ha i quanta gent en total?", {"reserves": "i", "persones": "i"},
  f'{{reserves: ([§[] | select({week(*MONTH)})] | length), persones: (([§[] | select({week(*MONTH)}) | .persones] | add) // 0)}}')
e("Quantes reserves té el Carles a l'escape i quantes construccions té el Nil?", {"reserves_carles": "i", "construccions_nil": "i"},
  f'{{reserves_carles: ([.reserves_escape[] | select({nm("qui_reserva","carles")})] | length), construccions_nil: ([.construccions_lego[] | select({nm("constructor","nil")})] | length)}}',
  ["reserves_escape", "construccions_lego"])
e("Quant val l'entrada a l'escape?", {"euros": "n"}, None)

# ----- trivia -----
e = maker("classificacio_trivial", "jornades_trivial")
e("Quants punts té Cervells Fosos?", {"punts": "i"}, f'first(§[] | select({nm("equip","cervells fosos")})) | {{punts: .punts}}')
e("Qui fa de capità als Savis del Poble?", {"capita": "s"}, f'first(§[] | select({nm("equip","els savis del poble")})) | {{capita: .capita}}')
e("Membres de l'equip Resposta Incorrecta", {"membres": "a"}, f'first(§[] | select({nm("equip","resposta incorrecta")})) | {{membres: .membres}}')
e("On es juga el trivial d'avui?", {"bar": "s"}, 'first(¤[] | select(.data == "2027-03-23")) | {bar: .bar}')
e("De què va la ronda del 26 de març?", {"tema": "s"}, 'first(¤[] | select(.data == "2027-03-26")) | {tema: .tema}')
e("Equip visitant a la jornada del 6 d'abril", {"visitant": "s"}, 'first(¤[] | select(.data == "2027-04-06")) | {visitant: .visitant}')
e("Quants partits ha jugat Pregunta i Gat?", {"partits": "i"}, f'first(§[] | select({nm("equip","pregunta i gat")})) | {{partits: .partits}}')
e("Quants equips hi ha a la lliga?", {"total": "i"}, '{total: (§ | length)}')
e("Quantes jornades queden per jugar?", {"total": "i"}, '{total: ([¤[] | select(.data > "2027-03-23")] | length)}')
e("Nombre d'equips amb més de 10 punts", {"total": "i"}, '{total: ([§[] | select(.punts > 10)] | length)}')
e("Quantes jornades es fan al Cafè de la Plaça?", {"total": "i"}, f'{{total: ([¤[] | select({nm("bar","cafè de la plaça")})] | length)}}')
e("Suma dels punts de tots els equips", {"punts": "i"}, '{punts: (([§[] | .punts] | add) // 0)}')
e("Quanta gent hi ha per equip, de mitjana?", {"mitjana": "n"}, '{mitjana: ([§[] | .membres | length] | add / length)}')
e("Total de partits jugats pels equips de més de 10 punts", {"partits": "i"}, '{partits: (([§[] | select(.punts > 10) | .partits] | add) // 0)}')
e("Quants punts tenen de mitjana els equips que han fet 8 partits?", {"mitjana": "n"}, '{mitjana: ([§[] | select(.partits == 8) | .punts] | add / length)}')
e("Quins equips tenen menys de 10 punts?", {"equips": "a"}, '{equips: [§[] | select(.punts < 10) | .equip]}')
e("Dates de les jornades al Bar Cal Pep", {"dies": "a"}, f'{{dies: [¤[] | select({nm("bar","bar cal pep")}) | .data]}}')
e("Noms dels capitans de tots els equips", {"capitans": "a"}, '{capitans: [§[] | .capita]}')
e("Quins temes queden per sortir?", {"temes": "a"}, '{temes: [¤[] | select(.data > "2027-03-23") | .tema]}')
e("Qui va primer a la lliga?", {"equip": "s"}, '§ | max_by(.punts) | {equip: .equip}')
e("Quin equip és l'últim de la classificació?", {"equip": "s"}, '§ | min_by(.punts) | {equip: .equip}')
e("Tema de la propera jornada", {"tema": "s"}, '[¤[] | select(.data >= "2027-03-23")] | min_by(.data) | {tema: .tema}')
e("Hi ha trivial avui?", {"hi_ha_trivial": "b"}, '{hi_ha_trivial: any(¤[]; .data == "2027-03-23")}')
e("Quantes jornades hi ha aquesta setmana?", {"total": "i"}, f'{{total: ([¤[] | select({week(*THIS_W)})] | length)}}')
e("Quin tema va tocar la setmana passada?", {"tema": "s"}, f'first(¤[] | select({week(*LAST_W)})) | {{tema: .tema}}')
e("Qui juga de local la setmana que ve?", {"locals": "a"}, f'{{locals: [¤[] | select({week(*NEXT_W)}) | .local]}}')
e("Quants punts i quants partits té Neurones en Vaga?", {"punts": "i", "partits": "i"}, f'first(§[] | select({nm("equip","neurones en vaga")})) | {{punts: .punts, partits: .partits}}')
e("Qui lidera Pregunta i Gat i quanta gent hi juga?", {"capita": "s", "total_membres": "i"}, f'first(§[] | select({nm("equip","pregunta i gat")})) | {{capita: .capita, total_membres: (.membres | length)}}')
e("Qui és el capità dels Cervells Fosos i quin còmic té ara el Valentí?", {"capita": "s", "titol": "s"},
  f'{{capita: (first(.classificacio_trivial[] | select({nm("equip","cervells fosos")})) | .capita), titol: (first(.comics_prestats[] | select({nm("qui_el_te","valentí")} and (.retornat | not))) | .titol)}}',
  ["classificacio_trivial", "comics_prestats"])
e("Quin va ser el resultat de la jornada del 9 de març?", {"resultat": "s"}, None)

# ----- lego -----
e = maker("construccions_lego")
e("Quantes peces té la Torre Eiffel?", {"peces": "i"}, f'first(§[] | select({nm("nom","torre eiffel")})) | {{peces: .peces}}')
e("Qui està construint l'estació lunar?", {"constructor": "s"}, f'first(§[] | select({nm("nom","estació lunar")})) | {{constructor: .constructor}}')
e("El tren ja està acabat?", {"acabada": "b"}, f'first(§[] | select({nm("nom","tren exprés")})) | {{acabada: .acabada}}')
e("Quin dia va començar la Mia el vaixell pirata?", {"data_inici": "d"}, f'first(§[] | select({nm("nom","vaixell pirata")})) | {{data_inici: .data_inici}}')
e("Tema de la construcció Dragó de Foc", {"tema": "s"}, f'first(§[] | select({nm("nom","dragó de foc")})) | {{tema: .tema}}')
e("Què té la Mia pendent d'acabar?", {"nom": "s"}, f'first(§[] | select({nm("constructor","mia")} and (.acabada | not))) | {{nom: .nom}}')
e("Qui va construir el far?", {"constructor": "s"}, 'first(§[] | select(.nom | ascii_downcase | contains("far"))) | {constructor: .constructor}')
e("Quantes construccions tenim?", {"total": "i"}, '{total: (§ | length)}')
e("Quantes n'ha acabat el Nil?", {"total": "i"}, f'{{total: ([§[] | select({nm("constructor","nil")} and .acabada)] | length)}}')
e("Nombre de construccions sense acabar", {"total": "i"}, '{total: ([§[] | select(.acabada | not)] | length)}')
e("Quantes construccions són de l'espai?", {"total": "i"}, f'{{total: ([§[] | select({nm("tema","espai")})] | length)}}')
e("Total de peces de totes les construccions", {"peces": "i"}, '{peces: (([§[] | .peces] | add) // 0)}')
e("De mitjana, quantes peces té una cosa de la Júlia?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("constructor","júlia")}) | .peces] | add / length)}}')
e("Suma de peces de les construccions acabades", {"peces": "i"}, '{peces: (([§[] | select(.acabada) | .peces] | add) // 0)}')
e("Quantes peces ha fet servir l'Arnau en total?", {"peces": "i"}, f'{{peces: (([§[] | select({nm("constructor","arnau")}) | .peces] | add) // 0)}}')
e("Què ha construït el Nil?", {"noms": "a"}, f'{{noms: [§[] | select({nm("constructor","nil")}) | .nom]}}')
e("Quines construccions passen de 2000 peces?", {"noms": "a"}, '{noms: [§[] | select(.peces > 2000) | .nom]}')
e("Noms de qui construeix", {"constructors": "a"}, '{constructors: ([§[] | .constructor] | unique)}')
e("Quines coses de pirates tenim?", {"noms": "a"}, f'{{noms: [§[] | select({nm("tema","pirates")}) | .nom]}}')
e("Quina és la construcció més gran?", {"nom": "s"}, '§ | max_by(.peces) | {nom: .nom}')
e("Quina construcció té menys peces?", {"nom": "s"}, '§ | min_by(.peces) | {nom: .nom}')
e("Què és el darrer que s'ha començat?", {"nom": "s"}, '[§[] | select(.data_inici <= "2027-03-23")] | max_by(.data_inici) | {nom: .nom}')
e("S'ha començat alguna cosa avui?", {"ha_comencat": "b"}, '{ha_comencat: any(§[]; .data_inici == "2027-03-23")}')
e("Quantes construccions hem començat aquesta setmana?", {"total": "i"}, f'{{total: ([§[] | select({week(*THIS_W, f="data_inici")})] | length)}}')
e("Total de peces de les construccions començades aquest mes", {"peces": "i"}, f'{{peces: (([§[] | select({week(*MONTH, f="data_inici")}) | .peces] | add) // 0)}}')
e("Què es va començar la setmana passada?", {"noms": "a"}, f'{{noms: [§[] | select({week(*LAST_W, f="data_inici")}) | .nom]}}')
e("Quantes peces i quin tema té el Vaixell Pirata?", {"peces": "i", "tema": "s"}, f'first(§[] | select({nm("nom","vaixell pirata")})) | {{peces: .peces, tema: .tema}}')
e("Quantes construccions té la Mia i quantes peces sumen?", {"total": "i", "peces": "i"},
  f'{{total: ([§[] | select({nm("constructor","mia")})] | length), peces: (([§[] | select({nm("constructor","mia")}) | .peces] | add) // 0)}}')
e("Quantes peces té el Dragó de Foc i què canta el Dani avui?", {"peces": "i", "canco": "s"},
  f'{{peces: (first(.construccions_lego[] | select({nm("nom","dragó de foc")})) | .peces), canco: (first(.cua_karaoke[] | select({nm("cantant","dani")} and .data == "2027-03-23")) | .canco)}}',
  ["construccions_lego", "cua_karaoke"])
e("Quant va costar la Torre Eiffel?", {"euros": "n"}, None)

# ----- comics -----
e = maker("comics_prestats")
e("Qui té el Mafalda 2?", {"qui_el_te": "s"}, f'first(§[] | select({nm("titol","mafalda 2")})) | {{qui_el_te: .qui_el_te}}')
e("Quan s'ha de tornar l'Astèrix el Gladiador?", {"data_retorn": "d"}, 'first(§[] | select(.titol | ascii_downcase | contains("gladiador"))) | {data_retorn: .data_retorn}')
e("Pàgines del còmic Les Aventures de Spirou", {"pagines": "i"}, 'first(§[] | select(.titol | ascii_downcase | contains("spirou"))) | {pagines: .pagines}')
e("El Marcel ja ha tornat el Cetre d'Ottokar?", {"ha_tornat": "b"}, 'first(§[] | select(.titol | ascii_downcase | contains("ottokar"))) | {ha_tornat: .retornat}')
e("Sèrie del còmic El Lotus Blau", {"serie": "s"}, 'first(§[] | select(.titol | ascii_downcase | contains("lotus"))) | {serie: .serie}')
e("Quin còmic té la Rita sense tornar?", {"titol": "s"}, f'first(§[] | select({nm("qui_el_te","rita")} and (.retornat | not))) | {{titol: .titol}}')
e("Qui s'ha endut l'Astèrix i Cleòpatra?", {"qui_el_te": "s"}, 'first(§[] | select(.titol | ascii_downcase | contains("cleòpatra"))) | {qui_el_te: .qui_el_te}')
e("Nombre de còmics encara sense retornar", {"total": "i"}, '{total: ([§[] | select(.retornat | not)] | length)}')
e("Quants còmics de Tintín hi ha?", {"total": "i"}, f'{{total: ([§[] | select({nm("serie","tintín")})] | length)}}')
e("Quants còmics ha agafat l'Eloi?", {"total": "i"}, f'{{total: ([§[] | select({nm("qui_el_te","eloi")})] | length)}}')
e("Quants préstecs hem fet en total?", {"total": "i"}, '{total: (§ | length)}')
e("Total de pàgines dels còmics que encara té el Marcel", {"pagines": "i"}, f'{{pagines: (([§[] | select({nm("qui_el_te","marcel")} and (.retornat | not)) | .pagines] | add) // 0)}}')
e("Quantes pàgines té de mitjana un Mafalda?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("serie","mafalda")}) | .pagines] | add / length)}}')
e("Pàgines totals dels còmics ja tornats", {"pagines": "i"}, '{pagines: (([§[] | select(.retornat) | .pagines] | add) // 0)}')
e("Els còmics de l'Eloi, quantes pàgines tenen de mitjana?", {"mitjana": "n"}, f'{{mitjana: ([§[] | select({nm("qui_el_te","eloi")}) | .pagines] | add / length)}}')
e("Quins còmics s'ha emportat l'Eloi?", {"titols": "a"}, f'{{titols: [§[] | select({nm("qui_el_te","eloi")}) | .titol]}}')
e("Qui té còmics pendents de tornar?", {"noms": "a"}, '{noms: ([§[] | select(.retornat | not) | .qui_el_te] | unique)}')
e("Sèries de còmics disponibles", {"series": "a"}, '{series: ([§[] | .serie] | unique)}')
e("Quins còmics són gruixuts, de més de cent pàgines?", {"titols": "a"}, '{titols: [§[] | select(.pagines > 100) | .titol]}')
e("Quin és el còmic més gruixut?", {"titol": "s"}, '§ | max_by(.pagines) | {titol: .titol}')
e("Quin còmic porta més retard per tornar?", {"titol": "s"}, '[§[] | select(.retornat | not)] | min_by(.data_retorn) | {titol: .titol}')
e("Quin és el proper còmic que s'ha de tornar?", {"titol": "s"}, '[§[] | select(.data_retorn >= "2027-03-23")] | min_by(.data_retorn) | {titol: .titol}')
e("Algú ha de tornar res demà?", {"hi_ha_retorns": "b"}, '{hi_ha_retorns: any(§[]; .data_retorn == "2027-03-24")}')
e("Quins còmics s'han de tornar aquesta setmana?", {"titols": "a"}, f'{{titols: [§[] | select({week(*THIS_W, f="data_retorn")} and (.retornat | not)) | .titol]}}')
e("Quants còmics s'han de tornar la setmana que ve?", {"total": "i"}, f'{{total: ([§[] | select({week(*NEXT_W, f="data_retorn")})] | length)}}')
e("Quins còmics tocava tornar la setmana passada?", {"titols": "a"}, f'{{titols: [§[] | select({week(*LAST_W, f="data_retorn")}) | .titol]}}')
e("Qui té el Mafalda 1 i quan l'ha de tornar?", {"qui_el_te": "s", "data_retorn": "d"}, f'first(§[] | select({nm("titol","mafalda 1")})) | {{qui_el_te: .qui_el_te, data_retorn: .data_retorn}}')
e("Quantes pàgines té El Lotus Blau i de quina sèrie és?", {"pagines": "i", "serie": "s"}, f'first(§[] | select({nm("titol","el lotus blau")})) | {{pagines: .pagines, serie: .serie}}')
e("Qui té el Mafalda 2 i qui canta primer avui al karaoke?", {"qui_el_te": "s", "primer_cantant": "s"},
  f'{{qui_el_te: (first(.comics_prestats[] | select({nm("titol","mafalda 2")})) | .qui_el_te), primer_cantant: (first(.cua_karaoke[] | select(.data == "2027-03-23" and .ordre == 1)) | .cantant)}}',
  ["comics_prestats", "cua_karaoke"])
e("Qui va dibuixar El Lotus Blau?", {"autor": "s"}, None)

# ----- karaoke -----
e = maker("cua_karaoke", "repertori_karaoke")
e("Qui canta Al mar!?", {"cantant": "s"}, f'first(§[] | select({nm("canco","al mar!")})) | {{cantant: .cantant}}')
e("Què canta el Dani avui?", {"canco": "s"}, f'first(§[] | select({nm("cantant","dani")} and .data == "2027-03-23")) | {{canco: .canco}}')
e("Artista de la cançó Waterloo", {"artista": "s"}, f'first(¤[] | select({nm("canco","waterloo")})) | {{artista: .artista}}')
e("Quant dura L'Estaca?", {"durada_min": "n"}, f'first(¤[] | select({NM_ESTACA})) | {{durada_min: .durada_min}}')
e("Idioma de la cançó Jean-Luc", {"idioma": "s"}, f'first(¤[] | select({nm("canco","jean-luc")})) | {{idioma: .idioma}}')
e("Quin torn té la Sònia el 26 de març?", {"ordre": "i"}, f'first(§[] | select({nm("cantant","sònia")} and .data == "2027-03-26")) | {{ordre: .ordre}}')
e("La Carla ja ha cantat l'Al mar!?", {"ha_cantat": "b"}, f'first(§[] | select({nm("cantant","carla")} and {nm("canco","al mar!")})) | {{ha_cantat: .cantada}}')
e("Quantes cançons hi ha al repertori?", {"total": "i"}, '{total: (¤ | length)}')
e("Quantes cançons té apuntades el Xavi?", {"total": "i"}, f'{{total: ([§[] | select({nm("cantant","xavi")})] | length)}}')
e("Quantes cançons queden per cantar avui?", {"total": "i"}, '{total: ([§[] | select(.data == "2027-03-23" and (.cantada | not))] | length)}')
e("Nombre de cançons en anglès", {"total": "i"}, f'{{total: ([¤[] | select({nm("idioma","anglès")})] | length)}}')
e("Total de minuts de les cançons del repertori", {"minuts": "n"}, '{minuts: (([¤[] | .durada_min] | add) // 0)}')
e("Quant duren de mitjana les cançons en català?", {"mitjana": "n"}, f'{{mitjana: ([¤[] | select({nm("idioma","català")}) | .durada_min] | add / length)}}')
e("Quants minuts sumen les cançons d'ABBA?", {"minuts": "n"}, f'{{minuts: (([¤[] | select({nm("artista","abba")}) | .durada_min] | add) // 0)}}')
e("Durada mitjana de les cançons en anglès", {"mitjana": "n"}, f'{{mitjana: ([¤[] | select({nm("idioma","anglès")}) | .durada_min] | add / length)}}')
e("Quines cançons té apuntades la Carla?", {"cancons": "a"}, f'{{cancons: [§[] | select({nm("cantant","carla")}) | .canco]}}')
e("Qui canta avui?", {"cantants": "a"}, '{cantants: [§[] | select(.data == "2027-03-23") | .cantant]}')
e("Cançons de més de 4 minuts", {"cancons": "a"}, '{cancons: [¤[] | select(.durada_min > 4) | .canco]}')
e("Quins artistes hi ha al repertori?", {"artistes": "a"}, '{artistes: ([¤[] | .artista] | unique)}')
e("Quina és la cançó més llarga?", {"canco": "s"}, '¤ | max_by(.durada_min) | {canco: .canco}')
e("Quina cançó dura menys?", {"canco": "s"}, '¤ | min_by(.durada_min) | {canco: .canco}')
e("Qui serà el següent a cantar?", {"cantant": "s"}, 'first(§[] | select(.cantada | not)) | {cantant: .cantant}')
e("Qui canta primer avui?", {"cantant": "s"}, 'first(§[] | select(.data == "2027-03-23" and .ordre == 1)) | {cantant: .cantant}')
e("Quantes cançons hi ha apuntades aquesta setmana?", {"total": "i"}, f'{{total: ([§[] | select({week(*THIS_W)})] | length)}}')
e("Què es va cantar la setmana passada?", {"cancons": "a"}, f'{{cancons: [§[] | select({week(*LAST_W)}) | .canco]}}')
e("Qui s'ha apuntat per la setmana que ve?", {"cantants": "a"}, f'{{cantants: [§[] | select({week(*NEXT_W)}) | .cantant]}}')
e("De qui és Boig per tu i quant dura?", {"artista": "s", "durada_min": "n"}, f'first(¤[] | select({nm("canco","boig per tu")})) | {{artista: .artista, durada_min: .durada_min}}')
e("Avui, quantes cançons hi ha a la cua i quantes ja s'han cantat?", {"total": "i", "cantades": "i"},
  '{total: ([§[] | select(.data == "2027-03-23")] | length), cantades: ([§[] | select(.data == "2027-03-23" and .cantada)] | length)}')
e("Qui canta Al mar! i quin tema té el trivial d'avui?", {"cantant": "s", "tema": "s"},
  f'{{cantant: (first(.cua_karaoke[] | select({nm("canco","al mar!")})) | .cantant), tema: (first(.jornades_trivial[] | select(.data == "2027-03-23")) | .tema)}}',
  ["cua_karaoke", "jornades_trivial"])
e("Quants punts ha tret la Carla?", {"punts": "n"}, None)


# ---------- verify ----------
def check(props, out):
    if not isinstance(out, dict) or list(out.keys()) != list(props.keys()) and set(out) != set(props):
        return "keys"
    for k, t in props.items():
        v = out[k]
        if v is None:
            return "null " + k
        if t == "s" or t == "d":
            ok = isinstance(v, str)
        elif t == "b":
            ok = isinstance(v, bool)
        elif t == "i":
            ok = isinstance(v, (int, float)) and not isinstance(v, bool) and float(v).is_integer()
        elif t == "n":
            ok = isinstance(v, (int, float)) and not isinstance(v, bool)
        else:
            ok = isinstance(v, list) and all(isinstance(x, str) for x in v)
        if not ok:
            return "type " + k
    return None


kept, dropped = [], 0
for question, props, qs, f in EX:
    if f is None:
        kept.append({"question": question, "schema": sch(props), "queries": [], "filter": None})
        print("U", question)
        continue
    inp = json.dumps({q: R[q] for q in qs})
    r = subprocess.run(["jq", "-c", f], input=inp, capture_output=True, text=True)
    if r.returncode != 0 or not r.stdout.strip():
        print("FAIL", question, r.stderr[:200])
        dropped += 1
        continue
    out = json.loads(r.stdout)
    err = check(props, out)
    if err:
        print("BAD", err, question, r.stdout)
        dropped += 1
        continue
    print(question, "=>", json.dumps(out, ensure_ascii=False))
    kept.append({"question": question, "schema": sch(props), "queries": qs, "filter": f})

json.dump({"date": DATE, "tools": TOOLS, "examples": kept}, open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t28.json", "w"), ensure_ascii=False, indent=1)
print("kept", len(kept), "dropped", dropped)
