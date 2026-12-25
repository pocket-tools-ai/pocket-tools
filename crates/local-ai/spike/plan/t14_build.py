import datetime as dt, json, subprocess, sys

JQ = "/nix/store/6xykgw2bgwf1hc3299142m17xf4qzkys-jq-1.8.2-bin/bin/jq"
D0 = dt.date(2027, 5, 14)
OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t14.json"


def d(n):
    return (D0 + dt.timedelta(days=n)).isoformat()


TOK = {"@T@": d(0), "@Y@": d(-1), "@W0@": d(-4), "@W1@": d(2), "@N0@": d(3), "@N1@": d(9),
       "@L0@": d(-11), "@L1@": d(-5), "@M0@": "2027-05-01", "@M1@": "2027-05-31", "@S7@": d(-6)}


def S(s):
    for k, v in TOK.items():
        s = s.replace(k, v)
    return s


def ex(q, props, queries, flt):
    p, req = {}, []
    for pr in props:
        n, t = pr[0], pr[1]
        o = {"type": "array", "items": {"type": "string"}} if t == "list" else {"type": t}
        if len(pr) > 2:
            o["description"] = pr[2]
        p[n] = o
        req.append(n)
    return {"question": q, "schema": {"type": "object", "properties": p, "required": req},
            "queries": queries, "filter": S(flt) if flt else None}


DATE = ("data", "string", "AAAA-MM-DD")


def lk(q, f, v, expr):
    return 'first(.%s[] | select(.%s | ascii_downcase | contains("%s"))) | %s' % (q, f, v, expr)


# ---------------- data
convidats = [
    ["Marta Puig", 1, "carn", True, 1, d(-30)],
    ["Jordi Ferrer", 1, "carn", True, 0, d(-28)],
    ["Núria Soler", 2, "peix", True, 2, d(-21)],
    ["Pau Vidal", 2, "vegetarià", True, 0, d(-14)],
    ["Laia Roca", 3, "peix", False, 0, d(-12)],
    ["Biel Camps", 3, "carn", True, 1, d(-6)],
    ["Anna Serra", 4, "vegetarià", True, 1, d(-4)],
    ["Marc Pujol", 4, "carn", False, 0, d(-2)],
    ["Carla Mas", 5, "peix", True, 0, d(0)],
    ["Oriol Gil", 5, "carn", True, 3, d(-3)],
    ["Eulàlia Bosch", 1, "vegetarià", True, 0, d(-1)],
    ["Joan Costa", 3, "peix", True, 0, d(-20)],
]
tasques = [
    ["Encarregar el pastís de xocolata", "Mireia Pons", d(-8), True, 32],
    ["Comprar globus i garlandes", "Jaume Riera", d(-1), True, 14],
    ["Reservar el local de la festa", "Mireia Pons", d(-20), True, 60],
    ["Preparar la llista de música", "Pere Llobet", d(2), False, 0],
    ["Comprar begudes i sucs", "Jaume Riera", d(3), False, 25],
    ["Enviar les invitacions", "Carla Nogué", d(-12), True, 0],
    ["Contractar el mag", "Sílvia Torres", d(-15), True, 80],
    ["Comprar bosses de llaminadures", "Pere Llobet", d(4), False, 18],
    ["Netejar el local després de la festa", "Carla Nogué", d(6), False, 0],
    ["Pintar cares i maquillatge", "Sílvia Torres", d(5), False, 12],
]
regals = [
    ["Jersei de llana", "Iaia Rosa", "Mireia Pons", 45, True, d(-18)],
    ["Llibre de cuina", "Mama", "Jaume Riera", 22, True, d(-9)],
    ["Auriculars", "Nil", "Sílvia Torres", 59, False, d(3)],
    ["Puzle de 1000 peces", "Avi Ramon", "Mireia Pons", 18, True, d(-3)],
    ["Caixa de xocolata", "Iaia Rosa", "Pere Llobet", 12, True, d(-1)],
    ["Bicicleta", "Nil", "Jaume Riera", 180, False, d(10)],
    ["Perfum", "Mama", "Sílvia Torres", 70, False, d(5)],
    ["Joc de taula", "Avi Ramon", "Pere Llobet", 35, True, d(0)],
    ["Ulleres de sol", "Berta", "Mireia Pons", 40, False, d(6)],
    ["Entrades de teatre", "Mama", "Pere Llobet", 50, True, d(-25)],
]
amic = [
    ["Berta Vila", "Jaume Riera", True, 10, d(-30)],
    ["Jaume Riera", "Sílvia Torres", True, 10, d(-28)],
    ["Sílvia Torres", "Pere Llobet", False, 0, d(-20)],
    ["Pere Llobet", "Mireia Pons", True, 15, d(-15)],
    ["Mireia Pons", "Nil Garcia", True, 15, d(-10)],
    ["Nil Garcia", "Laura Font", False, 0, d(-6)],
    ["Laura Font", "Quim Bosch", True, 10, d(-3)],
    ["Quim Bosch", "Gemma Ros", True, 15, d(-1)],
    ["Gemma Ros", "Berta Vila", False, 0, d(0)],
]
sopars = [
    [d(-21), "Crema de carbassa", "primer", "Sílvia Torres", 8, ["carbassa", "nata"]],
    [d(-21), "Rostit de vedella", "segon", "Pere Llobet", 28, ["vedella", "vi"]],
    [d(-21), "Crema catalana", "postres", "Mireia Pons", 6, ["ous", "llet"]],
    [d(-7), "Amanida de formatge de cabra", "primer", "Mireia Pons", 12, ["formatge", "fruits secs"]],
    [d(-7), "Lluç al forn", "segon", "Núria Soler", 30, ["peix"]],
    [d(-7), "Pastís de poma", "postres", "Pere Llobet", 9, ["gluten", "ous", "poma"]],
    [d(2), "Canelons", "primer", "Jordi Ferrer", 15, ["gluten", "carn", "llet"]],
    [d(2), "Costelles a la brasa", "segon", "Pere Llobet", 24, ["porc"]],
    [d(2), "Mousse de xocolata", "postres", "Núria Soler", 10, ["xocolata", "ous", "llet"]],
    [d(9), "Escalivada", "primer", "Mireia Pons", 7, ["verdura"]],
    [d(9), "Fideuà", "segon", "Jordi Ferrer", 26, ["peix", "gluten", "marisc"]],
]
reserves = [
    ["Pis de Sitges", "Núria Soler", d(-30), 3, 360, True],
    ["Casa del Far", "Família Sala", d(-20), 7, 980, True],
    ["Cala Joncols", "Tomàs Vidal", d(-9), 4, 480, True],
    ["Pis de Sitges", "Gemma Ros", d(-3), 2, 240, True],
    ["Casa del Far", "Jordi Ferrer", d(0), 5, 700, False],
    ["Cala Joncols", "Marta Puig", d(1), 3, 360, True],
    ["Pis de Sitges", "Eulàlia Bosch", d(4), 4, 480, False],
    ["Cala Joncols", "Pau Vidal", d(10), 7, 840, False],
    ["Casa del Far", "Berta Vila", d(14), 3, 420, False],
    ["Pis de Sitges", "Oriol Gil", d(21), 6, 720, False],
    ["Cala Joncols", "Laia Torra", d(30), 2, 240, False],
]


