import json, subprocess, sys

DATE = "2026-08-19"
TYPES = {"s": "string", "n": "number", "i": "integer", "b": "boolean"}

def schema(props):
    p = {}
    for k, t in props.items():
        if t == "a":
            p[k] = {"type": "array", "items": {"type": "string"}}
        elif t == "d":
            p[k] = {"type": "string", "description": "AAAA-MM-DD"}
        else:
            p[k] = {"type": TYPES[t]}
    return {"type": "object", "properties": p, "required": list(props)}

EX = []
def E(q, props, queries, f):
    EX.append({"question": q, "schema": schema(props), "queries": queries, "filter": f})

def U(q, props):
    EX.append({"question": q, "schema": schema(props), "queries": [], "filter": None})

# ---------------- data ----------------
def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

pesca = rec(["data", "lloc", "amb", "peces", "pes_kg"], [
    ["2026-07-14", "Cambrils", ["Pau", "Jordi"], 12, 3.5],
    ["2026-07-21", "Sant Carles de la Ràpita", ["Jordi"], 7, 2.0],
    ["2026-07-28", "Cambrils", ["Pau", "Marta"], 20, 6.2],
    ["2026-08-04", "L'Ametlla de Mar", ["Pau"], 5, 1.4],
    ["2026-08-11", "Cambrils", ["Jordi", "Marta"], 15, 4.8],
    ["2026-08-16", "Salou", ["Pau", "Jordi", "Marta"], 22, 7.5],
    ["2026-08-19", "Cambrils", ["Marta"], 9, 2.7],
    ["2026-08-22", "L'Ametlla de Mar", ["Pau", "Jordi"], 0, 0],
    ["2026-08-29", "Salou", ["Pau", "Marta"], 0, 0],
    ["2026-09-05", "Cambrils", ["Jordi"], 0, 0],
])
hort = rec(["data", "producte", "quilos", "collit_per", "regalat"], [
    ["2026-07-12", "tomàquets", 6.5, "Montserrat", True],
    ["2026-07-15", "mongetes", 1.9, "Quim", True],
    ["2026-07-19", "carabassons", 4.0, "Quim", True],
    ["2026-07-26", "tomàquets", 8.2, "Montserrat", False],
    ["2026-08-02", "pebrots", 2.4, "Quim", False],
    ["2026-08-09", "albergínies", 3.1, "Montserrat", True],
    ["2026-08-13", "tomàquets", 9.0, "Quim", True],
    ["2026-08-17", "carabassons", 5.5, "Montserrat", False],
    ["2026-08-18", "pebrots", 1.8, "Quim", False],
    ["2026-08-19", "tomàquets", 7.3, "Montserrat", False],
])
ous = rec(["data", "ous", "trencats", "recollit_per"], [
    ["2026-08-04", 9, 0, "Neus"],
    ["2026-08-06", 11, 1, "Arnau"],
    ["2026-08-08", 8, 0, "Neus"],
    ["2026-08-10", 10, 0, "Arnau"],
    ["2026-08-12", 12, 2, "Neus"],
    ["2026-08-14", 9, 0, "Joan"],
    ["2026-08-15", 11, 1, "Arnau"],
    ["2026-08-16", 7, 0, "Joan"],
    ["2026-08-17", 10, 0, "Neus"],
    ["2026-08-18", 13, 1, "Joan"],
    ["2026-08-19", 8, 0, "Arnau"],
])
llenya = rec(["data", "tipus", "steres", "proveidor", "euros", "rebuda"], [
    ["2026-07-12", "alzina", 2, "Fusteria Ribes", 160, True],
    ["2026-07-20", "faig", 1.5, "Josep Vila", 120, True],
    ["2026-07-29", "pi", 2.5, "Fusteria Ribes", 105, True],
    ["2026-08-05", "alzina", 1, "Josep Vila", 85, True],
    ["2026-08-11", "om", 2, "Magatzem Soler", 130, True],
    ["2026-08-17", "faig", 2, "Fusteria Ribes", 150, True],
    ["2026-08-24", "alzina", 3, "Josep Vila", 240, False],
    ["2026-09-02", "pi", 2, "Magatzem Soler", 75, False],
    ["2026-09-10", "faig", 1, "Josep Vila", 80, False],
])
solar = rec(["data", "kwh", "kwh_venuts", "temps"], [
    ["2026-07-28", 28.9, 10.2, "serè"],
    ["2026-08-04", 31.2, 12.5, "serè"],
    ["2026-08-07", 22.4, 8.0, "ennuvolat"],
    ["2026-08-10", 33.0, 14.1, "serè"],
    ["2026-08-12", 12.8, 2.2, "plujós"],
    ["2026-08-14", 29.5, 11.0, "serè"],
    ["2026-08-15", 34.1, 15.3, "serè"],
    ["2026-08-16", 26.7, 9.4, "ennuvolat"],
    ["2026-08-17", 31.8, 13.2, "serè"],
    ["2026-08-18", 18.3, 5.1, "ennuvolat"],
    ["2026-08-19", 30.4, 12.0, "serè"],
])
comptadors = rec(["data", "comptador", "lectura", "consum", "qui"], [
    ["2026-07-15", "aigua", 1203.4, 4.8, "Laia"],
    ["2026-07-18", "gas", 884.0, 11.0, "Roger"],
    ["2026-07-22", "aigua", 1206.3, 2.9, "Roger"],
    ["2026-07-29", "aigua", 1209.0, 2.7, "Laia"],
    ["2026-08-01", "gas", 893.5, 9.5, "Laia"],
    ["2026-08-05", "aigua", 1213.1, 4.1, "Roger"],
    ["2026-08-12", "aigua", 1217.5, 4.4, "Laia"],
    ["2026-08-15", "gas", 901.2, 7.7, "Roger"],
    ["2026-08-19", "aigua", 1222.0, 4.5, "Laia"],
])
DATA = {"sortides_pesca": pesca, "collita_hort": hort, "registre_ous": ous,
        "comandes_llenya": llenya, "produccio_solar": solar, "lectures_comptadors": comptadors}

