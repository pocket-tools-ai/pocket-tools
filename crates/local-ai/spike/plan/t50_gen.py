import json, subprocess, sys

DATE = "2027-01-13"
NAMES = {"S": "sessions_natacio", "E": "entrenadors", "I": "inscripcions_competicions",
         "R": "reserves_carrers", "P": "prestecs_material", "Q": "quotes_club"}

W = ("2027-01-11", "2027-01-17"); N = ("2027-01-18", "2027-01-24"); L = ("2027-01-04", "2027-01-10")
M = ("2027-01-01", "2027-01-31"); PM = ("2026-12-01", "2026-12-31"); L7 = ("2027-01-07", "2027-01-13")
NM = ("2027-02-01", "2027-02-28")

def R(f, r): return '.%s >= "%s" and .%s <= "%s"' % (f, r[0], f, r[1])
def nm(f, v): return '(.%s | ascii_downcase) == "%s"' % (f, v)
def ne(f, v): return '(.%s | ascii_downcase) != "%s"' % (f, v)
def ct(f, v): return '(.%s | ascii_downcase | contains("%s"))' % (f, v)
def SUM(k, q, c, f): return '{%s: (([.@%s[] | select(%s) | .%s] | add) // 0)}' % (k, q, c, f)
def CNT(k, q, c): return '{%s: ([.@%s[] | select(%s)] | length)}' % (k, q, c)
def LST(k, q, c, f): return '{%s: [.@%s[] | select(%s) | .%s]}' % (k, q, c, f)
def LKP(k, q, c, f): return '{%s: (first(.@%s[] | select(%s)) | .%s)}' % (k, q, c, f)
def AVG(k, q, c, f): return '{%s: ([.@%s[] | select(%s) | .%s] | add / length)}' % (k, q, c, f)

TYPES = {"s": {"type": "string"}, "n": {"type": "number"}, "i": {"type": "integer"},
         "b": {"type": "boolean"}, "a": {"type": "array", "items": {"type": "string"}},
         "d": {"type": "string", "description": "AAAA-MM-DD"}}
examples = []
expects = []
def ex(q, props, qs, filt, expect=None):
    p = {}
    for part in props.split(","):
        k, t = part.split(":")
        p[k] = dict(TYPES[t])
    schema = {"type": "object", "properties": p, "required": list(p)}
    names = [NAMES[c] for c in qs]
    f = None
    if filt is not None:
        f = filt
        for c, n in NAMES.items():
            f = f.replace("@" + c, n)
    examples.append({"question": q, "schema": schema, "queries": names, "filter": f})
    expects.append(expect)

def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

data = {}
data["S"] = rec(["dia", "grup", "hora_inici", "minuts", "piscina", "entrenador", "assistents"], [
    ("2026-12-16", "Iniciació", "17:30", 45, "Piscina Municipal", "Marta Vidal", 12),
    ("2026-12-21", "Absoluts", "19:00", 90, "Piscina Municipal", "Jordi Pons", 18),
    ("2026-12-28", "Infantils", "18:00", 60, "Club Nàutic", "Marta Vidal", 14),
    ("2027-01-05", "Absoluts", "19:00", 90, "Piscina Municipal", "Jordi Pons", 16),
    ("2027-01-07", "Màsters", "20:30", 60, "Piscina Municipal", "Sílvia Roca", 9),
    ("2027-01-11", "Infantils", "18:00", 60, "Club Nàutic", "Marta Vidal", 15),
    ("2027-01-12", "Iniciació", "17:30", 45, "Piscina Municipal", "Oriol Ferrer", 11),
    ("2027-01-14", "Absoluts", "19:00", 90, "Piscina Municipal", "Jordi Pons", 17),
    ("2027-01-19", "Màsters", "20:30", 60, "Piscina Municipal", "Sílvia Roca", 10),
    ("2027-01-21", "Iniciació", "17:30", 45, "Club Nàutic", "Oriol Ferrer", 10),
    ("2027-01-26", "Infantils", "18:00", 60, "Club Nàutic", "Marta Vidal", 13)])
data["E"] = rec(["nom", "anys_experiencia", "especialitat", "euros_hora", "temps_complet", "propera_revisio"], [
    ("Marta Vidal", 12, "Infantils", 22, True, "2027-01-14"),
    ("Jordi Pons", 20, "Absoluts", 28, True, "2027-01-18"),
    ("Sílvia Roca", 8, "Màsters", 18, False, "2027-01-27"),
    ("Oriol Ferrer", 3, "Iniciació", 14, False, "2027-02-03"),
    ("Anna Soler", 15, "Salvament", 25, True, "2027-01-15"),
    ("Pau Casals", 1, "Iniciació", 12, False, "2027-02-10"),
    ("Núria Bosch", 8, "Absoluts", 20, True, "2027-01-13"),
    ("Ferran Mas", 25, "Màsters", 30, False, "2027-02-17")])
data["I"] = rec(["nadador", "prova", "competicio", "data", "quota", "pagada"], [
    ("Laia Serra", "100 lliures", "Trofeu de Nadal", "2026-12-20", 15, True),
    ("Biel Camps", "200 esquena", "Trofeu de Nadal", "2026-12-20", 15, True),
    ("Júlia Prat", "50 papallona", "Trofeu de Nadal", "2026-12-20", 12, True),
    ("Laia Serra", "200 estils", "Copa Catalana", "2027-01-17", 25, True),
    ("Marc Puig", "100 braça", "Copa Catalana", "2027-01-17", 25, False),
    ("Biel Camps", "100 lliures", "Copa Catalana", "2027-01-17", 25, False),
    ("Aleix Ribes", "400 lliures", "Open de Girona", "2027-01-24", 32, False),
    ("Júlia Prat", "100 esquena", "Open de Girona", "2027-01-24", 30, True),
    ("Marc Puig", "50 lliures", "Campionat Comarcal", "2027-02-07", 18, False),
    ("Laia Serra", "100 papallona", "Campionat Comarcal", "2027-02-07", 18, False)])