def recs(fields, rows):
    return [dict(zip(fields, r)) for r in rows]


Q = {
    "convidats": recs(["nom", "taula", "menu", "confirmat", "acompanyants", "data_resposta"], convidats),
    "tasques_festa": recs(["tasca", "qui_ho_porta", "data_limit", "fet", "euros"], tasques),
    "regals": recs(["regal", "per_a", "qui_el_compra", "euros", "comprat", "data_compra"], regals),
    "amic_invisible": recs(["participant", "regala_a", "ha_pagat", "euros", "data_inscripcio"], amic),
    "menu_sopars": recs(["data", "plat", "tipus", "qui_el_cuina", "euros", "conte"], sopars),
    "reserves": recs(["apartament", "hoste", "entrada", "nits", "euros", "pagat"], reserves),
}
DESC = {
    "convidats": "Llista dels convidats al casament amb el seu nom, la taula, el menú triat, si han confirmat, quants acompanyants porten i el dia que van respondre.",
    "tasques_festa": "Tasques de la festa d'aniversari amb la descripció, qui se n'encarrega, la data límit, si ja està feta i quants euros costa.",
    "regals": "Llista de regals amb el nom del regal, per a qui és, qui el compra, el preu en euros, si ja està comprat i el dia de la compra.",
    "amic_invisible": "Participants de l'amic invisible amb el seu nom, a qui regalen, si han pagat, els euros que han posat i el dia que es van apuntar.",
    "menu_sopars": "Plats dels sopars amb el dia del sopar, el nom del plat, si és primer, segon o postres, qui el cuina, el cost en euros i els ingredients o al·lèrgens.",
    "reserves": "Reserves dels apartaments de vacances amb l'apartament, l'hoste, el dia d'entrada, les nits, el preu en euros i si ja està pagada.",
}
TOOLS = [
    ("Casament", ["convidats"]), ("Festa d'aniversari", ["tasques_festa"]), ("Llista de regals", ["regals"]),
    ("Amic invisible", ["amic_invisible"]), ("Menú del sopar", ["menu_sopars"]), ("Lloguers de vacances", ["reserves"]),
]