# ---------------- 1. pesca ----------------
P = ".sortides_pesca"; q = ["sortides_pesca"]
E("On vam pescar el 28 de juliol?", {"lloc": "s"}, q, f'first({P}[] | select(.data == "2026-07-28")) | {{lloc: .lloc}}')
E("Quants peixos vam agafar a Salou el 16?", {"peces": "i"}, q, f'first({P}[] | select(.data == "2026-08-16")) | {{peces: .peces}}')
E("Qui va anar a pescar a l'Ametlla de Mar el 4 d'agost?", {"persones": "a"}, q, f'first({P}[] | select(.data == "2026-08-04")) | {{persones: .amb}}')
E("Quant va pesar el peix del 28 de juliol?", {"quilos": "n"}, q, f'first({P}[] | select(.data == "2026-07-28")) | {{quilos: .pes_kg}}')
E("Qui hi havia a la sortida d'avui?", {"persones": "a"}, q, f'first({P}[] | select(.data == "2026-08-19")) | {{persones: .amb}}')
E("A quin lloc anirem el 29 d'agost?", {"lloc": "s"}, q, f'first({P}[] | select(.data == "2026-08-29")) | {{lloc: .lloc}}')
E("Quants quilos vam pescar el 21 de juliol?", {"quilos": "n"}, q, f'first({P}[] | select(.data == "2026-07-21")) | {{quilos: .pes_kg}}')
E("Quan vam anar a Sant Carles de la Ràpita?", {"data": "d"}, q, f'first({P}[] | select(.lloc | ascii_downcase | contains("ràpita"))) | {{data: .data}}')
E("Quantes sortides de pesca tenim apuntades?", {"total": "i"}, q, f'{{total: ({P} | length)}}')
E("Quantes vegades hem anat a Cambrils?", {"total": "i"}, q, f'{{total: ([{P}[] | select((.lloc | ascii_downcase) == "cambrils")] | length)}}')
E("Quantes sortides ha fet en Jordi?", {"total": "i"}, q, f'{{total: ([{P}[] | select(any(.amb[]; ascii_downcase == "jordi"))] | length)}}')
E("Quantes vegades hem tret més de 10 peixos?", {"total": "i"}, q, f'{{total: ([{P}[] | select(.peces > 10)] | length)}}')
E("Quants peixos hem pescat en total?", {"peces": "i"}, q, f'{{peces: (([{P}[] | .peces] | add) // 0)}}')
E("Quants quilos hem pescat a Cambrils?", {"quilos": "n"}, q, f'{{quilos: (([{P}[] | select((.lloc | ascii_downcase) == "cambrils") | .pes_kg] | add) // 0)}}')
E("De mitjana, quants quilos pesquem per sortida fins avui?", {"quilos_mitjans": "n"}, q, f'{{quilos_mitjans: ([{P}[] | select(.data <= "2026-08-19") | .pes_kg] | add / length)}}')
E("Quants peixos van sortir quan hi era la Marta?", {"peces": "i"}, q, f'{{peces: (([{P}[] | select(any(.amb[]; ascii_downcase == "marta")) | .peces] | add) // 0)}}')
E("Quins llocs vam visitar al juliol?", {"llocs": "a"}, q, f'{{llocs: ([{P}[] | select(.data >= "2026-07-01" and .data <= "2026-07-31") | .lloc] | unique)}}')
E("Digues les dates en què hi va anar en Pau.", {"dates": "a"}, q, f'{{dates: [{P}[] | select(any(.amb[]; ascii_downcase == "pau")) | .data]}}')
E("Quins dies tenim sortida a partir de demà?", {"dates": "a"}, q, f'{{dates: [{P}[] | select(.data >= "2026-08-20") | .data]}}')
E("Quina va ser la sortida amb més quilos?", {"data": "d", "lloc": "s"}, q, f'{P} | max_by(.pes_kg) | {{data: .data, lloc: .lloc}}')
E("Quina és la següent sortida després d'avui?", {"data": "d", "lloc": "s"}, q, f'[{P}[] | select(.data >= "2026-08-20")] | min_by(.data) | {{data: .data, lloc: .lloc}}')
E("Quina va ser l'última vegada que vam pescar?", {"data": "d", "lloc": "s"}, q, f'[{P}[] | select(.data <= "2026-08-19")] | max_by(.data) | {{data: .data, lloc: .lloc}}')
E("On pesquem avui?", {"lloc": "s"}, q, f'first({P}[] | select(.data == "2026-08-19")) | {{lloc: .lloc}}')
E("Quantes sortides tenim aquesta setmana?", {"total": "i"}, q, f'{{total: ([{P}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23")] | length)}}')
E("Quants peixos vam agafar la setmana passada?", {"peces": "i"}, q, f'{{peces: (([{P}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16") | .peces] | add) // 0)}}')
E("Hi ha sortida demà?", {"hi_ha_sortida": "b"}, q, f'{{hi_ha_sortida: ({P} | any(.[]; .data == "2026-08-20"))}}')
E("Quants peixos i quants quilos hem pescat a Salou?", {"peces": "i", "quilos": "n"}, q, f'{{peces: (([{P}[] | select((.lloc | ascii_downcase) == "salou") | .peces] | add) // 0), quilos: (([{P}[] | select((.lloc | ascii_downcase) == "salou") | .pes_kg] | add) // 0)}}')
E("Quina és la sortida més pesada i quants quilos va fer?", {"data": "d", "quilos": "n"}, q, f'{P} | max_by(.pes_kg) | {{data: .data, quilos: .pes_kg}}')
E("Quants peixos hem agafat avui i quants ous han post les gallines avui?", {"peces": "i", "ous": "i"}, ["sortides_pesca", "registre_ous"], '{peces: (first(.sortides_pesca[] | select(.data == "2026-08-19")) | .peces), ous: (first(.registre_ous[] | select(.data == "2026-08-19")) | .ous)}')
U("Quin preu té el peix a la llotja?", {"preu": "n"})