data["R"] = rec(["data", "hora", "carrer", "minuts", "qui_reserva", "confirmada"], [
    ("2026-12-18", "07:00", 2, 60, "Club Veterans", True),
    ("2026-12-30", "19:00", 4, 90, "Jordi Pons", True),
    ("2027-01-06", "18:00", 1, 60, "Escola Sant Jordi", True),
    ("2027-01-10", "10:00", 3, 120, "Família Roca", False),
    ("2027-01-12", "20:00", 5, 60, "Club Veterans", True),
    ("2027-01-14", "07:00", 2, 45, "Sílvia Roca", True),
    ("2027-01-16", "11:00", 6, 90, "Escola Sant Jordi", False),
    ("2027-01-16", "12:30", 4, 60, "Família Roca", True),
    ("2027-01-21", "19:30", 1, 120, "Club Veterans", False),
    ("2027-02-04", "18:00", 3, 60, "Jordi Pons", False)])
data["P"] = rec(["material", "unitats", "qui_ho_te", "data_prestec", "tornat", "fianca"], [
    ("Taulers de natació", 6, "Escola Sant Jordi", "2026-12-10", True, 30),
    ("Boies", 10, "Família Roca", "2026-12-22", False, 20),
    ("Paletes", 8, "Club Veterans", "2026-12-29", True, 25),
    ("Pull buoy", 4, "Jordi Pons", "2027-01-04", False, 15),
    ("Aletes", 12, "Escola Sant Jordi", "2027-01-08", False, 40),
    ("Cronòmetres", 3, "Sílvia Roca", "2027-01-11", False, 45),
    ("Taulers de natació", 5, "Núria Bosch", "2027-01-12", False, 25),
    ("Cinturons de flotació", 6, "Club Veterans", "2027-01-05", True, 18),
    ("Gorres", 20, "Família Roca", "2027-01-13", False, 10)])
data["P"].sort(key=lambda r: r["data_prestec"])
data["Q"] = rec(["soci", "concepte", "euros", "venciment", "pagada"], [
    ("Laia Serra", "Quota trimestral", 90, "2026-12-15", True),
    ("Biel Camps", "Quota trimestral", 90, "2026-12-15", True),
    ("Marc Puig", "Quota trimestral", 90, "2026-12-15", False),
    ("Júlia Prat", "Matrícula", 40, "2026-12-28", True),
    ("Aleix Ribes", "Matrícula", 40, "2027-01-04", False),
    ("Família Roca", "Quota familiar", 150, "2027-01-10", False),
    ("Laia Serra", "Samarreta del club", 25, "2027-01-14", False),
    ("Marc Puig", "Samarreta del club", 22, "2027-01-18", False),
    ("Clàudia Vila", "Quota trimestral", 90, "2027-01-20", False),
    ("Biel Camps", "Colònia d'hivern", 120, "2027-02-05", False)])

