DATE = "2026-11-30"

def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

deures = rec(["assignatura", "tasca", "data_entrega", "feta", "minuts"], [
    ("Matemàtiques", "fitxa de fraccions", "2026-11-27", True, 30),
    ("Català", "redacció sobre la tardor", "2026-12-02", False, 45),
    ("Anglès", "llegir el capítol 3", "2026-12-01", False, 20),
    ("Ciències", "treball dels ecosistemes", "2026-12-10", False, 90),
    ("Matemàtiques", "problemes de geometria", "2026-12-03", False, 40),
    ("Socials", "mapa de Catalunya", "2026-11-25", True, 35),
    ("Català", "dictat de paraules", "2026-11-30", False, 15),
    ("Anglès", "vocabulari de la unit 5", "2026-12-08", False, 25),
    ("Música", "partitura de la cançó de Nadal", "2026-12-15", False, 30),
    ("Ciències", "resum de la lliçó 4", "2026-11-20", True, 20),
    ("Socials", "preguntes de la Revolució Industrial", "2026-12-04", False, 50),
])

examens = rec(["assignatura", "data", "hora", "aula", "tipus", "durada"], [
    ("Matemàtiques", "2026-12-02", "09:00", "Aula 3", "escrit", 60),
    ("Català", "2026-12-09", "10:30", "Aula 3", "escrit", 60),
    ("Anglès", "2026-12-04", "11:00", "Laboratori", "oral", 15),
    ("Ciències", "2026-12-14", "09:00", "Aula 5", "test", 45),
    ("Socials", "2026-11-26", "12:00", "Aula 3", "escrit", 50),
    ("Música", "2026-12-17", "10:00", "Aula de música", "pràctic", 30),
    ("Educació física", "2026-12-11", "16:00", "Pavelló", "pràctic", 40),
    ("Matemàtiques", "2026-11-18", "09:00", "Aula 3", "escrit", 60),
    ("Anglès", "2026-12-18", "11:00", "Laboratori", "escrit", 60),
    ("Ciències", "2026-12-01", "09:30", "Aula 5", "test", 30),
    ("Socials", "2026-12-16", "12:00", "Aula 3", "escrit", 50),
])

assistencia = rec(["alumne", "data", "estat", "motiu", "minuts_perduts"], [
    ("Laia", "2026-11-26", "absent", "grip", 360),
    ("Laia", "2026-11-27", "absent", "grip", 360),
    ("Pau", "2026-11-27", "retard", "autobús", 20),
    ("Jan", "2026-11-30", "absent", "dentista", 360),
    ("Mariona", "2026-11-30", "retard", "s'ha adormit", 10),
    ("Pau", "2026-11-24", "absent", "grip", 360),
    ("Núria", "2026-11-25", "absent", "dentista", 360),
    ("Jan", "2026-11-18", "retard", "autobús", 15),
    ("Mariona", "2026-11-12", "absent", "viatge", 360),
    ("Biel", "2026-11-30", "absent", "grip", 360),
    ("Núria", "2026-11-10", "retard", "autobús", 25),
])

menu_menjador = rec(["data", "primer_plat", "segon_plat", "postres", "calories"], [
    ("2026-11-25", "llenties", "hamburguesa de vedella", "iogurt", 760),
    ("2026-11-26", "macarrons", "pollastre rostit", "fruita", 720),
    ("2026-11-27", "sopa de verdures", "peix al forn", "iogurt", 650),
    ("2026-11-30", "llenties", "truita de patates", "fruita", 690),
    ("2026-12-01", "arròs amb tomàquet", "hamburguesa de vedella", "flam", 780),
    ("2026-12-02", "crema de carbassa", "croquetes", "fruita", 700),
    ("2026-12-03", "espaguetis", "llom a la planxa", "iogurt", 740),
    ("2026-12-04", "escudella", "botifarra amb mongetes", "fruita", 810),
    ("2026-12-07", "amanida", "lluç arrebossat", "mandarina", 640),
    ("2026-12-09", "macarrons", "pollastre rostit", "fruita", 720),
    ("2026-12-10", "sopa de galets", "truita de patates", "flam", 730),
])

quotes_ampa = rec(["familia", "concepte", "euros", "data_limit", "pagada"], [
    ("Puig", "quota anual", 40, "2026-10-31", True),
    ("Soler", "quota anual", 40, "2026-10-31", True),
    ("Vidal", "quota anual", 40, "2026-10-31", False),
    ("Ferrer", "quota anual", 40, "2026-10-31", True),
    ("Puig", "excursió de Nadal", 15, "2026-12-10", False),
    ("Soler", "excursió de Nadal", 15, "2026-12-10", True),
    ("Ferrer", "excursió de Nadal", 15, "2026-12-04", False),
    ("Roca", "quota anual", 40, "2026-10-31", True),
    ("Roca", "excursió de Nadal", 15, "2026-12-18", False),
    ("Vidal", "samarretes", 12, "2026-11-20", True),
    ("Mas", "samarretes", 24, "2026-11-20", False),
    ("Mas", "quota anual", 40, "2026-11-30", True),
])

extraescolars = rec(["activitat", "dia", "propera_sessio", "monitor", "preu_mensual", "apuntats"], [
    ("Futbol sala", "dilluns", "2026-11-30", "Jordi", 25, ["Pau", "Biel", "Jan"]),
    ("Teatre", "dimarts", "2026-12-01", "Marta", 22, ["Laia", "Mariona", "Núria"]),
    ("Anglès", "dimecres", "2026-12-02", "Emily", 30, ["Pau", "Laia"]),
    ("Escacs", "dilluns", "2026-12-07", "Quim", 18, ["Jan", "Biel"]),
    ("Dansa", "divendres", "2026-12-04", "Marta", 24, ["Mariona", "Núria", "Laia"]),
    ("Robòtica", "dimarts", "2026-12-01", "Quim", 35, ["Pau", "Jan", "Biel"]),
    ("Bàsquet", "dijous", "2026-12-10", "Jordi", 25, ["Biel", "Pau"]),
    ("Cant coral", "dimecres", "2026-12-09", "Emily", 20, ["Núria", "Mariona"]),
    ("Pintura", "dijous", "2026-12-03", "Clàudia", 28, ["Laia", "Jan"]),
])

DATA = {
    "deures": deures, "examens": examens, "assistencia": assistencia,
    "menu_menjador": menu_menjador, "quotes_ampa": quotes_ampa,
    "extraescolars": extraescolars,
}

DESC = {
    "deures": "Torna els deures de l'escola: assignatura, tasca, data d'entrega, si ja està feta i els minuts que porta.",
    "examens": "Torna el calendari d'exàmens: assignatura, data, hora, aula, tipus d'examen i durada en minuts.",
    "assistencia": "Torna les faltes i els retards de la classe: alumne, data, si va faltar o va arribar tard, el motiu i els minuts de classe perduts.",
    "menu_menjador": "Torna el menú del menjador de cada dia: data, primer plat, segon plat, postres i calories.",
    "quotes_ampa": "Torna els rebuts de l'AMPA: família, concepte, euros, data límit i si està pagat.",
    "extraescolars": "Torna les activitats extraescolars: activitat, dia de la setmana, data de la propera sessió, monitor, preu mensual i llista d'alumnes apuntats.",
}

TOOLS = [
    ("Deures de l'escola", ["deures"]),
    ("Calendari d'exàmens", ["examens"]),
    ("Assistència a classe", ["assistencia"]),
    ("Menú del menjador", ["menu_menjador"]),
    ("Quotes de l'AMPA", ["quotes_ampa"]),
    ("Extraescolars", ["extraescolars"]),
]