# ---------------- 2. hort ----------------
H = ".collita_hort"; q = ["collita_hort"]
E("Quants quilos de tomàquets vam collir el 13 d'agost?", {"quilos": "n"}, q, f'first({H}[] | select(.data == "2026-08-13")) | {{quilos: .quilos}}')
E("Qui va collir les albergínies?", {"persona": "s"}, q, f'first({H}[] | select((.producte | ascii_downcase) == "albergínies")) | {{persona: .collit_per}}')
E("Es van regalar els pebrots del 2 d'agost?", {"regalat": "b"}, q, f'first({H}[] | select(.data == "2026-08-02")) | {{regalat: .regalat}}')
E("Què es va collir ahir?", {"producte": "s"}, q, f'first({H}[] | select(.data == "2026-08-18")) | {{producte: .producte}}')
E("Quant va pesar la collita d'avui?", {"quilos": "n"}, q, f'first({H}[] | select(.data == "2026-08-19")) | {{quilos: .quilos}}')
E("Qui va collir les mongetes?", {"persona": "s"}, q, f'first({H}[] | select((.producte | ascii_downcase) == "mongetes")) | {{persona: .collit_per}}')
E("Quin dia vam collir les mongetes?", {"data": "d"}, q, f'first({H}[] | select((.producte | ascii_downcase) == "mongetes")) | {{data: .data}}')
E("Qui va collir el 26 de juliol?", {"persona": "s"}, q, f'first({H}[] | select(.data == "2026-07-26")) | {{persona: .collit_per}}')
E("Quantes collites hem apuntat?", {"total": "i"}, q, f'{{total: ({H} | length)}}')
E("Quantes vegades hem collit tomàquets?", {"total": "i"}, q, f'{{total: ([{H}[] | select((.producte | ascii_downcase) == "tomàquets")] | length)}}')
E("Quantes collites ha fet en Quim?", {"total": "i"}, q, f'{{total: ([{H}[] | select((.collit_per | ascii_downcase) == "quim")] | length)}}')
E("Quantes collites no s'han regalat?", {"total": "i"}, q, f'{{total: ([{H}[] | select(.regalat | not)] | length)}}')
E("Quants quilos hem collit en total?", {"quilos": "n"}, q, f'{{quilos: (([{H}[] | .quilos] | add) // 0)}}')
E("Quants quilos de tomàquets hem collit?", {"quilos": "n"}, q, f'{{quilos: (([{H}[] | select((.producte | ascii_downcase) == "tomàquets") | .quilos] | add) // 0)}}')
E("Quants quilos hem regalat?", {"quilos": "n"}, q, f'{{quilos: (([{H}[] | select(.regalat) | .quilos] | add) // 0)}}')
E("Quants quilos pesa de mitjana cada collita de la Montserrat?", {"quilos_mitjans": "n"}, q, f'{{quilos_mitjans: ([{H}[] | select((.collit_per | ascii_downcase) == "montserrat") | .quilos] | add / length)}}')
E("Quins productes hem collit aquest mes?", {"productes": "a"}, q, f'{{productes: ([{H}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .producte] | unique)}}')
E("Quins dies hem collit més de 7 quilos?", {"dates": "a"}, q, f'{{dates: [{H}[] | select(.quilos > 7) | .data]}}')
E("Quins productes encara no s'han regalat?", {"productes": "a"}, q, f'{{productes: ([{H}[] | select(.regalat | not) | .producte] | unique)}}')
E("Quina ha estat la collita més gran?", {"producte": "s", "quilos": "n"}, q, f'{H} | max_by(.quilos) | {{producte: .producte, quilos: .quilos}}')
E("Quina va ser la collita més petita?", {"producte": "s", "data": "d"}, q, f'{H} | min_by(.quilos) | {{producte: .producte, data: .data}}')
E("Què vam collir l'última vegada i quant?", {"producte": "s", "quilos": "n"}, q, f'[{H}[] | select(.data <= "2026-08-19")] | max_by(.data) | {{producte: .producte, quilos: .quilos}}')
E("Quants quilos vam collir ahir?", {"quilos": "n"}, q, f'{{quilos: (([{H}[] | select(.data == "2026-08-18") | .quilos] | add) // 0)}}')
E("Quants quilos hem collit aquesta setmana?", {"quilos": "n"}, q, f'{{quilos: (([{H}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .quilos] | add) // 0)}}')
E("Què vam collir la setmana passada?", {"productes": "a"}, q, f'{{productes: ([{H}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16") | .producte] | unique)}}')
E("Quantes collites hi ha hagut els últims 7 dies?", {"total": "i"}, q, f'{{total: ([{H}[] | select(.data >= "2026-08-13" and .data <= "2026-08-19")] | length)}}')
E("Quantes collites hi ha hagut a l'agost i quants quilos pesen?", {"collites": "i", "quilos": "n"}, q, f'{{collites: ([{H}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31")] | length), quilos: (([{H}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .quilos] | add) // 0)}}')
E("Quantes collites de carabassons tenim i quants quilos fan en total?", {"collites": "i", "quilos": "n"}, q, f'{{collites: ([{H}[] | select((.producte | ascii_downcase) == "carabassons")] | length), quilos: (([{H}[] | select((.producte | ascii_downcase) == "carabassons") | .quilos] | add) // 0)}}')
E("Quants quilos hem collit en total i quants euros hem gastat en llenya?", {"quilos": "n", "euros": "n"}, ["collita_hort", "comandes_llenya"], '{quilos: (([.collita_hort[] | .quilos] | add) // 0), euros: (([.comandes_llenya[] | .euros] | add) // 0)}')
U("Quant ens costen les llavors?", {"euros": "n"})