# ---------------- S sessions_natacio
ex("Quanta gent vindrà a nedar demà?", "persones:i", "S", SUM("persones", "S", '.dia == "2027-01-14"', "assistents"), {"persones": 17})
ex("Quantes sessions tenim aquesta setmana?", "total:i", "S", CNT("total", "S", R("dia", W)), {"total": 3})
ex("Quant temps passarem a l'aigua aquesta setmana?", "minuts:i", "S", SUM("minuts", "S", R("dia", W), "minuts"), {"minuts": 195})
ex("Quantes sessions vam fer el mes passat?", "total:i", "S", CNT("total", "S", R("dia", PM)), {"total": 3})
ex("Quina sessió ha tingut més gent i quin dia va ser?", "grup:s,dia:d", "S", '.@S | max_by(.assistents) | {grup: .grup, dia: .dia}', {"grup": "Absoluts", "dia": "2026-12-21"})
ex("Quin dia ha vingut menys gent i qui portava la sessió?", "dia:d,entrenador:s", "S", '.@S | min_by(.assistents) | {dia: .dia, entrenador: .entrenador}', {"dia": "2027-01-07", "entrenador": "Sílvia Roca"})
ex("Quina va ser l'última sessió que vam fer i de quin grup era?", "dia:d,grup:s", "S", '[.@S[] | select(.dia <= "2027-01-13")] | max_by(.dia) | {dia: .dia, grup: .grup}', {"dia": "2027-01-12", "grup": "Iniciació"})
ex("Quan toca nedar el pròxim cop i a quina hora?", "dia:d,hora:s", "S", '[.@S[] | select(.dia >= "2027-01-13")] | min_by(.dia) | {dia: .dia, hora: .hora_inici}', {"dia": "2027-01-14", "hora": "19:00"})
ex("A quina hora entrenen els màsters?", "hora:s", "S", LKP("hora", "S", nm("grup", "màsters"), "hora_inici"), {"hora": "20:30"})
ex("On nedem els infantils?", "lloc:s", "S", LKP("lloc", "S", nm("grup", "infantils"), "piscina"), {"lloc": "Club Nàutic"})
ex("Qui s'ocupa dels absoluts?", "entrenador:s", "S", LKP("entrenador", "S", nm("grup", "absoluts"), "entrenador"), {"entrenador": "Jordi Pons"})
ex("Quantes sessions porta en Jordi?", "total:i", "S", CNT("total", "S", nm("entrenador", "jordi pons")), {"total": 3})
ex("Quant temps hem dedicat als absoluts en total?", "minuts:i", "S", SUM("minuts", "S", nm("grup", "absoluts"), "minuts"), {"minuts": 270})
ex("Quantes sessions són al Club Nàutic?", "total:i", "S", CNT("total", "S", ct("piscina", "nàutic")), {"total": 4})
ex("Quanta gent ha passat pel Club Nàutic?", "persones:i", "S", SUM("persones", "S", ct("piscina", "nàutic"), "assistents"), {"persones": 52})
ex("Quins dies no ens toca la piscina municipal?", "dies:a", "S", '{dies: [.@S[] | select(.piscina | ascii_downcase | contains("municipal") | not) | .dia]}', {"dies": ["2026-12-28", "2027-01-11", "2027-01-21", "2027-01-26"]})
ex("Quins grups hi ha aquest mes sense comptar els infantils?", "grups:a", "S", '{grups: ([.@S[] | select(%s and %s) | .grup] | unique)}' % (R("dia", M), ne("grup", "infantils")), {"grups": ["Absoluts", "Iniciació", "Màsters"]})
ex("Què hi ha la setmana que ve?", "grups:a", "S", LST("grups", "S", R("dia", N), "grup"), {"grups": ["Màsters", "Iniciació"]})
ex("Quanta gent ha vingut aquests últims 7 dies?", "persones:i", "S", SUM("persones", "S", R("dia", L7), "assistents"), {"persones": 35})
ex("Quantes sessions hem fet els últims 7 dies?", "total:i", "S", CNT("total", "S", R("dia", L7)), {"total": 3})
ex("Quants minuts dura de mitjana la sessió dels infantils?", "mitjana:n", "S", AVG("mitjana", "S", nm("grup", "infantils"), "minuts"), {"mitjana": 60})
ex("Quanta gent ve de mitjana als màsters?", "mitjana:n", "S", AVG("mitjana", "S", nm("grup", "màsters"), "assistents"), {"mitjana": 9.5})
ex("Quantes sessions hi ha apuntades?", "total:i", "S", '{total: (.@S | length)}', {"total": 11})
ex("Quantes sessions ens queden a partir d'avui?", "total:i", "S", CNT("total", "S", '.dia >= "2027-01-13"'), {"total": 4})
ex("Hi ha sessió avui?", "hi_ha:b", "S", '{hi_ha: any(.@S[]; .dia == "2027-01-13")}', {"hi_ha": False})
ex("Quantes sessions no són dels absoluts?", "total:i", "S", CNT("total", "S", ne("grup", "absoluts")), {"total": 8})
ex("Quants vam ser dimarts passat?", "persones:i", "S", LKP("persones", "S", '.dia == "2027-01-05"', "assistents"), {"persones": 16})
ex("Qui va fer la sessió del 28 de desembre?", "entrenador:s", "S", LKP("entrenador", "S", '.dia == "2026-12-28"', "entrenador"), {"entrenador": "Marta Vidal"})
ex("Quants anys d'experiència té la Sílvia i a quina hora porta el seu grup?", "anys:i,hora:s", "SE",
   '{anys: (first(.@E[] | select(%s)) | .anys_experiencia), hora: (first(.@S[] | select(%s)) | .hora_inici)}' % (ct("nom", "sílvia"), ct("entrenador", "sílvia")), {"anys": 8, "hora": "20:30"})
ex("Quant val una sessió de natació?", "preu:n", "", None)