E = []
# ---------------- casament
C = ".convidats"
E += [
    ex("A quina taula seu la Núria?", [("taula", "integer")], ["convidats"], lk("convidats", "nom", "núria", "{taula: .taula}")),
    ex("Què menja en Pau?", [("menu", "string")], ["convidats"], lk("convidats", "nom", "pau", "{menu: .menu}")),
    ex("La Laia al final ve o no?", [("ve", "boolean")], ["convidats"], lk("convidats", "nom", "laia", "{ve: .confirmat}")),
    ex("Quanta gent porta l'Oriol?", [("acompanyants", "integer")], ["convidats"], lk("convidats", "nom", "oriol", "{acompanyants: .acompanyants}")),
    ex("Quan va contestar en Biel?", [DATE], ["convidats"], lk("convidats", "nom", "biel", "{data: .data_resposta}")),
    ex("L'Eulàlia ha demanat menú vegetarià?", [("vegetaria", "boolean")], ["convidats"], lk("convidats", "nom", "eulàlia", '{vegetaria: ((.menu | ascii_downcase) == "vegetarià")}')),
    ex("Quin menú ha triat la Carla?", [("menu", "string")], ["convidats"], lk("convidats", "nom", "carla", "{menu: .menu}")),
    ex("Quanta gent hem convidat?", [("total", "integer")], ["convidats"], "{total: (.convidats | length)}"),
    ex("Quants han dit que sí?", [("total", "integer")], ["convidats"], "{total: ([.convidats[] | select(.confirmat)] | length)}"),
    ex("Dels que vénen, quants volen peix?", [("total", "integer")], ["convidats"], '{total: ([.convidats[] | select(.confirmat and (.menu | ascii_downcase) == "peix")] | length)}'),
    ex("Quanta gent ha dit que no?", [("total", "integer")], ["convidats"], "{total: ([.convidats[] | select(.confirmat | not)] | length)}"),
    ex("Quants som en total, comptant els acompanyants?", [("persones", "integer")], ["convidats"], "{persones: ([.convidats[] | select(.confirmat) | 1 + .acompanyants] | add)}"),
    ex("Quants acompanyants porta de mitjana cada persona que ve?", [("mitjana", "number")], ["convidats"], "{mitjana: ([.convidats[] | select(.confirmat) | .acompanyants] | add / length)}"),
    ex("Quants acompanyants hi ha a la taula 4?", [("acompanyants", "integer")], ["convidats"], "{acompanyants: (([.convidats[] | select(.confirmat and .taula == 4) | .acompanyants] | add) // 0)}"),
    ex("Quants acompanyants sumen els que han triat carn?", [("acompanyants", "integer")], ["convidats"], '{acompanyants: (([.convidats[] | select(.confirmat and (.menu | ascii_downcase) == "carn") | .acompanyants] | add) // 0)}'),
    ex("Qui no vindrà?", [("noms", "list")], ["convidats"], "{noms: [.convidats[] | select(.confirmat | not) | .nom]}"),
    ex("Qui seu a la taula 1?", [("noms", "list")], ["convidats"], "{noms: [.convidats[] | select(.taula == 1) | .nom]}"),
    ex("Digues-me els vegetarians", [("noms", "list")], ["convidats"], '{noms: [.convidats[] | select((.menu | ascii_downcase) == "vegetarià") | .nom]}'),
    ex("Qui ve amb algú més?", [("noms", "list")], ["convidats"], "{noms: [.convidats[] | select(.confirmat and .acompanyants > 0) | .nom]}"),
    ex("Qui porta més gent?", [("nom", "string"), ("acompanyants", "integer")], ["convidats"], ".convidats | max_by(.acompanyants) | {nom: .nom, acompanyants: .acompanyants}"),
    ex("Qui ha contestat l'últim?", [("nom", "string")], ["convidats"], ".convidats | max_by(.data_resposta) | {nom: .nom}"),
    ex("Qui va ser el primer a contestar?", [("nom", "string")], ["convidats"], ".convidats | min_by(.data_resposta) | {nom: .nom}"),
    ex("Qui ha respost avui?", [("noms", "list")], ["convidats"], '{noms: [.convidats[] | select(.data_resposta == "@T@") | .nom]}'),
    ex("Qui va dir alguna cosa ahir?", [("noms", "list")], ["convidats"], '{noms: [.convidats[] | select(.data_resposta == "@Y@") | .nom]}'),
    ex("Quanta gent ha contestat aquesta setmana?", [("total", "integer")], ["convidats"], '{total: ([.convidats[] | select(.data_resposta >= "@W0@" and .data_resposta <= "@W1@")] | length)}'),
    ex("Qui ha respost aquests últims 7 dies?", [("noms", "list")], ["convidats"], '{noms: [.convidats[] | select(.data_resposta >= "@S7@" and .data_resposta <= "@T@") | .nom]}'),
    ex("Quants han confirmat i quants no?", [("confirmats", "integer"), ("no_venen", "integer")], ["convidats"], "{confirmats: ([.convidats[] | select(.confirmat)] | length), no_venen: ([.convidats[] | select(.confirmat | not)] | length)}"),
    ex("Quantes taules hi ha i quanta gent hem convidat?", [("taules", "integer"), ("convidats", "integer")], ["convidats"], "{taules: ([.convidats[] | .taula] | unique | length), convidats: (.convidats | length)}"),
    ex("Què menja en Jordi al casament i quant paga pel lloguer?", [("menu", "string"), ("euros", "number")], ["convidats", "reserves"],
       '{menu: (first(.convidats[] | select(.nom | ascii_downcase | contains("jordi"))) | .menu), euros: (first(.reserves[] | select(.hoste | ascii_downcase | contains("jordi"))) | .euros)}'),
    ex("Quina és l'adreça de l'església?", [("adreca", "string")], [], None),
]
# ---------------- festa
T = ".tasques_festa"
E += [
    ex("Quant val el mag?", [("euros", "number")], ["tasques_festa"], lk("tasques_festa", "tasca", "el mag", "{euros: .euros}")),
    ex("Qui s'ocupa del pastís?", [("qui", "string")], ["tasques_festa"], lk("tasques_festa", "tasca", "pastís", "{qui: .qui_ho_porta}")),
    ex("Per quan ha d'estar la llista de música?", [DATE], ["tasques_festa"], lk("tasques_festa", "tasca", "llista", "{data: .data_limit}")),
    ex("Ja han sortit les invitacions?", [("enviades", "boolean")], ["tasques_festa"], lk("tasques_festa", "tasca", "invitacions", "{enviades: .fet}")),
    ex("Quant costa reservar el local?", [("euros", "number")], ["tasques_festa"], lk("tasques_festa", "tasca", "reservar", "{euros: .euros}")),
    ex("Qui ha de comprar els globus?", [("qui", "string")], ["tasques_festa"], lk("tasques_festa", "tasca", "globus", "{qui: .qui_ho_porta}")),
    ex("Qui porta les begudes?", [("qui", "string")], ["tasques_festa"], lk("tasques_festa", "tasca", "begudes", "{qui: .qui_ho_porta}")),
    ex("Quantes coses tenim apuntades?", [("total", "integer")], ["tasques_festa"], "{total: (.tasques_festa | length)}"),
    ex("Quantes tasques falten per fer?", [("total", "integer")], ["tasques_festa"], "{total: ([.tasques_festa[] | select(.fet | not)] | length)}"),
    ex("Quantes coses ha d'enllestir en Jaume?", [("total", "integer")], ["tasques_festa"], '{total: ([.tasques_festa[] | select(.qui_ho_porta | ascii_downcase | contains("jaume"))] | length)}'),
    ex("Quantes tasques costen algun euro?", [("total", "integer")], ["tasques_festa"], "{total: ([.tasques_festa[] | select(.euros > 0)] | length)}"),
    ex("Quants diners hem gastat ja?", [("euros", "number")], ["tasques_festa"], "{euros: (([.tasques_festa[] | select(.fet) | .euros] | add) // 0)}"),
    ex("Quant queda per gastar?", [("euros", "number")], ["tasques_festa"], "{euros: (([.tasques_festa[] | select(.fet | not) | .euros] | add) // 0)}"),
    ex("Quant ha posat la Mireia?", [("euros", "number")], ["tasques_festa"], '{euros: (([.tasques_festa[] | select(.qui_ho_porta | ascii_downcase | contains("mireia")) | .euros] | add) // 0)}'),
    ex("Quant costa de mitjana una tasca que no és gratis?", [("mitjana", "number")], ["tasques_festa"], "{mitjana: ([.tasques_festa[] | select(.euros > 0) | .euros] | add / length)}"),
    ex("Què falta per fer?", [("tasques", "list")], ["tasques_festa"], "{tasques: [.tasques_festa[] | select(.fet | not) | .tasca]}"),
    ex("Quines tasques té la Carla?", [("tasques", "list")], ["tasques_festa"], '{tasques: [.tasques_festa[] | select(.qui_ho_porta | ascii_downcase | contains("carla")) | .tasca]}'),
    ex("Quines coses passen dels 20 euros?", [("tasques", "list")], ["tasques_festa"], "{tasques: [.tasques_festa[] | select(.euros > 20) | .tasca]}"),
    ex("Qui té alguna cosa pendent?", [("noms", "list")], ["tasques_festa"], "{noms: ([.tasques_festa[] | select(.fet | not) | .qui_ho_porta] | unique)}"),
    ex("Quina és la cosa més cara?", [("tasca", "string"), ("euros", "number")], ["tasques_festa"], ".tasques_festa | max_by(.euros) | {tasca: .tasca, euros: .euros}"),
    ex("Quina és la propera tasca amb data límit?", [("tasca", "string"), DATE], ["tasques_festa"], '[.tasques_festa[] | select(.data_limit >= "@T@")] | min_by(.data_limit) | {tasca: .tasca, data: .data_limit}'),
    ex("Quina va ser l'última tasca que va caducar?", [("tasca", "string")], ["tasques_festa"], '[.tasques_festa[] | select(.data_limit <= "@T@")] | max_by(.data_limit) | {tasca: .tasca}'),
    ex("Què tocava ahir?", [("tasques", "list")], ["tasques_festa"], '{tasques: [.tasques_festa[] | select(.data_limit == "@Y@") | .tasca]}'),
    ex("Què s'ha de fer aquesta setmana?", [("tasques", "list")], ["tasques_festa"], '{tasques: [.tasques_festa[] | select(.data_limit >= "@W0@" and .data_limit <= "@W1@") | .tasca]}'),
    ex("Què hi ha per la setmana que ve?", [("tasques", "list")], ["tasques_festa"], '{tasques: [.tasques_festa[] | select(.data_limit >= "@N0@" and .data_limit <= "@N1@") | .tasca]}'),
    ex("Quantes tasques vencen aquest mes?", [("total", "integer")], ["tasques_festa"], '{total: ([.tasques_festa[] | select(.data_limit >= "@M0@" and .data_limit <= "@M1@")] | length)}'),
    ex("Quant hem gastat i quant ens queda per gastar?", [("gastat", "number"), ("pendent", "number")], ["tasques_festa"], "{gastat: (([.tasques_festa[] | select(.fet) | .euros] | add) // 0), pendent: (([.tasques_festa[] | select(.fet | not) | .euros] | add) // 0)}"),
    ex("Quantes tasques falten i quina és la propera?", [("pendents", "integer"), ("propera", "string")], ["tasques_festa"],
       '{pendents: ([.tasques_festa[] | select(.fet | not)] | length), propera: ([.tasques_festa[] | select(.data_limit >= "@T@")] | min_by(.data_limit) | .tasca)}'),
    ex("Quant ha pagat la Mireia entre la festa i els regals?", [("euros", "number")], ["tasques_festa", "regals"],
       '{euros: ([(.tasques_festa[] | select(.fet and (.qui_ho_porta | ascii_downcase | contains("mireia"))) | .euros), (.regals[] | select(.comprat and (.qui_el_compra | ascii_downcase | contains("mireia"))) | .euros)] | add // 0)}'),
    ex("Quants nens vindran a la festa?", [("nens", "integer")], [], None),
]
# ---------------- regals
E += [
    ex("Quant val la bicicleta?", [("euros", "number")], ["regals"], lk("regals", "regal", "bicicleta", "{euros: .euros}")),
    ex("Per a qui és el perfum?", [("per_a", "string")], ["regals"], lk("regals", "regal", "perfum", "{per_a: .per_a}")),
    ex("Qui es compra els auriculars?", [("qui", "string")], ["regals"], lk("regals", "regal", "auriculars", "{qui: .qui_el_compra}")),
    ex("El puzle ja està comprat?", [("comprat", "boolean")], ["regals"], lk("regals", "regal", "puzle", "{comprat: .comprat}")),
    ex("Quan es compra el joc de taula?", [DATE], ["regals"], lk("regals", "regal", "joc de taula", "{data: .data_compra}")),
    ex("Què li regalem a la Berta?", [("regal", "string")], ["regals"], lk("regals", "per_a", "berta", "{regal: .regal}")),
    ex("Qui compra les entrades de teatre?", [("qui", "string")], ["regals"], lk("regals", "regal", "entrades", "{qui: .qui_el_compra}")),
    ex("Quants regals tenim apuntats?", [("total", "integer")], ["regals"], "{total: (.regals | length)}"),
    ex("Quants regals falten per comprar?", [("total", "integer")], ["regals"], "{total: ([.regals[] | select(.comprat | not)] | length)}"),
    ex("Quants regals són per a la mama?", [("total", "integer")], ["regals"], '{total: ([.regals[] | select((.per_a | ascii_downcase) == "mama")] | length)}'),
    ex("Quants en porta en Pere?", [("total", "integer")], ["regals"], '{total: ([.regals[] | select(.qui_el_compra | ascii_downcase | contains("pere"))] | length)}'),
    ex("Quants diners hem gastat en regals?", [("euros", "number")], ["regals"], "{euros: (([.regals[] | select(.comprat) | .euros] | add) // 0)}"),
    ex("Quant falta per gastar?", [("euros", "number")], ["regals"], "{euros: (([.regals[] | select(.comprat | not) | .euros] | add) // 0)}"),
    ex("Quant val de mitjana un regal?", [("mitjana", "number")], ["regals"], "{mitjana: ([.regals[] | .euros] | add / length)}"),
    ex("Quant gastem en regals per a la Iaia?", [("euros", "number")], ["regals"], '{euros: (([.regals[] | select(.per_a | ascii_downcase | contains("iaia")) | .euros] | add) // 0)}'),
    ex("Què falta per comprar?", [("regals", "list")], ["regals"], "{regals: [.regals[] | select(.comprat | not) | .regal]}"),
    ex("Quins regals són per a l'Avi Ramon?", [("regals", "list")], ["regals"], '{regals: [.regals[] | select(.per_a | ascii_downcase | contains("avi ramon")) | .regal]}'),
    ex("Quines coses costen menys de 25 euros?", [("regals", "list")], ["regals"], "{regals: [.regals[] | select(.euros < 25) | .regal]}"),
    ex("De què s'encarrega la Mireia?", [("regals", "list")], ["regals"], '{regals: [.regals[] | select(.qui_el_compra | ascii_downcase | contains("mireia")) | .regal]}'),
    ex("Quin és el regal més car?", [("regal", "string"), ("euros", "number")], ["regals"], ".regals | max_by(.euros) | {regal: .regal, euros: .euros}"),
    ex("I el més barat?", [("regal", "string"), ("euros", "number")], ["regals"], ".regals | min_by(.euros) | {regal: .regal, euros: .euros}"),
    ex("Quin és el proper regal que toca comprar?", [("regal", "string"), DATE], ["regals"], '[.regals[] | select((.comprat | not) and .data_compra >= "@T@")] | min_by(.data_compra) | {regal: .regal, data: .data_compra}'),
    ex("Què es compra avui?", [("regals", "list")], ["regals"], '{regals: [.regals[] | select(.data_compra == "@T@") | .regal]}'),
    ex("Què es va comprar ahir?", [("regals", "list")], ["regals"], '{regals: [.regals[] | select(.data_compra == "@Y@") | .regal]}'),
    ex("Quant gastarem aquesta setmana en regals?", [("euros", "number")], ["regals"], '{euros: (([.regals[] | select(.data_compra >= "@W0@" and .data_compra <= "@W1@") | .euros] | add) // 0)}'),
    ex("Quins regals s'han de comprar la setmana que ve?", [("regals", "list")], ["regals"], '{regals: [.regals[] | select(.data_compra >= "@N0@" and .data_compra <= "@N1@") | .regal]}'),
    ex("Quant hem gastat i quant falta?", [("gastat", "number"), ("pendent", "number")], ["regals"], "{gastat: (([.regals[] | select(.comprat) | .euros] | add) // 0), pendent: (([.regals[] | select(.comprat | not) | .euros] | add) // 0)}"),
    ex("Quin és el regal més car i per a qui és?", [("regal", "string"), ("per_a", "string")], ["regals"], ".regals | max_by(.euros) | {regal: .regal, per_a: .per_a}"),
    ex("Quant val el regal de la Berta i qui li fa l'amic invisible?", [("euros", "number"), ("persona", "string")], ["regals", "amic_invisible"],
       '{euros: (first(.regals[] | select(.per_a | ascii_downcase | contains("berta"))) | .euros), persona: (first(.amic_invisible[] | select(.regala_a | ascii_downcase | contains("berta"))) | .participant)}'),
    ex("En quina botiga hem comprat el perfum?", [("botiga", "string")], [], None),
]
# ---------------- amic invisible
A = "amic_invisible"
E += [
    ex("A qui li toca regalar a la Mireia?", [("persona", "string")], [A], lk(A, "participant", "mireia", "{persona: .regala_a}")),
    ex("Qui ha de regalar a la Sílvia?", [("persona", "string")], [A], lk(A, "regala_a", "sílvia", "{persona: .participant}")),
    ex("En Nil ja ha pagat?", [("pagat", "boolean")], [A], lk(A, "participant", "nil", "{pagat: .ha_pagat}")),
    ex("Quant ha posat la Laura?", [("euros", "number")], [A], lk(A, "participant", "laura", "{euros: .euros}")),
    ex("Quan es va apuntar en Quim?", [DATE], [A], lk(A, "participant", "quim", "{data: .data_inscripcio}")),
    ex("Qui li fa el regal al Jaume?", [("persona", "string")], [A], lk(A, "regala_a", "jaume", "{persona: .participant}")),
    ex("A qui regala en Pere?", [("persona", "string")], [A], lk(A, "participant", "pere", "{persona: .regala_a}")),
    ex("Quanta gent juga a l'amic invisible?", [("total", "integer")], [A], "{total: (.amic_invisible | length)}"),
    ex("Quants encara no han pagat?", [("total", "integer")], [A], "{total: ([.amic_invisible[] | select(.ha_pagat | not)] | length)}"),
    ex("Quanta gent ha posat 15 euros?", [("total", "integer")], [A], "{total: ([.amic_invisible[] | select(.euros == 15)] | length)}"),
    ex("Quants s'han apuntat aquest mes?", [("total", "integer")], [A], '{total: ([.amic_invisible[] | select(.data_inscripcio >= "@M0@" and .data_inscripcio <= "@M1@")] | length)}'),
    ex("Quants diners tenim recollits?", [("euros", "number")], [A], "{euros: (([.amic_invisible[] | .euros] | add) // 0)}"),
    ex("Quant ha posat de mitjana la gent que ja ha pagat?", [("mitjana", "number")], [A], "{mitjana: ([.amic_invisible[] | select(.ha_pagat) | .euros] | add / length)}"),
    ex("Quants diners han posat els que s'han apuntat aquest mes?", [("euros", "number")], [A], '{euros: (([.amic_invisible[] | select(.data_inscripcio >= "@M0@" and .data_inscripcio <= "@M1@") | .euros] | add) // 0)}'),
    ex("Quants diners hi ha dels que es van apuntar abans de maig?", [("euros", "number")], [A], '{euros: (([.amic_invisible[] | select(.data_inscripcio < "@M0@") | .euros] | add) // 0)}'),
    ex("Qui falta per pagar?", [("noms", "list")], [A], "{noms: [.amic_invisible[] | select(.ha_pagat | not) | .participant]}"),
    ex("Qui ha posat més de 10 euros?", [("noms", "list")], [A], "{noms: [.amic_invisible[] | select(.euros > 10) | .participant]}"),
    ex("A qui han de regalar els que no han pagat?", [("noms", "list")], [A], "{noms: [.amic_invisible[] | select(.ha_pagat | not) | .regala_a]}"),
    ex("Qui es va apuntar abans de maig?", [("noms", "list")], [A], '{noms: [.amic_invisible[] | select(.data_inscripcio < "@M0@") | .participant]}'),
    ex("Qui va ser el primer a apuntar-se?", [("persona", "string")], [A], ".amic_invisible | min_by(.data_inscripcio) | {persona: .participant}"),
    ex("Qui és l'últim que s'ha afegit?", [("persona", "string")], [A], '[.amic_invisible[] | select(.data_inscripcio <= "@T@")] | max_by(.data_inscripcio) | {persona: .participant}'),
    ex("Quin és el primer que encara no ha pagat?", [("persona", "string")], [A], "[.amic_invisible[] | select(.ha_pagat | not)] | min_by(.data_inscripcio) | {persona: .participant}"),
    ex("Qui s'ha apuntat avui?", [("noms", "list")], [A], '{noms: [.amic_invisible[] | select(.data_inscripcio == "@T@") | .participant]}'),
    ex("Qui es va apuntar ahir?", [("noms", "list")], [A], '{noms: [.amic_invisible[] | select(.data_inscripcio == "@Y@") | .participant]}'),
    ex("Qui s'ha apuntat aquesta setmana?", [("noms", "list")], [A], '{noms: [.amic_invisible[] | select(.data_inscripcio >= "@W0@" and .data_inscripcio <= "@W1@") | .participant]}'),
    ex("Quants diners han entrat els últims 7 dies?", [("euros", "number")], [A], '{euros: (([.amic_invisible[] | select(.data_inscripcio >= "@S7@" and .data_inscripcio <= "@T@") | .euros] | add) // 0)}'),
    ex("Quants han pagat i quants diners hi ha?", [("han_pagat", "integer"), ("euros", "number")], [A], "{han_pagat: ([.amic_invisible[] | select(.ha_pagat)] | length), euros: (([.amic_invisible[] | .euros] | add) // 0)}"),
    ex("Qui es va apuntar primer i quan?", [("persona", "string"), DATE], [A], ".amic_invisible | min_by(.data_inscripcio) | {persona: .participant, data: .data_inscripcio}"),
    ex("Quin plat cuina la Sílvia i a qui ha de fer el regal?", [("plat", "string"), ("persona", "string")], ["menu_sopars", A],
       '{plat: (first(.menu_sopars[] | select(.qui_el_cuina | ascii_downcase | contains("sílvia"))) | .plat), persona: (first(.amic_invisible[] | select(.participant | ascii_downcase | contains("sílvia"))) | .regala_a)}'),
    ex("Quin dia és l'intercanvi de regals?", [DATE], [], None),
]
# ---------------- sopar
M = "menu_sopars"
E += [
    ex("Qui cuina els canelons?", [("qui", "string")], [M], lk(M, "plat", "canelons", "{qui: .qui_el_cuina}")),
    ex("Quant costen les costelles?", [("euros", "number")], [M], lk(M, "plat", "costelles", "{euros: .euros}")),
    ex("Quin dia farem la fideuà?", [DATE], [M], lk(M, "plat", "fideuà", "{data: .data}")),
    ex("Què porta la mousse?", [("ingredients", "list")], [M], lk(M, "plat", "mousse", "{ingredients: .conte}")),
    ex("L'escalivada és primer o segon?", [("tipus", "string")], [M], lk(M, "plat", "escalivada", "{tipus: .tipus}")),
    ex("Qui fa la crema catalana?", [("qui", "string")], [M], lk(M, "plat", "catalana", "{qui: .qui_el_cuina}")),
    ex("El pastís de poma té gluten?", [("gluten", "boolean")], [M], lk(M, "plat", "pastís", '{gluten: any(.conte[]; ascii_downcase == "gluten")}')),
    ex("Quants plats hi ha al menú?", [("total", "integer")], [M], "{total: (.menu_sopars | length)}"),
    ex("Quants plats cuina en Pere?", [("total", "integer")], [M], '{total: ([.menu_sopars[] | select(.qui_el_cuina | ascii_downcase | contains("pere"))] | length)}'),
    ex("Quants plats porten ous?", [("total", "integer")], [M], '{total: ([.menu_sopars[] | select(any(.conte[]; ascii_downcase == "ous"))] | length)}'),
    ex("Quants sopars tenim organitzats?", [("total", "integer")], [M], "{total: ([.menu_sopars[] | .data] | unique | length)}"),
    ex("Quant hem gastat en total amb tots els sopars?", [("euros", "number")], [M], "{euros: (([.menu_sopars[] | .euros] | add) // 0)}"),
    ex("Quant val tot el que cuina la Núria?", [("euros", "number")], [M], '{euros: (([.menu_sopars[] | select(.qui_el_cuina | ascii_downcase | contains("núria")) | .euros] | add) // 0)}'),
    ex("Quant costen tots els primers junts?", [("euros", "number")], [M], '{euros: (([.menu_sopars[] | select((.tipus | ascii_downcase) == "primer") | .euros] | add) // 0)}'),
    ex("Quant val de mitjana un segon?", [("mitjana", "number")], [M], '{mitjana: ([.menu_sopars[] | select((.tipus | ascii_downcase) == "segon") | .euros] | add / length)}'),
    ex("Quins plats són de postres?", [("plats", "list")], [M], '{plats: [.menu_sopars[] | select((.tipus | ascii_downcase) == "postres") | .plat]}'),
    ex("Què cuina en Jordi?", [("plats", "list")], [M], '{plats: [.menu_sopars[] | select(.qui_el_cuina | ascii_downcase | contains("jordi")) | .plat]}'),
    ex("Quins plats porten peix?", [("plats", "list")], [M], '{plats: [.menu_sopars[] | select(any(.conte[]; ascii_downcase == "peix")) | .plat]}'),
    ex("Quins plats passen dels 20 euros?", [("plats", "list")], [M], "{plats: [.menu_sopars[] | select(.euros > 20) | .plat]}"),
    ex("Quin és el plat més car?", [("plat", "string"), ("euros", "number")], [M], ".menu_sopars | max_by(.euros) | {plat: .plat, euros: .euros}"),
    ex("I el més barat?", [("plat", "string"), ("euros", "number")], [M], ".menu_sopars | min_by(.euros) | {plat: .plat, euros: .euros}"),
    ex("Quan és el proper sopar?", [DATE], [M], '[.menu_sopars[] | select(.data >= "@T@")] | min_by(.data) | {data: .data}'),
    ex("Quant ens gastarem aquesta setmana en el sopar?", [("euros", "number")], [M], '{euros: (([.menu_sopars[] | select(.data >= "@W0@" and .data <= "@W1@") | .euros] | add) // 0)}'),
    ex("Què es va cuinar la setmana passada?", [("plats", "list")], [M], '{plats: [.menu_sopars[] | select(.data >= "@L0@" and .data <= "@L1@") | .plat]}'),
    ex("Què cuinem la setmana que ve?", [("plats", "list")], [M], '{plats: [.menu_sopars[] | select(.data >= "@N0@" and .data <= "@N1@") | .plat]}'),
    ex("Quants plats hi ha aquest mes?", [("total", "integer")], [M], '{total: ([.menu_sopars[] | select(.data >= "@M0@" and .data <= "@M1@")] | length)}'),
    ex("Quants plats hi ha i quant costen en total?", [("plats", "integer"), ("euros", "number")], [M], "{plats: (.menu_sopars | length), euros: (([.menu_sopars[] | .euros] | add) // 0)}"),
    ex("Quin és el plat més car i qui el cuina?", [("plat", "string"), ("qui", "string")], [M], ".menu_sopars | max_by(.euros) | {plat: .plat, qui: .qui_el_cuina}"),
    ex("Quan entra en Jordi a l'apartament i quin primer cuina?", [DATE, ("plat", "string")], ["reserves", M],
       '{data: (first(.reserves[] | select(.hoste | ascii_downcase | contains("jordi"))) | .entrada), plat: (first(.menu_sopars[] | select((.qui_el_cuina | ascii_downcase | contains("jordi")) and (.tipus | ascii_downcase) == "primer")) | .plat)}'),
    ex("Quanta gent ve a sopar diumenge?", [("persones", "integer")], [], None),
]
# ---------------- reserves
R = "reserves"
E += [
    ex("Quantes nits es queda la Gemma?", [("nits", "integer")], [R], lk(R, "hoste", "gemma", "{nits: .nits}")),
    ex("Quant paga en Tomàs?", [("euros", "number")], [R], lk(R, "hoste", "tomàs", "{euros: .euros}")),
    ex("A quin apartament va en Pau?", [("apartament", "string")], [R], lk(R, "hoste", "pau", "{apartament: .apartament}")),
    ex("Quan entra la Berta?", [DATE], [R], lk(R, "hoste", "berta", "{data: .entrada}")),
    ex("En Jordi ja ha pagat?", [("pagat", "boolean")], [R], lk(R, "hoste", "jordi", "{pagat: .pagat}")),
    ex("On s'allotja la família Sala?", [("apartament", "string")], [R], lk(R, "hoste", "sala", "{apartament: .apartament}")),
    ex("Quant val la reserva d'en Oriol?", [("euros", "number")], [R], lk(R, "hoste", "oriol", "{euros: .euros}")),
    ex("Quantes reserves hi ha?", [("total", "integer")], [R], "{total: (.reserves | length)}"),
    ex("Quantes reserves falten per pagar?", [("total", "integer")], [R], "{total: ([.reserves[] | select(.pagat | not)] | length)}"),
    ex("Quantes vegades s'ha llogat el pis de Sitges?", [("total", "integer")], [R], '{total: ([.reserves[] | select(.apartament | ascii_downcase | contains("sitges"))] | length)}'),
    ex("Quantes reserves passen de 5 nits?", [("total", "integer")], [R], "{total: ([.reserves[] | select(.nits > 5)] | length)}"),
    ex("Quants diners hem cobrat?", [("euros", "number")], [R], "{euros: (([.reserves[] | select(.pagat) | .euros] | add) // 0)}"),
    ex("Quant ens falta per cobrar?", [("euros", "number")], [R], "{euros: (([.reserves[] | select(.pagat | not) | .euros] | add) // 0)}"),
    ex("Quantes nits s'ha llogat la Casa del Far en total?", [("nits", "integer")], [R], '{nits: (([.reserves[] | select(.apartament | ascii_downcase | contains("far")) | .nits] | add) // 0)}'),
    ex("Quin és el preu mitjà d'una reserva?", [("mitjana", "number")], [R], "{mitjana: ([.reserves[] | .euros] | add / length)}"),
    ex("Qui no ha pagat?", [("hostes", "list")], [R], "{hostes: [.reserves[] | select(.pagat | not) | .hoste]}"),
    ex("Qui va al Pis de Sitges?", [("hostes", "list")], [R], '{hostes: [.reserves[] | select(.apartament | ascii_downcase | contains("sitges")) | .hoste]}'),
    ex("Quines reserves passen dels 600 euros?", [("hostes", "list")], [R], "{hostes: [.reserves[] | select(.euros > 600) | .hoste]}"),
    ex("Quins apartaments teniu?", [("apartaments", "list")], [R], "{apartaments: ([.reserves[] | .apartament] | unique)}"),
    ex("Qui paga més?", [("hoste", "string"), ("euros", "number")], [R], ".reserves | max_by(.euros) | {hoste: .hoste, euros: .euros}"),
    ex("Qui és el proper a arribar?", [("hoste", "string")], [R], '[.reserves[] | select(.entrada >= "@T@")] | min_by(.entrada) | {hoste: .hoste}'),
    ex("Qui és l'últim a arribar de tots?", [("hoste", "string")], [R], ".reserves | max_by(.entrada) | {hoste: .hoste}"),
    ex("Qui arriba avui?", [("hostes", "list")], [R], '{hostes: [.reserves[] | select(.entrada == "@T@") | .hoste]}'),
    ex("Qui arriba demà?", [("hostes", "list")], [R], '{hostes: [.reserves[] | select(.entrada == "@TOM@") | .hoste]}'),
    ex("Qui va arribar la setmana passada?", [("hostes", "list")], [R], '{hostes: [.reserves[] | select(.entrada >= "@L0@" and .entrada <= "@L1@") | .hoste]}'),
    ex("Quants diners hi ha de reserves que comencen aquest mes?", [("euros", "number")], [R], '{euros: (([.reserves[] | select(.entrada >= "@M0@" and .entrada <= "@M1@") | .euros] | add) // 0)}'),
    ex("Quant s'ha cobrat i quant queda per cobrar?", [("cobrat", "number"), ("pendent", "number")], [R], "{cobrat: (([.reserves[] | select(.pagat) | .euros] | add) // 0), pendent: (([.reserves[] | select(.pagat | not) | .euros] | add) // 0)}"),
    ex("Quantes reserves hi ha i quantes nits sumen?", [("reserves", "integer"), ("nits", "integer")], [R], "{reserves: (.reserves | length), nits: (([.reserves[] | .nits] | add) // 0)}"),
    ex("Quantes nits s'allotja la Núria i a quina taula seu al casament?", [("nits", "integer"), ("taula", "integer")], [R, "convidats"],
       '{nits: (first(.reserves[] | select(.hoste | ascii_downcase | contains("núria"))) | .nits), taula: (first(.convidats[] | select(.nom | ascii_downcase | contains("núria"))) | .taula)}'),
    ex("Quin wifi té la Casa del Far?", [("clau", "string")], [], None),
]
TOK["@TOM@"] = d(1)
for e in E:
    if e["filter"]:
        e["filter"] = S(e["filter"])

# ---------------- verify
ok, bad, results = [], [], []
for e in E:
    if e["filter"] is None:
        ok.append(e)
        results.append((e["question"], "(sense resposta)"))
        continue
    inp = {q: Q[q] for q in e["queries"]}
    r = subprocess.run([JQ, "-c", e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    if r.returncode != 0:
        bad.append((e["question"], r.stderr.strip()))
        continue
    try:
        out = json.loads(r.stdout)
    except Exception:
        bad.append((e["question"], "bad out " + r.stdout))
        continue
    props = set(e["schema"]["properties"])
    if not isinstance(out, dict) or set(out) != props or any(v is None for v in out.values()):
        bad.append((e["question"], "shape " + r.stdout))
        continue
    ok.append(e)
    results.append((e["question"], r.stdout.strip()))

for q, r in results:
    print(q, "=>", r)
print("BAD", bad, file=sys.stderr)

data = {"date": "2027-05-14",
        "tools": [{"name": n, "queries": [{"name": q, "description": DESC[q], "records": Q[q]} for q in qs]} for n, qs in TOOLS],
        "examples": ok}
json.dump(data, open(OUT, "w"), ensure_ascii=False, indent=1)
print("kept", len(ok), "dropped", len(bad))