# ---------------- 3. ous ----------------
O = ".registre_ous"; q = ["registre_ous"]
E("Quants ous vam recollir el 12 d'agost?", {"ous": "i"}, q, f'first({O}[] | select(.data == "2026-08-12")) | {{ous: .ous}}')
E("Qui va recollir els ous ahir?", {"persona": "s"}, q, f'first({O}[] | select(.data == "2026-08-18")) | {{persona: .recollit_per}}')
E("Quants ous es van trencar el dia 12?", {"trencats": "i"}, q, f'first({O}[] | select(.data == "2026-08-12")) | {{trencats: .trencats}}')
E("El 6 d'agost, quants ous vam fer?", {"ous": "i"}, q, f'first({O}[] | select(.data == "2026-08-06")) | {{ous: .ous}}')
E("Qui s'ha encarregat dels ous avui?", {"persona": "s"}, q, f'first({O}[] | select(.data == "2026-08-19")) | {{persona: .recollit_per}}')
E("Quants ous va portar en Joan el dia 16?", {"ous": "i"}, q, f'first({O}[] | select(.data == "2026-08-16" and (.recollit_per | ascii_downcase) == "joan")) | {{ous: .ous}}')
E("Quants ous trencats vam tenir el dia 15?", {"trencats": "i"}, q, f'first({O}[] | select(.data == "2026-08-15")) | {{trencats: .trencats}}')
E("Qui va recollir els ous el 8 d'agost?", {"persona": "s"}, q, f'first({O}[] | select(.data == "2026-08-08")) | {{persona: .recollit_per}}')
E("Quants dies hem apuntat ous?", {"total": "i"}, q, f'{{total: ({O} | length)}}')
E("Quants dies hem passat de 10 ous?", {"total": "i"}, q, f'{{total: ([{O}[] | select(.ous > 10)] | length)}}')
E("Quantes vegades ha recollit els ous la Neus?", {"total": "i"}, q, f'{{total: ([{O}[] | select((.recollit_per | ascii_downcase) == "neus")] | length)}}')
E("Quants dies s'ha trencat algun ou?", {"total": "i"}, q, f'{{total: ([{O}[] | select(.trencats > 0)] | length)}}')
E("Quants ous hem recollit en total?", {"ous": "i"}, q, f'{{ous: (([{O}[] | .ous] | add) // 0)}}')
E("Quants ous ha recollit l'Arnau?", {"ous": "i"}, q, f'{{ous: (([{O}[] | select((.recollit_per | ascii_downcase) == "arnau") | .ous] | add) // 0)}}')
E("Quants ous s'han trencat en total?", {"trencats": "i"}, q, f'{{trencats: (([{O}[] | .trencats] | add) // 0)}}')
E("Quants ous fem de mitjana al dia?", {"ous_mitjans": "n"}, q, f'{{ous_mitjans: ([{O}[] | .ous] | add / length)}}')
E("Quins dies hem tingut 11 ous?", {"dates": "a"}, q, f'{{dates: [{O}[] | select(.ous == 11) | .data]}}')
E("Qui ha recollit els ous els dies que se n'han trencat?", {"persones": "a"}, q, f'{{persones: ([{O}[] | select(.trencats > 0) | .recollit_per] | unique)}}')
E("Quins dies hem tingut menys de 9 ous?", {"dates": "a"}, q, f'{{dates: [{O}[] | select(.ous < 9) | .data]}}')
E("Quin dia hem tingut més ous?", {"data": "d", "ous": "i"}, q, f'{O} | max_by(.ous) | {{data: .data, ous: .ous}}')
E("Quin va ser el dia amb menys ous?", {"data": "d"}, q, f'{O} | min_by(.ous) | {{data: .data}}')
E("Quin va ser l'últim dia que es va trencar algun ou?", {"data": "d"}, q, f'[{O}[] | select(.trencats > 0 and .data <= "2026-08-19")] | max_by(.data) | {{data: .data}}')
E("Quants ous hem recollit aquesta setmana?", {"ous": "i"}, q, f'{{ous: (([{O}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .ous] | add) // 0)}}')
E("Quants ous vam recollir la setmana passada?", {"ous": "i"}, q, f'{{ous: (([{O}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16") | .ous] | add) // 0)}}')
E("Quants ous hem fet els últims 7 dies?", {"ous": "i"}, q, f'{{ous: (([{O}[] | select(.data >= "2026-08-13" and .data <= "2026-08-19") | .ous] | add) // 0)}}')
E("Quants ous es van trencar ahir?", {"trencats": "i"}, q, f'{{trencats: (([{O}[] | select(.data == "2026-08-18") | .trencats] | add) // 0)}}')
E("Quants ous vam fer ahir i quants avui?", {"ahir": "i", "avui": "i"}, q, f'{{ahir: (([{O}[] | select(.data == "2026-08-18") | .ous] | add) // 0), avui: (([{O}[] | select(.data == "2026-08-19") | .ous] | add) // 0)}}')
E("Quants ous hem recollit a l'agost i quants s'han trencat?", {"ous": "i", "trencats": "i"}, q, f'{{ous: (([{O}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .ous] | add) // 0), trencats: (([{O}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .trencats] | add) // 0)}}')
E("Quants ous hem recollit avui i quants quilos de verdura hem collit avui?", {"ous": "i", "quilos": "n"}, ["registre_ous", "collita_hort"], '{ous: (first(.registre_ous[] | select(.data == "2026-08-19")) | .ous), quilos: (([.collita_hort[] | select(.data == "2026-08-19") | .quilos] | add) // 0)}')
U("Quants ous ha posat la gallina Pepeta?", {"ous": "i"})