# ---------------- E entrenadors
ex("Quant fa que la Sílvia s'hi dedica?", "anys:i", "E", LKP("anys", "E", ct("nom", "sílvia"), "anys_experiencia"), {"anys": 8})
ex("Qui és el més veterà i quants anys fa que hi és?", "nom:s,anys:i", "E", '.@E | max_by(.anys_experiencia) | {nom: .nom, anys: .anys_experiencia}', {"nom": "Ferran Mas", "anys": 25})
ex("Qui té menys rodatge i quants anys porta?", "nom:s,anys:i", "E", '.@E | min_by(.anys_experiencia) | {nom: .nom, anys: .anys_experiencia}', {"nom": "Pau Casals", "anys": 1})
ex("Quants anys d'ofici té l'equip entre tots?", "anys:i", "E", '{anys: (([.@E[] | .anys_experiencia] | add) // 0)}', {"anys": 92})
ex("Quants entrenadors tenim?", "total:i", "E", '{total: (.@E | length)}', {"total": 8})
ex("Quants no treballen a temps complet?", "total:i", "E", CNT("total", "E", "(.temps_complet | not)"), {"total": 4})
ex("Quants hi treballen a temps complet?", "total:i", "E", CNT("total", "E", ".temps_complet"), {"total": 4})
ex("Qui hi és només a estones?", "noms:a", "E", LST("noms", "E", "(.temps_complet | not)", "nom"), {"noms": ["Sílvia Roca", "Oriol Ferrer", "Pau Casals", "Ferran Mas"]})
ex("Quant ens costaria una hora de tots plegats?", "euros:i", "E", '{euros: (([.@E[] | .euros_hora] | add) // 0)}', {"euros": 169})
ex("Quant cobra l'Anna per hora?", "euros:i", "E", LKP("euros", "E", ct("nom", "anna"), "euros_hora"), {"euros": 25})
ex("Qui és el que cobra més l'hora i quant?", "nom:s,euros:i", "E", '.@E | max_by(.euros_hora) | {nom: .nom, euros: .euros_hora}', {"nom": "Ferran Mas", "euros": 30})
ex("Qui ens surt més barat per hora i quant val?", "nom:s,euros:i", "E", '.@E | min_by(.euros_hora) | {nom: .nom, euros: .euros_hora}', {"nom": "Pau Casals", "euros": 12})
ex("Quant cobra de mitjana l'hora la gent de l'equip?", "mitjana:n", "E", '{mitjana: ([.@E[] | .euros_hora] | add / length)}', {"mitjana": 21.125})
ex("Quants tenen més de deu anys d'experiència?", "total:i", "E", CNT("total", "E", ".anys_experiencia > 10"), {"total": 4})
ex("Qui té menys de cinc anys d'experiència?", "noms:a", "E", LST("noms", "E", ".anys_experiencia < 5", "nom"), {"noms": ["Oriol Ferrer", "Pau Casals"]})
ex("Quants anys d'ofici tenen els dos de màsters entre tots dos?", "anys:i", "E", SUM("anys", "E", nm("especialitat", "màsters"), "anys_experiencia"), {"anys": 33})
ex("Qui porta els d'iniciació?", "noms:a", "E", LST("noms", "E", nm("especialitat", "iniciació"), "nom"), {"noms": ["Oriol Ferrer", "Pau Casals"]})
ex("Qui ha de passar la revisió aquesta setmana?", "noms:a", "E", LST("noms", "E", R("propera_revisio", W), "nom"), {"noms": ["Marta Vidal", "Anna Soler", "Núria Bosch"]})
ex("Quants tenen la revisió la setmana que ve?", "total:i", "E", CNT("total", "E", R("propera_revisio", N)), {"total": 1})
ex("Quants han de fer la revisió aquest mes?", "total:i", "E", CNT("total", "E", R("propera_revisio", M)), {"total": 5})
ex("Quants tenen la revisió el mes que ve?", "total:i", "E", CNT("total", "E", R("propera_revisio", NM)), {"total": 3})
ex("Quan toca la propera revisió i a qui?", "nom:s,data:d", "E", '[.@E[] | select(.propera_revisio >= "2027-01-13")] | min_by(.propera_revisio) | {nom: .nom, data: .propera_revisio}', {"nom": "Núria Bosch", "data": "2027-01-13"})
ex("Quina és la revisió que queda més lluny i de qui?", "nom:s,data:d", "E", '.@E | max_by(.propera_revisio) | {nom: .nom, data: .propera_revisio}', {"nom": "Ferran Mas", "data": "2027-02-17"})
ex("Quin carnet de salvament té l'Anna?", "carnet:s", "", None)
ex("Quants cobren més de 20 euros l'hora?", "total:i", "E", CNT("total", "E", ".euros_hora > 20"), {"total": 4})
ex("Quants no es dediquen a salvament?", "total:i", "E", CNT("total", "E", ne("especialitat", "salvament")), {"total": 7})
ex("Què ensenya la Núria?", "especialitat:s", "E", LKP("especialitat", "E", ct("nom", "núria"), "especialitat"), {"especialitat": "Absoluts"})
ex("Quant val una hora d'en Jordi i la Marta junts?", "euros:i", "E", SUM("euros", "E", "%s or %s" % (ct("nom", "jordi"), ct("nom", "marta")), "euros_hora"), {"euros": 50})
ex("Quants anys d'experiència té en Jordi i quanta gent va venir a la seva última sessió?", "anys:i,persones:i", "ES",
   '{anys: (first(.@E[] | select(%s)) | .anys_experiencia), persones: ([.@S[] | select(%s and .dia <= "2027-01-13")] | max_by(.dia) | .assistents)}' % (ct("nom", "jordi"), ct("entrenador", "jordi")), {"anys": 20, "persones": 16})
ex("Quan li toca la revisió a en Pau?", "data:d", "E", LKP("data", "E", ct("nom", "pau"), "propera_revisio"), {"data": "2027-02-10"})

# ---------------- I inscripcions_competicions
ex("Quants diners entraran de totes les inscripcions?", "euros:i", "I", '{euros: (([.@I[] | .quota] | add) // 0)}', {"euros": 215})
ex("Quant ens falta per cobrar?", "euros:i", "I", SUM("euros", "I", "(.pagada | not)", "quota"), {"euros": 118})
ex("Quantes inscripcions estan sense pagar?", "total:i", "I", CNT("total", "I", "(.pagada | not)"), {"total": 5})
ex("Quantes inscripcions ja s'han pagat?", "total:i", "I", CNT("total", "I", ".pagada"), {"total": 5})
ex("Qui ens deu diners?", "nedadors:a", "I", '{nedadors: ([.@I[] | select(.pagada | not) | .nadador] | unique)}', {"nedadors": ["Aleix Ribes", "Biel Camps", "Laia Serra", "Marc Puig"]})
ex("Quant ha de pagar en Marc?", "euros:i", "I", SUM("euros", "I", "%s and (.pagada | not)" % ct("nadador", "marc"), "quota"), {"euros": 43})
ex("Quantes proves nada la Laia?", "total:i", "I", CNT("total", "I", ct("nadador", "laia")), {"total": 3})
ex("Quines proves fa la Laia?", "proves:a", "I", LST("proves", "I", ct("nadador", "laia"), "prova"), {"proves": ["100 lliures", "200 estils", "100 papallona"]})
ex("Quina és la inscripció que val més i de qui és?", "nadador:s,euros:i", "I", '.@I | max_by(.quota) | {nadador: .nadador, euros: .quota}', {"nadador": "Aleix Ribes", "euros": 32})
ex("Quina és la inscripció més barata i de quina prova?", "prova:s,euros:i", "I", '.@I | min_by(.quota) | {prova: .prova, euros: .quota}', {"prova": "50 papallona", "euros": 12})
ex("Quina és la propera competició i quan és?", "competicio:s,data:d", "I", '[.@I[] | select(.data >= "2027-01-13")] | min_by(.data) | {competicio: .competicio, data: .data}', {"competicio": "Copa Catalana", "data": "2027-01-17"})
ex("Quina va ser l'última competició que vam fer?", "competicio:s,data:d", "I", '[.@I[] | select(.data <= "2027-01-13")] | max_by(.data) | {competicio: .competicio, data: .data}', {"competicio": "Trofeu de Nadal", "data": "2026-12-20"})
ex("Quina és la competició que queda més lluny?", "competicio:s,data:d", "I", '.@I | max_by(.data) | {competicio: .competicio, data: .data}', {"competicio": "Campionat Comarcal", "data": "2027-02-07"})
ex("Quantes inscripcions tenim aquesta setmana?", "total:i", "I", CNT("total", "I", R("data", W)), {"total": 3})
ex("Quants diners es mouen aquesta setmana?", "euros:i", "I", SUM("euros", "I", R("data", W), "quota"), {"euros": 75})
ex("Quant puja el que es competeix la setmana que ve?", "euros:i", "I", SUM("euros", "I", R("data", N), "quota"), {"euros": 62})
ex("Quantes inscripcions hi ha la setmana que ve?", "total:i", "I", CNT("total", "I", R("data", N)), {"total": 2})
ex("Quantes inscripcions teníem el mes passat?", "total:i", "I", CNT("total", "I", R("data", PM)), {"total": 3})
ex("Quant van costar les del mes passat?", "euros:i", "I", SUM("euros", "I", R("data", PM), "quota"), {"euros": 42})
ex("De quant són les inscripcions d'aquest mes?", "euros:i", "I", SUM("euros", "I", R("data", M), "quota"), {"euros": 137})
ex("Quants diners falten per pagar d'aquest mes?", "euros:i", "I", SUM("euros", "I", "%s and (.pagada | not)" % R("data", M), "quota"), {"euros": 82})
ex("Quin dia és el campionat comarcal?", "dia:d", "I", LKP("dia", "I", ct("competicio", "comarcal"), "data"), {"dia": "2027-02-07"})
ex("A quina prova va la Júlia a Girona?", "prova:s", "I", LKP("prova", "I", "%s and %s" % (ct("nadador", "júlia"), ct("competicio", "girona")), "prova"), {"prova": "100 esquena"})
ex("Quant val la inscripció d'en Biel a la Copa?", "euros:i", "I", LKP("euros", "I", "%s and %s" % (ct("nadador", "biel"), ct("competicio", "copa")), "quota"), {"euros": 25})
ex("Qui no ha pagat la Copa Catalana?", "nedadors:a", "I", LST("nedadors", "I", "%s and (.pagada | not)" % ct("competicio", "copa"), "nadador"), {"nedadors": ["Marc Puig", "Biel Camps"]})
ex("Qui ha pagat ja l'Open?", "nedadors:a", "I", LST("nedadors", "I", "%s and .pagada" % ct("competicio", "open"), "nadador"), {"nedadors": ["Júlia Prat"]})
ex("Quantes competicions diferents tenim?", "total:i", "I", '{total: ([.@I[] | .competicio] | unique | length)}', {"total": 4})
ex("Quina marca va fer la Laia als 100 lliures?", "segons:n", "", None)
ex("Quant deu la Laia entre inscripcions i quotes del club?", "euros:i", "IQ",
   '{euros: (([.@I[] | select(%s and (.pagada | not)) | .quota] + [.@Q[] | select(%s and (.pagada | not)) | .euros] | add) // 0)}' % (ct("nadador", "laia"), ct("soci", "laia")), {"euros": 43})
ex("Qui ha guanyat el Trofeu de Nadal?", "guanyador:s", "", None)