# ---------------- 4. llenya ----------------
L = ".comandes_llenya"; q = ["comandes_llenya"]
E("Quantes esteres vam rebre l'11 d'agost?", {"steres": "n"}, q, f'first({L}[] | select(.data == "2026-08-11")) | {{steres: .steres}}')
E("Qui ens porta la llenya el 24 d'agost?", {"proveidor": "s"}, q, f'first({L}[] | select(.data == "2026-08-24")) | {{proveidor: .proveidor}}')
E("Quant vam pagar el 29 de juliol?", {"euros": "n"}, q, f'first({L}[] | select(.data == "2026-07-29")) | {{euros: .euros}}')
E("Quin tipus de llenya ens porten el 2 de setembre?", {"tipus": "s"}, q, f'first({L}[] | select(.data == "2026-09-02")) | {{tipus: .tipus}}')
E("Ja ha arribat la llenya del 17 d'agost?", {"rebuda": "b"}, q, f'first({L}[] | select(.data == "2026-08-17")) | {{rebuda: .rebuda}}')
E("Qui ens va portar la llenya d'om?", {"proveidor": "s"}, q, f'first({L}[] | select((.tipus | ascii_downcase) == "om")) | {{proveidor: .proveidor}}')
E("Quin dia arriba la llenya de faig de setembre?", {"data": "d"}, q, f'first({L}[] | select((.tipus | ascii_downcase) == "faig" and .data >= "2026-09-01")) | {{data: .data}}')
E("Quantes esteres d'alzina vindran el 24?", {"steres": "n"}, q, f'first({L}[] | select(.data == "2026-08-24")) | {{steres: .steres}}')
E("Quantes comandes de llenya tenim?", {"total": "i"}, q, f'{{total: ({L} | length)}}')
E("Quantes entregues té en Josep Vila?", {"total": "i"}, q, f'{{total: ([{L}[] | select((.proveidor | ascii_downcase) == "josep vila")] | length)}}')
E("Quantes comandes falten per arribar?", {"total": "i"}, q, f'{{total: ([{L}[] | select(.rebuda | not)] | length)}}')
E("Quantes comandes de pi hi ha?", {"total": "i"}, q, f'{{total: ([{L}[] | select((.tipus | ascii_downcase) == "pi")] | length)}}')
E("Quant hem gastat en llenya en total?", {"euros": "n"}, q, f'{{euros: (([{L}[] | .euros] | add) // 0)}}')
E("Quantes esteres tenim ja a casa?", {"steres": "n"}, q, f'{{steres: (([{L}[] | select(.rebuda) | .steres] | add) // 0)}}')
E("Quantes esteres d'alzina hem demanat?", {"steres": "n"}, q, f'{{steres: (([{L}[] | select((.tipus | ascii_downcase) == "alzina") | .steres] | add) // 0)}}')
E("Quant paguem de mitjana a la Fusteria Ribes?", {"euros_mitjans": "n"}, q, f'{{euros_mitjans: ([{L}[] | select((.proveidor | ascii_downcase) == "fusteria ribes") | .euros] | add / length)}}')
E("Quins tipus de llenya hem comprat?", {"tipus": "a"}, q, f'{{tipus: ([{L}[] | .tipus] | unique)}}')
E("Quins dies ens porten llenya a partir de demà?", {"dates": "a"}, q, f'{{dates: [{L}[] | select(.data >= "2026-08-20") | .data]}}')
E("Quins proveïdors ens cobren més de 120 euros per comanda?", {"proveidors": "a"}, q, f'{{proveidors: ([{L}[] | select(.euros > 120) | .proveidor] | unique)}}')
E("Quina és la comanda més cara?", {"tipus": "s", "euros": "n"}, q, f'{L} | max_by(.euros) | {{tipus: .tipus, euros: .euros}}')
E("Quina és la propera entrega de llenya?", {"data": "d", "tipus": "s"}, q, f'[{L}[] | select(.data >= "2026-08-19")] | min_by(.data) | {{data: .data, tipus: .tipus}}')
E("Quina va ser l'última comanda que ens van portar?", {"data": "d", "tipus": "s"}, q, f'[{L}[] | select(.data <= "2026-08-19")] | max_by(.data) | {{data: .data, tipus: .tipus}}')
E("Quantes esteres arriben la setmana que ve?", {"steres": "n"}, q, f'{{steres: (([{L}[] | select(.data >= "2026-08-24" and .data <= "2026-08-30") | .steres] | add) // 0)}}')
E("Quant costa el que hem demanat aquest mes?", {"euros": "n"}, q, f'{{euros: (([{L}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0)}}')
E("Quantes comandes vam rebre la setmana passada?", {"total": "i"}, q, f'{{total: ([{L}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16")] | length)}}')
E("Ha arribat llenya aquesta setmana?", {"ha_arribat": "b"}, q, f'{{ha_arribat: ({L} | any(.[]; .data >= "2026-08-17" and .data <= "2026-08-23" and .rebuda))}}')
E("Quantes esteres de pi hem demanat i quant costen?", {"steres": "n", "euros": "n"}, q, f'{{steres: (([{L}[] | select((.tipus | ascii_downcase) == "pi") | .steres] | add) // 0), euros: (([{L}[] | select((.tipus | ascii_downcase) == "pi") | .euros] | add) // 0)}}')
E("Quina és la comanda més gran i qui la porta?", {"tipus": "s", "proveidor": "s"}, q, f'{L} | max_by(.steres) | {{tipus: .tipus, proveidor: .proveidor}}')
E("Quant hem pagat de llenya aquest mes i quants kWh han fet els panells aquest mes?", {"euros": "n", "kwh": "n"}, ["comandes_llenya", "produccio_solar"], '{euros: (([.comandes_llenya[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0), kwh: (([.produccio_solar[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .kwh] | add) // 0)}')
U("Quant pesa una estere d'alzina?", {"quilos": "n"})