# ---------------- R reserves_carrers
ex("Quantes reserves hi ha aquesta setmana?", "total:i", "R", CNT("total", "R", R("data", W)), {"total": 4})
ex("Quant de temps tindrem els carrers ocupats aquesta setmana?", "minuts:i", "R", SUM("minuts", "R", R("data", W), "minuts"), {"minuts": 255})
ex("Quants minuts hi ha reservats la setmana que ve?", "minuts:i", "R", SUM("minuts", "R", R("data", N), "minuts"), {"minuts": 120})
ex("Quantes reserves falten per confirmar?", "total:i", "R", CNT("total", "R", "(.confirmada | not)"), {"total": 4})
ex("Quant de temps hi ha en reserves sense confirmar?", "minuts:i", "R", SUM("minuts", "R", "(.confirmada | not)", "minuts"), {"minuts": 390})
ex("Quantes reserves no són del Club Veterans?", "total:i", "R", CNT("total", "R", ne("qui_reserva", "club veterans")), {"total": 7})
ex("Quantes reserves té el Club Veterans?", "total:i", "R", CNT("total", "R", nm("qui_reserva", "club veterans")), {"total": 3})
ex("Quanta estona de carrer ha demanat el Club Veterans en total?", "minuts:i", "R", SUM("minuts", "R", nm("qui_reserva", "club veterans"), "minuts"), {"minuts": 240})
ex("Quant dura la reserva més llarga?", "minuts:i", "R", '{minuts: (.@R | max_by(.minuts) | .minuts)}', {"minuts": 120})
ex("Qui fa la reserva més curta i quant dura?", "qui:s,minuts:i", "R", '.@R | min_by(.minuts) | {qui: .qui_reserva, minuts: .minuts}', {"qui": "Sílvia Roca", "minuts": 45})
ex("Quina és la propera reserva i a quina hora?", "data:d,hora:s", "R", '[.@R[] | select(.data >= "2027-01-13")] | min_by(.data) | {data: .data, hora: .hora}', {"data": "2027-01-14", "hora": "07:00"})
ex("Qui va fer l'última reserva?", "qui:s,data:d", "R", '[.@R[] | select(.data <= "2027-01-13")] | max_by(.data) | {qui: .qui_reserva, data: .data}', {"qui": "Club Veterans", "data": "2027-01-12"})
ex("Quin és el carrer més alt que s'ha reservat i qui el té?", "carrer:i,qui:s", "R", '.@R | max_by(.carrer) | {carrer: .carrer, qui: .qui_reserva}', {"carrer": 6, "qui": "Escola Sant Jordi"})
ex("Qui ha reservat el carrer 2?", "qui:a", "R", LST("qui", "R", ".carrer == 2", "qui_reserva"), {"qui": ["Club Veterans", "Sílvia Roca"]})
ex("A quina hora és la reserva del dia 12?", "hora:s", "R", LKP("hora", "R", '.data == "2027-01-12"', "hora"), {"hora": "20:00"})
ex("Quantes reserves hi va haver la setmana passada?", "total:i", "R", CNT("total", "R", R("data", L)), {"total": 2})
ex("Quants minuts vam reservar els últims 7 dies?", "minuts:i", "R", SUM("minuts", "R", R("data", L7), "minuts"), {"minuts": 180})
ex("Quantes reserves vam tenir el mes passat?", "total:i", "R", CNT("total", "R", R("data", PM)), {"total": 2})
ex("Quanta estona de piscina vam tenir reservada el mes passat?", "minuts:i", "R", SUM("minuts", "R", R("data", PM), "minuts"), {"minuts": 150})
ex("Quantes reserves hi ha aquest mes?", "total:i", "R", CNT("total", "R", R("data", M)), {"total": 7})
ex("Quant de temps hi ha reservat aquest mes?", "minuts:i", "R", SUM("minuts", "R", R("data", M), "minuts"), {"minuts": 555})
ex("Qui té reservat dissabte?", "qui:a", "R", LST("qui", "R", '.data == "2027-01-16"', "qui_reserva"), {"qui": ["Escola Sant Jordi", "Família Roca"]})
ex("Quantes reserves de la Família Roca no estan confirmades?", "total:i", "R", CNT("total", "R", "%s and (.confirmada | not)" % ct("qui_reserva", "família")), {"total": 1})
ex("Té confirmada la reserva el Jordi del 30 de desembre?", "confirmada:b", "R", LKP("confirmada", "R", "%s and .data == \"2026-12-30\"" % nm("qui_reserva", "jordi pons"), "confirmada"), {"confirmada": True})
ex("Quantes reserves queden confirmades aquesta setmana?", "total:i", "R", CNT("total", "R", "%s and .confirmada" % R("data", W)), {"total": 3})
ex("Quantes reserves d'aquesta setmana no estan confirmades?", "total:i", "R", CNT("total", "R", "%s and (.confirmada | not)" % R("data", W)), {"total": 1})
ex("Quanta gent ve demà a la sessió i quin carrer hi ha reservat?", "persones:i,carrer:i", "SR",
   '{persones: (([.@S[] | select(.dia == "2027-01-14") | .assistents] | add) // 0), carrer: (first(.@R[] | select(.data == "2027-01-14")) | .carrer)}', {"persones": 17, "carrer": 2})
ex("Quant costa reservar un carrer?", "preu:n", "", None)
ex("Quin carrer té la Sílvia?", "carrer:i", "R", LKP("carrer", "R", ct("qui_reserva", "sílvia"), "carrer"), {"carrer": 2})