# ---------------- 5. solar ----------------
S = ".produccio_solar"; q = ["produccio_solar"]
E("Quants kWh van fer els panells ahir?", {"kwh": "n"}, q, f'first({S}[] | select(.data == "2026-08-18")) | {{kwh: .kwh}}')
E("Quin temps va fer el 12 d'agost?", {"temps": "s"}, q, f'first({S}[] | select(.data == "2026-08-12")) | {{temps: .temps}}')
E("Quant vam vendre a la xarxa el dia 15?", {"venuts": "n"}, q, f'first({S}[] | select(.data == "2026-08-15")) | {{venuts: .kwh_venuts}}')
E("Quants kWh van produir els panells el 10?", {"kwh": "n"}, q, f'first({S}[] | select(.data == "2026-08-10")) | {{kwh: .kwh}}')
E("Va ser un dia serè el 16?", {"sere": "b"}, q, f'first({S}[] | select(.data == "2026-08-16")) | {{sere: ((.temps | ascii_downcase) == "serè")}}')
E("Quant vam produir el 28 de juliol?", {"kwh": "n"}, q, f'first({S}[] | select(.data == "2026-07-28")) | {{kwh: .kwh}}')
E("Quants kWh hem enviat a la xarxa avui?", {"venuts": "n"}, q, f'first({S}[] | select(.data == "2026-08-19")) | {{venuts: .kwh_venuts}}')
E("Quant vam vendre el 4 d'agost?", {"venuts": "n"}, q, f'first({S}[] | select(.data == "2026-08-04")) | {{venuts: .kwh_venuts}}')
E("Quants dies tenim registrats?", {"total": "i"}, q, f'{{total: ({S} | length)}}')
E("Quants dies ha fet sol?", {"total": "i"}, q, f'{{total: ([{S}[] | select((.temps | ascii_downcase) == "serè")] | length)}}')
E("Quants dies hem passat dels 30 kWh?", {"total": "i"}, q, f'{{total: ([{S}[] | select(.kwh > 30)] | length)}}')
E("Quants dies ha plogut?", {"total": "i"}, q, f'{{total: ([{S}[] | select((.temps | ascii_downcase) == "plujós")] | length)}}')
E("Quants kWh hem produït aquest mes?", {"kwh": "n"}, q, f'{{kwh: (([{S}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .kwh] | add) // 0)}}')
E("Quants kWh hem venut en total?", {"venuts": "n"}, q, f'{{venuts: (([{S}[] | .kwh_venuts] | add) // 0)}}')
E("Quants kWh fem de mitjana els dies de sol?", {"kwh_mitjans": "n"}, q, f'{{kwh_mitjans: ([{S}[] | select((.temps | ascii_downcase) == "serè") | .kwh] | add / length)}}')
E("Quants kWh hem produït els dies ennuvolats?", {"kwh": "n"}, q, f'{{kwh: (([{S}[] | select((.temps | ascii_downcase) == "ennuvolat") | .kwh] | add) // 0)}}')
E("Quins dies hem arribat als 33 kWh o més?", {"dates": "a"}, q, f'{{dates: [{S}[] | select(.kwh >= 33) | .data]}}')
E("Quins dies ha estat ennuvolat?", {"dates": "a"}, q, f'{{dates: [{S}[] | select((.temps | ascii_downcase) == "ennuvolat") | .data]}}')
E("Quins dies hem venut menys de 6 kWh?", {"dates": "a"}, q, f'{{dates: [{S}[] | select(.kwh_venuts < 6) | .data]}}')
E("Quin va ser el millor dia de producció?", {"data": "d", "kwh": "n"}, q, f'{S} | max_by(.kwh) | {{data: .data, kwh: .kwh}}')
E("Quin va ser el pitjor dia dels panells?", {"data": "d", "temps": "s"}, q, f'{S} | min_by(.kwh) | {{data: .data, temps: .temps}}')
E("Quin és l'últim dia que hem fet menys de 20 kWh?", {"data": "d"}, q, f'[{S}[] | select(.kwh < 20 and .data <= "2026-08-19")] | max_by(.data) | {{data: .data}}')
E("Quants kWh hem produït aquesta setmana?", {"kwh": "n"}, q, f'{{kwh: (([{S}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .kwh] | add) // 0)}}')
E("Quants kWh vam produir la setmana passada?", {"kwh": "n"}, q, f'{{kwh: (([{S}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16") | .kwh] | add) // 0)}}')
E("Quants kWh hem venut els últims 7 dies?", {"venuts": "n"}, q, f'{{venuts: (([{S}[] | select(.data >= "2026-08-13" and .data <= "2026-08-19") | .kwh_venuts] | add) // 0)}}')
E("Quants dies d'aquest mes hem passat dels 30 kWh?", {"total": "i"}, q, f'{{total: ([{S}[] | select(.data >= "2026-08-01" and .data <= "2026-08-31" and .kwh > 30)] | length)}}')
E("Quants kWh hem produït i quants hem venut aquesta setmana?", {"produits": "n", "venuts": "n"}, q, f'{{produits: (([{S}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .kwh] | add) // 0), venuts: (([{S}[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .kwh_venuts] | add) // 0)}}')
E("Quants dies ha fet sol i quants ha plogut?", {"dies_sol": "i", "dies_pluja": "i"}, q, f'{{dies_sol: ([{S}[] | select((.temps | ascii_downcase) == "serè")] | length), dies_pluja: ([{S}[] | select((.temps | ascii_downcase) == "plujós")] | length)}}')
E("Quant gas vam gastar el 15 i quants kWh van fer els panells aquell dia?", {"gas_m3": "n", "kwh": "n"}, ["lectures_comptadors", "produccio_solar"], '{gas_m3: (first(.lectures_comptadors[] | select(.data == "2026-08-15" and (.comptador | ascii_downcase) == "gas")) | .consum), kwh: (first(.produccio_solar[] | select(.data == "2026-08-15")) | .kwh)}')
U("Quant ens va costar la instal·lació dels panells?", {"euros": "n"})