# ---------------- P prestecs_material
ex("Quantes peces tenim fora ara mateix?", "unitats:i", "P", SUM("unitats", "P", "(.tornat | not)", "unitats"), {"unitats": 54})
ex("Quants préstecs estan pendents de tornar?", "total:i", "P", CNT("total", "P", "(.tornat | not)"), {"total": 6})
ex("Quanta fiança tenim en joc?", "euros:i", "P", SUM("euros", "P", "(.tornat | not)", "fianca"), {"euros": 155})
ex("Quant puja tota la fiança que hem cobrat?", "euros:i", "P", '{euros: (([.@P[] | .fianca] | add) // 0)}', {"euros": 228})
ex("Quantes unitats té la família Roca sense tornar?", "unitats:i", "P", SUM("unitats", "P", "%s and (.tornat | not)" % nm("qui_ho_te", "família roca"), "unitats"), {"unitats": 30})
ex("Què ens ha de tornar encara l'escola?", "materials:a", "P", LST("materials", "P", "%s and (.tornat | not)" % ct("qui_ho_te", "escola"), "material"), {"materials": ["Aletes"]})
ex("Qui té els cronòmetres?", "qui:s", "P", LKP("qui", "P", ct("material", "cronòmetres"), "qui_ho_te"), {"qui": "Sílvia Roca"})
ex("Quants cronòmetres hem deixat?", "unitats:i", "P", LKP("unitats", "P", ct("material", "cronòmetres"), "unitats"), {"unitats": 3})
ex("Quin préstec sense tornar és el més antic i qui el té?", "material:s,qui:s", "P", '[.@P[] | select(.tornat | not)] | min_by(.data_prestec) | {material: .material, qui: .qui_ho_te}', {"material": "Boies", "qui": "Família Roca"})
ex("Quin va ser l'últim préstec que vam fer i a qui?", "material:s,qui:s", "P", '[.@P[] | select(.data_prestec <= "2027-01-13")] | max_by(.data_prestec) | {material: .material, qui: .qui_ho_te}', {"material": "Gorres", "qui": "Família Roca"})
ex("Quin material ens va costar més fiança i quant?", "material:s,euros:i", "P", '.@P | max_by(.fianca) | {material: .material, euros: .fianca}', {"material": "Cronòmetres", "euros": 45})
ex("De quin material tenim més quantitat i quanta?", "material:s,quantitat:i", "P", '.@P | max_by(.unitats) | {material: .material, quantitat: .unitats}', {"material": "Gorres", "quantitat": 20})
ex("Què ha sortit aquesta setmana?", "materials:a", "P", LST("materials", "P", R("data_prestec", W), "material"), {"materials": ["Cronòmetres", "Taulers de natació", "Gorres"]})
ex("Quants préstecs hem fet aquesta setmana?", "total:i", "P", CNT("total", "P", R("data_prestec", W)), {"total": 3})
ex("Quantes unitats han sortit aquesta setmana?", "unitats:i", "P", SUM("unitats", "P", R("data_prestec", W), "unitats"), {"unitats": 28})
ex("Quants préstecs vam fer la setmana passada?", "total:i", "P", CNT("total", "P", R("data_prestec", L)), {"total": 3})
ex("Quanta fiança vam cobrar el mes passat?", "euros:i", "P", SUM("euros", "P", R("data_prestec", PM), "fianca"), {"euros": 75})
ex("Quants préstecs vam fer el mes passat?", "total:i", "P", CNT("total", "P", R("data_prestec", PM)), {"total": 3})
ex("Quantes unitats hem deixat aquest mes?", "unitats:i", "P", SUM("unitats", "P", R("data_prestec", M), "unitats"), {"unitats": 50})
ex("Quants préstecs hem fet els últims 7 dies?", "total:i", "P", CNT("total", "P", R("data_prestec", L7)), {"total": 4})
ex("Quants préstecs ja han tornat?", "total:i", "P", CNT("total", "P", ".tornat"), {"total": 3})
ex("Qui ja ens ha tornat el material?", "qui:a", "P", '{qui: ([.@P[] | select(.tornat) | .qui_ho_te] | unique)}', {"qui": ["Club Veterans", "Escola Sant Jordi"]})
ex("Quants préstecs no són del Club Veterans?", "total:i", "P", CNT("total", "P", ne("qui_ho_te", "club veterans")), {"total": 7})
ex("Quantes unitats de taulers hem deixat en total?", "unitats:i", "P", SUM("unitats", "P", ct("material", "tauler"), "unitats"), {"unitats": 11})
ex("Quanta fiança tenim dels taulers que encara no han tornat?", "euros:i", "P", SUM("euros", "P", "%s and (.tornat | not)" % ct("material", "tauler"), "fianca"), {"euros": 25})
ex("Quina fiança va deixar en Jordi?", "euros:i", "P", LKP("euros", "P", nm("qui_ho_te", "jordi pons"), "fianca"), {"euros": 15})
ex("Hi ha alguna cosa pendent de la Núria?", "pendent:b", "P", '{pendent: any(.@P[]; %s and (.tornat | not))}' % ct("qui_ho_te", "núria"), {"pendent": True})
ex("Quantes boies tenim fora?", "unitats:i", "P", SUM("unitats", "P", "%s and (.tornat | not)" % ct("material", "boies"), "unitats"), {"unitats": 10})
ex("Quants anys d'experiència té en Jordi i quanta fiança ha deixat?", "anys:i,euros:i", "EP",
   '{anys: (first(.@E[] | select(%s)) | .anys_experiencia), euros: (first(.@P[] | select(%s)) | .fianca)}' % (ct("nom", "jordi"), nm("qui_ho_te", "jordi pons")), {"anys": 20, "euros": 15})
ex("On guardem les boies?", "lloc:s", "", None)