# ---------------- 6. comptadors ----------------
C = ".lectures_comptadors"; q = ["lectures_comptadors"]
E("Quina lectura va marcar l'aigua el 12 d'agost?", {"lectura": "n"}, q, f'first({C}[] | select(.data == "2026-08-12" and (.comptador | ascii_downcase) == "aigua")) | {{lectura: .lectura}}')
E("Qui va mirar el gas el 15 d'agost?", {"persona": "s"}, q, f'first({C}[] | select(.data == "2026-08-15" and (.comptador | ascii_downcase) == "gas")) | {{persona: .qui}}')
E("Quants metres cúbics d'aigua vam gastar el 5 d'agost?", {"m3": "n"}, q, f'first({C}[] | select(.data == "2026-08-05" and (.comptador | ascii_downcase) == "aigua")) | {{m3: .consum}}')
E("Qui va apuntar l'aigua avui?", {"persona": "s"}, q, f'first({C}[] | select(.data == "2026-08-19" and (.comptador | ascii_downcase) == "aigua")) | {{persona: .qui}}')
E("Quina lectura tenia el gas el primer d'agost?", {"lectura": "n"}, q, f'first({C}[] | select(.data == "2026-08-01" and (.comptador | ascii_downcase) == "gas")) | {{lectura: .lectura}}')
E("Quants m3 de gas vam gastar el 18 de juliol?", {"m3": "n"}, q, f'first({C}[] | select(.data == "2026-07-18" and (.comptador | ascii_downcase) == "gas")) | {{m3: .consum}}')
E("Qui va mirar l'aigua el 22 de juliol?", {"persona": "s"}, q, f'first({C}[] | select(.data == "2026-07-22" and (.comptador | ascii_downcase) == "aigua")) | {{persona: .qui}}')
E("Quin consum d'aigua es va apuntar el 15 de juliol?", {"m3": "n"}, q, f'first({C}[] | select(.data == "2026-07-15" and (.comptador | ascii_downcase) == "aigua")) | {{m3: .consum}}')
E("Quantes lectures tenim apuntades?", {"total": "i"}, q, f'{{total: ({C} | length)}}')
E("Quantes vegades hem mirat el gas?", {"total": "i"}, q, f'{{total: ([{C}[] | select((.comptador | ascii_downcase) == "gas")] | length)}}')
E("Quantes lectures ha apuntat la Laia?", {"total": "i"}, q, f'{{total: ([{C}[] | select((.qui | ascii_downcase) == "laia")] | length)}}')
E("Quantes lectures d'aigua hi ha hagut a l'agost?", {"total": "i"}, q, f'{{total: ([{C}[] | select((.comptador | ascii_downcase) == "aigua" and .data >= "2026-08-01" and .data <= "2026-08-31")] | length)}}')
E("Quanta aigua hem gastat en total?", {"m3": "n"}, q, f'{{m3: (([{C}[] | select((.comptador | ascii_downcase) == "aigua") | .consum] | add) // 0)}}')
E("Quant gas hem gastat?", {"m3": "n"}, q, f'{{m3: (([{C}[] | select((.comptador | ascii_downcase) == "gas") | .consum] | add) // 0)}}')
E("Quanta aigua gastem de mitjana entre lectures?", {"m3_mitjans": "n"}, q, f'{{m3_mitjans: ([{C}[] | select((.comptador | ascii_downcase) == "aigua") | .consum] | add / length)}}')
E("Quants metres cúbics d'aigua hem consumit aquest mes?", {"m3": "n"}, q, f'{{m3: (([{C}[] | select((.comptador | ascii_downcase) == "aigua" and .data >= "2026-08-01" and .data <= "2026-08-31") | .consum] | add) // 0)}}')
E("Quins dies hem mirat el gas?", {"dates": "a"}, q, f'{{dates: [{C}[] | select((.comptador | ascii_downcase) == "gas") | .data]}}')
E("Quins dies hem gastat més de 4 m3 d'aigua?", {"dates": "a"}, q, f'{{dates: [{C}[] | select((.comptador | ascii_downcase) == "aigua" and .consum > 4) | .data]}}')
E("Qui ha apuntat les lectures d'aigua?", {"persones": "a"}, q, f'{{persones: ([{C}[] | select((.comptador | ascii_downcase) == "aigua") | .qui] | unique)}}')
E("Quina és la lectura més alta del gas?", {"data": "d", "lectura": "n"}, q, f'[{C}[] | select((.comptador | ascii_downcase) == "gas")] | max_by(.lectura) | {{data: .data, lectura: .lectura}}')
E("Quin va ser el dia amb més consum d'aigua?", {"data": "d", "m3": "n"}, q, f'[{C}[] | select((.comptador | ascii_downcase) == "aigua")] | max_by(.consum) | {{data: .data, m3: .consum}}')
E("Quina és l'última lectura del gas?", {"data": "d", "lectura": "n"}, q, f'[{C}[] | select((.comptador | ascii_downcase) == "gas" and .data <= "2026-08-19")] | max_by(.data) | {{data: .data, lectura: .lectura}}')
E("Quanta aigua hem gastat aquesta setmana?", {"m3": "n"}, q, f'{{m3: (([{C}[] | select((.comptador | ascii_downcase) == "aigua" and .data >= "2026-08-17" and .data <= "2026-08-23") | .consum] | add) // 0)}}')
E("Quantes lectures vam fer la setmana passada?", {"total": "i"}, q, f'{{total: ([{C}[] | select(.data >= "2026-08-10" and .data <= "2026-08-16")] | length)}}')
E("Quant gas hem consumit aquest mes?", {"m3": "n"}, q, f'{{m3: (([{C}[] | select((.comptador | ascii_downcase) == "gas" and .data >= "2026-08-01" and .data <= "2026-08-31") | .consum] | add) // 0)}}')
E("Hem mirat l'aigua aquesta setmana?", {"ho_hem_fet": "b"}, q, f'{{ho_hem_fet: ({C} | any(.[]; (.comptador | ascii_downcase) == "aigua" and .data >= "2026-08-17" and .data <= "2026-08-23"))}}')
E("Quin va ser l'últim consum d'aigua i qui el va apuntar?", {"m3": "n", "persona": "s"}, q, f'[{C}[] | select((.comptador | ascii_downcase) == "aigua" and .data <= "2026-08-19")] | max_by(.data) | {{m3: .consum, persona: .qui}}')
E("Quantes lectures de gas hi ha hagut i quant gas hem gastat en total?", {"lectures": "i", "m3": "n"}, q, f'{{lectures: ([{C}[] | select((.comptador | ascii_downcase) == "gas")] | length), m3: (([{C}[] | select((.comptador | ascii_downcase) == "gas") | .consum] | add) // 0)}}')
E("Quina lectura d'aigua hem apuntat avui i quants peixos hem pescat avui?", {"lectura": "n", "peces": "i"}, ["lectures_comptadors", "sortides_pesca"], '{lectura: (first(.lectures_comptadors[] | select(.data == "2026-08-19" and (.comptador | ascii_downcase) == "aigua")) | .lectura), peces: (first(.sortides_pesca[] | select(.data == "2026-08-19")) | .peces)}')
U("Quant ens ha costat la factura de l'aigua?", {"euros": "n"})

# ---------------- verify & write ----------------
JQ = ["nix", "run", "nixpkgs#jq", "--", "-c"]
import os, shutil
jq = shutil.which("jq")
dropped = 0
kept = []
for ex in EX:
    if ex["filter"] is None:
        kept.append(ex); continue
    inp = {n: DATA[n] for n in ex["queries"]}
    cmd = ([jq, "-c"] if jq else JQ) + [ex["filter"]]
    r = subprocess.run(cmd, input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    out = None
    if ok:
        try:
            out = json.loads(r.stdout)
            props = ex["schema"]["properties"]
            ok = isinstance(out, dict) and set(out) == set(props) and all(v is not None for v in out.values())
            for k, v in (out or {}).items():
                t = props[k]["type"] if k in props else None
                if t == "integer" and not (isinstance(v, (int, float)) and float(v).is_integer()): ok = False
                if t == "number" and not isinstance(v, (int, float)): ok = False
                if t == "boolean" and not isinstance(v, bool): ok = False
                if t == "string" and not isinstance(v, str): ok = False
                if t == "array" and not isinstance(v, list): ok = False
        except Exception:
            ok = False
    print(("OK  " if ok else "BAD ") + ex["question"] + "  ->  " + (r.stdout.strip() if ok or r.stdout else r.stderr.strip()))
    if ok: kept.append(ex)
    else: dropped += 1

tools = [
 ("Pesca amb els amics", "sortides_pesca", "Torna les sortides de pesca fetes i previstes, amb el dia, el lloc, les persones que hi van, els peixos pescats i els quilos."),
 ("Hort de la comunitat", "collita_hort", "Torna cada collita de l'hort amb el dia, el producte, els quilos, qui l'ha collida i si s'ha regalat."),
 ("Ous del galliner", "registre_ous", "Torna el registre diari dels ous amb el dia, quants n'hi ha hagut, quants s'han trencat i qui els ha recollit."),
 ("Llenya per a l'hivern", "comandes_llenya", "Torna les comandes de llenya amb el dia d'entrega, el tipus de fusta, les esteres, el proveïdor, el preu en euros i si ja ha arribat."),
 ("Plaques solars", "produccio_solar", "Torna la producció diària dels panells amb el dia, els kWh produïts, els kWh venuts a la xarxa i el temps que va fer."),
 ("Comptadors de casa", "lectures_comptadors", "Torna les lectures dels comptadors d'aigua i gas amb el dia, quin comptador és, la lectura, el consum en metres cúbics i qui l'ha apuntada."),
]
out = {"date": DATE,
       "tools": [{"name": n, "queries": [{"name": qn, "description": d, "records": DATA[qn]}]} for n, qn, d in tools],
       "examples": kept}
base = os.path.dirname(os.path.abspath(__file__))
with open(os.path.join(base, "t11.json"), "w") as fh:
    json.dump(out, fh, ensure_ascii=False, indent=1)
print("kept", len(kept), "dropped", dropped)