# ---------------- Q quotes_club
ex("Quants diners entraran quan paguin els que falten?", "euros:i", "Q", SUM("euros", "Q", "(.pagada | not)", "euros"), {"euros": 537})
ex("Quant puja tot plegat?", "euros:i", "Q", '{euros: (([.@Q[] | .euros] | add) // 0)}', {"euros": 757})
ex("Quant hem cobrat ja?", "euros:i", "Q", SUM("euros", "Q", ".pagada", "euros"), {"euros": 220})
ex("Quants rebuts falten per pagar?", "total:i", "Q", CNT("total", "Q", "(.pagada | not)"), {"total": 7})
ex("Quants rebuts estan pagats?", "total:i", "Q", CNT("total", "Q", ".pagada"), {"total": 3})
ex("Qui no ha pagat?", "socis:a", "Q", '{socis: ([.@Q[] | select(.pagada | not) | .soci] | unique)}', {"socis": ["Aleix Ribes", "Biel Camps", "Clàudia Vila", "Família Roca", "Laia Serra", "Marc Puig"]})
ex("Quant deu la Laia?", "euros:i", "Q", SUM("euros", "Q", "%s and (.pagada | not)" % ct("soci", "laia"), "euros"), {"euros": 25})
ex("Quant deu en Marc en total?", "euros:i", "Q", SUM("euros", "Q", "%s and (.pagada | not)" % ct("soci", "marc"), "euros"), {"euros": 112})
ex("Quant ha pagat en Biel?", "euros:i", "Q", SUM("euros", "Q", "%s and .pagada" % ct("soci", "biel"), "euros"), {"euros": 90})
ex("Quin és el rebut més car i de qui?", "soci:s,euros:i", "Q", '.@Q | max_by(.euros) | {soci: .soci, euros: .euros}', {"soci": "Família Roca", "euros": 150})
ex("Quin rebut és el més barat i de qui és?", "concepte:s,soci:s", "Q", '.@Q | min_by(.euros) | {concepte: .concepte, soci: .soci}', {"concepte": "Samarreta del club", "soci": "Marc Puig"})
ex("Quin rebut és el següent que ven i a qui?", "soci:s,venciment:d", "Q", '[.@Q[] | select(.venciment >= "2027-01-13")] | min_by(.venciment) | {soci: .soci, venciment: .venciment}', {"soci": "Laia Serra", "venciment": "2027-01-14"})
ex("Quin va ser l'últim rebut que va vèncer?", "soci:s,venciment:d", "Q", '[.@Q[] | select(.venciment <= "2027-01-13")] | max_by(.venciment) | {soci: .soci, venciment: .venciment}', {"soci": "Família Roca", "venciment": "2027-01-10"})
ex("Quin rebut té el venciment més llunyà?", "concepte:s,venciment:d", "Q", '.@Q | max_by(.venciment) | {concepte: .concepte, venciment: .venciment}', {"concepte": "Colònia d'hivern", "venciment": "2027-02-05"})
ex("Quants rebuts haurien d'estar pagats i no ho estan?", "total:i", "Q", CNT("total", "Q", '.venciment < "2027-01-13" and (.pagada | not)'), {"total": 3})
ex("Quant ens deuen dels rebuts que ja han vençut?", "euros:i", "Q", SUM("euros", "Q", '.venciment < "2027-01-13" and (.pagada | not)', "euros"), {"euros": 280})
ex("Quant ven aquesta setmana?", "euros:i", "Q", SUM("euros", "Q", R("venciment", W), "euros"), {"euros": 25})
ex("Quants rebuts vencen la setmana que ve?", "total:i", "Q", CNT("total", "Q", R("venciment", N)), {"total": 2})
ex("Quant hem de cobrar la setmana que ve?", "euros:i", "Q", SUM("euros", "Q", R("venciment", N), "euros"), {"euros": 112})
ex("Quants rebuts van vèncer el mes passat?", "total:i", "Q", CNT("total", "Q", R("venciment", PM)), {"total": 4})
ex("De quant eren els rebuts del mes passat?", "euros:i", "Q", SUM("euros", "Q", R("venciment", PM), "euros"), {"euros": 310})
ex("Quants rebuts vencen aquest mes?", "total:i", "Q", CNT("total", "Q", R("venciment", M)), {"total": 5})
ex("Quant ens deuen dels rebuts d'aquest mes?", "euros:i", "Q", SUM("euros", "Q", "%s and (.pagada | not)" % R("venciment", M), "euros"), {"euros": 327})
ex("Quants rebuts no són de quota trimestral?", "total:i", "Q", CNT("total", "Q", "(.concepte | ascii_downcase | contains(\"trimestral\") | not)"), {"total": 6})
ex("Quant val el que hem de cobrar de matrícules?", "euros:i", "Q", SUM("euros", "Q", ct("concepte", "matrícula"), "euros"), {"euros": 80})
ex("Quantes samarretes s'han demanat?", "total:i", "Q", CNT("total", "Q", ct("concepte", "samarreta")), {"total": 2})
ex("Qui paga la colònia?", "soci:s", "Q", LKP("soci", "Q", ct("concepte", "colònia"), "soci"), {"soci": "Biel Camps"})
ex("Ha pagat la Júlia?", "pagat:b", "Q", LKP("pagat", "Q", ct("soci", "júlia"), "pagada"), {"pagat": True})
ex("Quants rebuts pendents té la Família Roca i quantes reserves de carrer?", "rebuts:i,reserves:i", "QR",
   '{rebuts: ([.@Q[] | select(%s and (.pagada | not))] | length), reserves: ([.@R[] | select(%s)] | length)}' % (ct("soci", "família roca"), ct("qui_reserva", "família roca")), {"rebuts": 1, "reserves": 2})
ex("Quin és l'IBAN del club?", "iban:s", "", None)

ex("Quants rebuts tenim de la Laia i quant val el més car?", "total:i,euros:i", "Q", '{total: ([.@Q[] | select(%s)] | length), euros: ([.@Q[] | select(%s)] | max_by(.euros) | .euros)}' % (ct("soci", "laia"), ct("soci", "laia")), {"total": 2, "euros": 90})
# ---------------- output + verify
out = {"date": DATE, "tools": [
    {"name": "Sessions de natació", "queries": [{"name": NAMES["S"], "description": "Torna les sessions d'entrenament de natació: dia, grup, hora d'inici, minuts de durada, piscina, entrenador i nombre d'assistents.", "records": data["S"]}]},
    {"name": "Entrenadors", "queries": [{"name": NAMES["E"], "description": "Torna els entrenadors del club: nom, anys d'experiència, especialitat, euros que cobren per hora, si treballen a temps complet i la data de la propera revisió mèdica.", "records": data["E"]}]},
    {"name": "Competicions", "queries": [{"name": NAMES["I"], "description": "Torna les inscripcions dels nedadors a competicions: nadador, prova, competició, data, quota en euros i si ja està pagada.", "records": data["I"]}]},
    {"name": "Carrers de piscina", "queries": [{"name": NAMES["R"], "description": "Torna les reserves de carrers: data, hora, número de carrer, minuts, qui la fa i si està confirmada.", "records": data["R"]}]},
    {"name": "Material en préstec", "queries": [{"name": NAMES["P"], "description": "Torna el material deixat en préstec: material, unitats, qui el té, data del préstec, si ja s'ha tornat i la fiança en euros.", "records": data["P"]}]},
    {"name": "Quotes del club", "queries": [{"name": NAMES["Q"], "description": "Torna els rebuts del club: soci, concepte, euros, data de venciment i si està pagat.", "records": data["Q"]}]},
], "examples": []}

R2N = {v: k for k, v in NAMES.items()}
kept = 0; dropped = 0
for e, exp in zip(examples, expects):
    if e["filter"] is None:
        out["examples"].append(e); kept += 1; continue
    inp = {n: data[R2N[n]] for n in e["queries"]}
    r = subprocess.run(["jq", "-c", e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    if ok:
        try:
            res = json.loads(r.stdout)
        except Exception:
            ok = False
    if ok:
        ok = isinstance(res, dict) and set(res) == set(e["schema"]["properties"]) and all(v is not None for v in res.values())
    if ok and exp is not None and res != exp:
        ok = False
    if not ok:
        dropped += 1
        print("FAIL", e["question"], r.stdout.strip(), r.stderr.strip()[:200], "expected", exp, file=sys.stderr)
        continue
    out["examples"].append(e); kept += 1
print(len(examples), "total", kept, "kept", dropped, "dropped")
json.dump(out, open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t50.json", "w"), ensure_ascii=False, indent=1)
