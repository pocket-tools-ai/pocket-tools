import json, subprocess, sys

OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t25.json"
DATE = "2026-08-28"


def recs(fields, rows):
    return [dict(zip(fields, r)) for r in rows]


def schema(spec):
    props = {}
    for s in spec.split(","):
        n, t = s.split(":")
        if t == "date":
            props[n] = {"type": "string", "description": "AAAA-MM-DD"}
        elif t == "list":
            props[n] = {"type": "array", "items": {"type": "string"}}
        else:
            props[n] = {"type": t}
    return {"type": "object", "properties": props, "required": list(props)}


EX = []


def ex(queries, q, spec, filt, exp):
    EX.append(dict(question=q, schema=schema(spec), queries=queries, filter=filt, _exp=exp))


# ---------------- data ----------------
DL = "despeses_llar"
dl = recs(["concepte", "categoria", "euros", "data", "pagat_per"], [
    ["Supermercat Bonpreu", "menjar", 86.5, "2026-08-27", "Marta"],
    ["Rebut de la llum", "subministraments", 74, "2026-08-20", "Jordi"],
    ["Lloguer d'agost", "habitatge", 850, "2026-08-01", "Jordi"],
    ["Gimnàs dels nens", "oci", 45, "2026-08-25", "Marta"],
    ["Fruiteria", "menjar", 23.5, "2026-08-24", "Marta"],
    ["Aigua", "subministraments", 32, "2026-08-12", "Jordi"],
    ["Cinema", "oci", 28, "2026-08-15", "Jordi"],
    ["Farmàcia", "salut", 18.5, "2026-08-28", "Núria"],
    ["Supermercat Mercadona", "menjar", 112, "2026-08-18", "Núria"],
    ["Lloguer de juliol", "habitatge", 850, "2026-07-31", "Jordi"],
    ["Gasolina", "transport", 60, "2026-08-22", "Jordi"],
])
FA = "factures"
fa = recs(["proveidor", "tipus", "euros", "venciment", "pagada", "qui_la_paga"], [
    ["Endesa", "llum", 68.5, "2026-08-31", False, "Anna"],
    ["Aigües de Barcelona", "aigua", 41, "2026-08-20", True, "Anna"],
    ["Movistar", "internet", 39.5, "2026-08-25", False, "Pere"],
    ["Gas Natural", "gas", 55, "2026-09-03", False, "Anna"],
    ["Comunitat de veïns", "comunitat", 90, "2026-09-01", False, "Pere"],
    ["Assegurança Mapfre", "assegurança", 312, "2026-09-15", False, "Pere"],
    ["Orange", "mòbil", 22, "2026-08-28", False, "Anna"],
    ["Ajuntament", "IBI", 185, "2026-08-10", True, "Pere"],
    ["Endesa", "llum", 71, "2026-07-31", True, "Anna"],
    ["Vodafone", "mòbil", 19.5, "2026-09-07", False, "Pere"],
])
PR = "prestecs"
pr = recs(["qui_deu", "a_qui", "euros", "data", "retornat", "motiu"], [
    ["Laia", "Oriol", 50, "2026-08-26", False, "sopar"],
    ["Oriol", "Laia", 20, "2026-08-10", True, "entrades de concert"],
    ["Pau", "Oriol", 120, "2026-08-02", False, "bitllets de tren"],
    ["Mireia", "Laia", 35, "2026-08-28", False, "regal d'aniversari"],
    ["Laia", "Pau", 15, "2026-07-25", True, "taxi"],
    ["Joan", "Mireia", 200, "2026-08-20", False, "fiança del pis"],
    ["Pau", "Mireia", 10, "2026-08-27", False, "pizzes"],
    ["Oriol", "Joan", 80, "2026-07-30", True, "reparació de la bici"],
    ["Mireia", "Oriol", 45, "2026-08-14", False, "entrada del festival"],
    ["Joan", "Laia", 25, "2026-08-23", False, "gasolina"],
])
RE = "rebuts"
re_ = recs(["concepte", "establiment", "euros", "data", "deduible", "titular"], [
    ["Revisió dentista", "Clínica Dental Gràcia", 120, "2026-07-22", True, "Carme"],
    ["Ulleres noves", "Òptica Mataró", 210, "2026-08-05", True, "Ramon"],
    ["Material escolar", "Papereria Canigó", 64.5, "2026-08-24", False, "Carme"],
    ["Quota del sindicat", "Sindicat CCOO", 15, "2026-08-01", True, "Ramon"],
    ["Donació a la Marató", "Fundació La Marató", 50, "2026-08-27", True, "Carme"],
    ["Portàtil per treballar", "FNAC", 799, "2026-07-28", False, "Ramon"],
    ["Fisioterapeuta", "Fisio Laietana", 45, "2026-08-28", True, "Ramon"],
    ["Llibres de text", "Llibreria Ona", 138.5, "2026-08-19", False, "Carme"],
    ["Quota de l'AMPA", "AMPA Escola Sant Jordi", 30, "2026-08-14", True, "Carme"],
    ["Fisioterapeuta", "Fisio Laietana", 45, "2026-08-18", True, "Ramon"],
])
PA = "pagues"
pa = recs(["fill", "euros", "data", "motiu", "cobrada"], [
    ["Arnau", 5, "2026-08-28", "Paga setmanal", True],
    ["Jana", 8, "2026-08-28", "Paga setmanal", True],
    ["Bruna", 3, "2026-08-28", "Paga setmanal", False],
    ["Arnau", 5, "2026-08-21", "Paga setmanal", True],
    ["Jana", 8, "2026-08-21", "Paga setmanal", True],
    ["Bruna", 3, "2026-08-21", "Paga setmanal", True],
    ["Arnau", 10, "2026-08-25", "Ajudar a rentar el cotxe", True],
    ["Jana", 15, "2026-08-09", "Aniversari de l'àvia", True],
    ["Bruna", 2.5, "2026-08-26", "Posar la taula tota la setmana", False],
    ["Arnau", 5, "2026-08-14", "Paga setmanal", True],
    ["Jana", 6, "2026-08-23", "Regar les plantes", True],
])
AP = "aportacions"
ap = recs(["soci", "euros", "data", "metode"], [
    ["Marc", 200, "2026-08-03", "transferència"],
    ["Sílvia", 200, "2026-08-04", "bizum"],
    ["Ferran", 150, "2026-08-05", "transferència"],
    ["Marc", 200, "2026-07-21", "transferència"],
    ["Sílvia", 200, "2026-07-22", "bizum"],
    ["Ferran", 150, "2026-07-23", "transferència"],
    ["Aina", 100, "2026-08-24", "bizum"],
    ["Aina", 100, "2026-07-27", "bizum"],
    ["Ferran", 50, "2026-08-27", "bizum"],
])
IN = "inversions"
inv = recs(["actiu", "tipus", "euros", "data_compra", "proposat_per"], [
    ["Fons indexat MSCI World", "fons", 600, "2026-08-06", "Marc"],
    ["Acció d'Inditex", "accions", 420, "2026-07-24", "Ferran"],
    ["Bons del Tresor", "renda fixa", 300, "2026-08-12", "Sílvia"],
    ["Acció de Banc Sabadell", "accions", 180.5, "2026-08-26", "Aina"],
    ["Fons de renda fixa verda", "fons", 250, "2026-08-20", "Sílvia"],
    ["Acció de Telefónica", "accions", 150, "2026-07-30", "Marc"],
    ["Fons indexat S&P 500", "fons", 500, "2026-08-28", "Ferran"],
    ["Lletres del Tresor", "renda fixa", 200, "2026-08-17", "Aina"],
])

DATA = {DL: dl, FA: fa, PR: pr, RE: re_, PA: pa, AP: ap, IN: inv}

# ---------------- tool 1: pressupost de la llar ----------------
q = [DL]
ex(q, "Quant va costar la farmàcia?", "euros:number",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("farmàcia"))) | {euros: .euros}''', {"euros": 18.5})
ex(q, "Qui va pagar el lloguer d'agost?", "qui:string",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("lloguer d'agost"))) | {qui: .pagat_per}''', {"qui": "Jordi"})
ex(q, "Quin dia vam pagar l'aigua?", "dia:date",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("aigua"))) | {dia: .data}''', {"dia": "2026-08-12"})
ex(q, "A quina categoria va anar el cinema?", "categoria:string",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("cinema"))) | {categoria: .categoria}''', {"categoria": "oci"})
ex(q, "Què va pagar la Núria el 18 d'agost?", "concepte:string",
   r'''first(.despeses_llar[] | select((.pagat_per | ascii_downcase) == "núria" and .data == "2026-08-18")) | {concepte: .concepte}''', {"concepte": "Supermercat Mercadona"})
ex(q, "Import del rebut de la llum", "euros:number",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("llum"))) | {euros: .euros}''', {"euros": 74})
ex(q, "Qui ha pagat el gimnàs dels nens?", "qui:string",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("gimnàs"))) | {qui: .pagat_per}''', {"qui": "Marta"})
ex(q, "Nombre de despeses apuntades", "total:integer",
   r'''{total: (.despeses_llar | length)}''', {"total": 11})
ex(q, "Quantes coses ha pagat el Jordi?", "total:integer",
   r'''{total: ([.despeses_llar[] | select((.pagat_per | ascii_downcase) == "jordi")] | length)}''', {"total": 6})
ex(q, "Quantes despeses de menjar tenim?", "total:integer",
   r'''{total: ([.despeses_llar[] | select(.categoria == "menjar")] | length)}''', {"total": 3})
ex(q, "Quantes despeses hem fet des del 21 d'agost?", "total:integer",
   r'''{total: ([.despeses_llar[] | select(.data >= "2026-08-21")] | length)}''', {"total": 5})
ex(q, "Total d'euros pagats per la Marta", "euros:number",
   r'''{euros: (([.despeses_llar[] | select((.pagat_per | ascii_downcase) == "marta") | .euros] | add) // 0)}''', {"euros": 155})
ex(q, "Quant gastem en menjar?", "euros:number",
   r'''{euros: (([.despeses_llar[] | select(.categoria == "menjar") | .euros] | add) // 0)}''', {"euros": 222})
ex(q, "Preu mitjà de les despeses de subministraments", "euros:number",
   r'''{euros: ([.despeses_llar[] | select(.categoria == "subministraments") | .euros] | add / length)}''', {"euros": 53})
ex(q, "Suma d'euros de la categoria habitatge", "euros:number",
   r'''{euros: (([.despeses_llar[] | select(.categoria == "habitatge") | .euros] | add) // 0)}''', {"euros": 1700})
ex(q, "Què ha pagat la Núria?", "conceptes:list",
   r'''{conceptes: [.despeses_llar[] | select((.pagat_per | ascii_downcase) == "núria") | .concepte]}''', {"conceptes": ["Farmàcia", "Supermercat Mercadona"]})
ex(q, "Quines despeses passen dels 80 euros?", "conceptes:list",
   r'''{conceptes: [.despeses_llar[] | select(.euros > 80) | .concepte]}''',
   {"conceptes": ["Supermercat Bonpreu", "Lloguer d'agost", "Supermercat Mercadona", "Lloguer de juliol"]})
ex(q, "Conceptes de la categoria oci", "conceptes:list",
   r'''{conceptes: [.despeses_llar[] | select(.categoria == "oci") | .concepte]}''', {"conceptes": ["Gimnàs dels nens", "Cinema"]})
ex(q, "En què hem gastat menys de 30 euros?", "conceptes:list",
   r'''{conceptes: [.despeses_llar[] | select(.euros < 30) | .concepte]}''', {"conceptes": ["Fruiteria", "Cinema", "Farmàcia"]})
ex(q, "Quina és la compra de menjar més cara?", "concepte:string,euros:number",
   r'''[.despeses_llar[] | select(.categoria == "menjar")] | max_by(.euros) | {concepte: .concepte, euros: .euros}''', {"concepte": "Supermercat Mercadona", "euros": 112})
ex(q, "Quina és la despesa més gran que ha pagat la Marta?", "concepte:string,euros:number",
   r'''[.despeses_llar[] | select((.pagat_per | ascii_downcase) == "marta")] | max_by(.euros) | {concepte: .concepte, euros: .euros}''', {"concepte": "Supermercat Bonpreu", "euros": 86.5})
ex(q, "Quina va ser l'última despesa apuntada?", "concepte:string,data:date",
   r'''[.despeses_llar[] | select(.data <= "2026-08-28")] | max_by(.data) | {concepte: .concepte, data: .data}''', {"concepte": "Farmàcia", "data": "2026-08-28"})
ex(q, "Quant hem gastat aquesta setmana?", "euros:number",
   r'''{euros: (([.despeses_llar[] | select(.data >= "2026-08-24" and .data <= "2026-08-30") | .euros] | add) // 0)}''', {"euros": 173.5})
ex(q, "Què vam comprar ahir?", "concepte:string",
   r'''first(.despeses_llar[] | select(.data == "2026-08-27")) | {concepte: .concepte}''', {"concepte": "Supermercat Bonpreu"})
ex(q, "Nombre de despeses dels últims 7 dies", "total:integer",
   r'''{total: ([.despeses_llar[] | select(.data >= "2026-08-22" and .data <= "2026-08-28")] | length)}''', {"total": 5})
ex(q, "Quant hem gastat aquest mes?", "euros:number",
   r'''{euros: (([.despeses_llar[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0)}''', {"euros": 1329.5})
ex(q, "Quant va costar el gimnàs i qui el va pagar?", "euros:number,qui:string",
   r'''first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("gimnàs"))) | {euros: .euros, qui: .pagat_per}''', {"euros": 45, "qui": "Marta"})
ex(q, "Quantes despeses té la Marta i quant fan en total?", "total:integer,euros:number",
   r'''[.despeses_llar[] | select((.pagat_per | ascii_downcase) == "marta")] | {total: length, euros: (map(.euros) | add)}''', {"total": 3, "euros": 155})
ex([DL, FA], "Quant va costar l'aigua que ja hem pagat i quina és la propera factura per pagar?", "euros_aigua:number,propera_factura:string",
   r'''{euros_aigua: (first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("aigua"))) | .euros), propera_factura: ([.factures[] | select((.pagada | not) and .venciment >= "2026-08-28")] | min_by(.venciment) | .proveidor)}''',
   {"euros_aigua": 32, "propera_factura": "Orange"})
ex([], "Quin saldo tenim al compte de la llar?", "saldo:number", None, None)

# ---------------- tool 2: factures pendents ----------------
q = [FA]
ex(q, "Quan venç la factura del gas?", "venciment:date",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "gas")) | {venciment: .venciment}''', {"venciment": "2026-09-03"})
ex(q, "Quant és l'assegurança?", "euros:number",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "assegurança")) | {euros: .euros}''', {"euros": 312})
ex(q, "Qui s'encarrega de pagar el wifi?", "qui:string",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "internet")) | {qui: .qui_la_paga}''', {"qui": "Pere"})
ex(q, "Ja hem pagat l'IBI?", "pagada:boolean",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "ibi")) | {pagada: .pagada}''', {"pagada": True})
ex(q, "Import de la factura de la comunitat de veïns", "euros:number",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "comunitat")) | {euros: .euros}''', {"euros": 90})
ex(q, "Qui paga la factura d'Orange?", "qui:string",
   r'''first(.factures[] | select((.proveidor | ascii_downcase) == "orange")) | {qui: .qui_la_paga}''', {"qui": "Anna"})
ex(q, "Quin dia caduca la d'Aigües de Barcelona?", "dia:date",
   r'''first(.factures[] | select((.proveidor | ascii_downcase) | contains("barcelona"))) | {dia: .venciment}''', {"dia": "2026-08-20"})
ex(q, "Quantes factures hi ha apuntades?", "total:integer",
   r'''{total: (.factures | length)}''', {"total": 10})
ex(q, "Quantes en queden per pagar?", "total:integer",
   r'''{total: ([.factures[] | select(.pagada | not)] | length)}''', {"total": 7})
ex(q, "Quantes en paga en Pere?", "total:integer",
   r'''{total: ([.factures[] | select((.qui_la_paga | ascii_downcase) == "pere")] | length)}''', {"total": 5})
ex(q, "Nombre de factures de llum", "total:integer",
   r'''{total: ([.factures[] | select((.tipus | ascii_downcase) == "llum")] | length)}''', {"total": 2})
ex(q, "Quant ens falta per pagar en total?", "euros:number",
   r'''{euros: (([.factures[] | select(.pagada | not) | .euros] | add) // 0)}''', {"euros": 606.5})
ex(q, "Quant paga l'Anna en total?", "euros:number",
   r'''{euros: (([.factures[] | select((.qui_la_paga | ascii_downcase) == "anna") | .euros] | add) // 0)}''', {"euros": 257.5})
ex(q, "Mitjana d'euros de les factures de mòbil", "euros:number",
   r'''{euros: ([.factures[] | select((.tipus | ascii_downcase) == "mòbil") | .euros] | add / length)}''', {"euros": 20.75})
ex(q, "Total d'euros de les factures ja pagades", "euros:number",
   r'''{euros: (([.factures[] | select(.pagada) | .euros] | add) // 0)}''', {"euros": 297})
ex(q, "Quines factures passen dels 100 euros?", "proveidors:list",
   r'''{proveidors: [.factures[] | select(.euros > 100) | .proveidor]}''', {"proveidors": ["Assegurança Mapfre", "Ajuntament"]})
ex(q, "Què li queda per pagar a en Pere?", "proveidors:list",
   r'''{proveidors: [.factures[] | select((.qui_la_paga | ascii_downcase) == "pere" and (.pagada | not)) | .proveidor]}''',
   {"proveidors": ["Movistar", "Comunitat de veïns", "Assegurança Mapfre", "Vodafone"]})
ex(q, "Proveïdors de les factures ja pagades", "proveidors:list",
   r'''{proveidors: ([.factures[] | select(.pagada) | .proveidor] | unique)}''', {"proveidors": ["Aigües de Barcelona", "Ajuntament", "Endesa"]})
ex(q, "Quins proveïdors tenen factures de mòbil?", "proveidors:list",
   r'''{proveidors: [.factures[] | select((.tipus | ascii_downcase) == "mòbil") | .proveidor]}''', {"proveidors": ["Orange", "Vodafone"]})
ex(q, "Quina és la factura més cara?", "proveidor:string,euros:number",
   r'''.factures | max_by(.euros) | {proveidor: .proveidor, euros: .euros}''', {"proveidor": "Assegurança Mapfre", "euros": 312})
ex(q, "Quina és la propera que vencerà sense estar pagada?", "proveidor:string,venciment:date",
   r'''[.factures[] | select((.pagada | not) and .venciment >= "2026-08-28")] | min_by(.venciment) | {proveidor: .proveidor, venciment: .venciment}''',
   {"proveidor": "Orange", "venciment": "2026-08-28"})
ex(q, "Quina és la factura més antiga que encara no hem pagat?", "proveidor:string,venciment:date",
   r'''[.factures[] | select(.pagada | not)] | min_by(.venciment) | {proveidor: .proveidor, venciment: .venciment}''',
   {"proveidor": "Movistar", "venciment": "2026-08-25"})
ex(q, "Quines factures venen aquesta setmana?", "proveidors:list",
   r'''{proveidors: [.factures[] | select(.venciment >= "2026-08-24" and .venciment <= "2026-08-30") | .proveidor]}''', {"proveidors": ["Movistar", "Orange"]})
ex(q, "Total d'euros de les factures que venen la setmana que ve", "euros:number",
   r'''{euros: (([.factures[] | select(.venciment >= "2026-08-31" and .venciment <= "2026-09-06") | .euros] | add) // 0)}''', {"euros": 213.5})
ex(q, "Quantes factures venen avui?", "total:integer",
   r'''{total: ([.factures[] | select(.venciment == "2026-08-28")] | length)}''', {"total": 1})
ex(q, "Quines factures van vèncer la setmana passada?", "proveidors:list",
   r'''{proveidors: [.factures[] | select(.venciment >= "2026-08-17" and .venciment <= "2026-08-23") | .proveidor]}''', {"proveidors": ["Aigües de Barcelona"]})
ex(q, "Quant val el gas i quan venç?", "euros:number,venciment:date",
   r'''first(.factures[] | select((.tipus | ascii_downcase) == "gas")) | {euros: .euros, venciment: .venciment}''', {"euros": 55, "venciment": "2026-09-03"})
ex(q, "Quantes en falten per pagar i quants euros són?", "total:integer,euros:number",
   r'''[.factures[] | select(.pagada | not)] | {total: length, euros: (map(.euros) | add)}''', {"total": 7, "euros": 606.5})
ex([FA, DL], "Quant va costar el rebut de la llum que ja vam pagar i quant és la factura d'Endesa pendent?", "pagat:number,pendent:number",
   r'''{pagat: (first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("llum"))) | .euros), pendent: (first(.factures[] | select((.tipus | ascii_downcase) == "llum" and (.pagada | not))) | .euros)}''',
   {"pagat": 74, "pendent": 68.5})
ex([], "Quin és l'IBAN d'Endesa?", "iban:string", None, None)

# ---------------- tool 3: préstecs entre amics ----------------
q = [PR]
ex(q, "Quant deu la Mireia a la Laia?", "euros:number",
   r'''first(.prestecs[] | select((.qui_deu | ascii_downcase) == "mireia" and (.a_qui | ascii_downcase) == "laia")) | {euros: .euros}''', {"euros": 35})
ex(q, "Per què va demanar diners en Pau a l'Oriol?", "motiu:string",
   r'''first(.prestecs[] | select((.qui_deu | ascii_downcase) == "pau" and (.a_qui | ascii_downcase) == "oriol")) | {motiu: .motiu}''', {"motiu": "bitllets de tren"})
ex(q, "Quin dia va demanar diners l'Oriol a la Laia?", "dia:date",
   r'''first(.prestecs[] | select((.qui_deu | ascii_downcase) == "oriol" and (.a_qui | ascii_downcase) == "laia")) | {dia: .data}''', {"dia": "2026-08-10"})
ex(q, "Ja ha tornat els diners en Joan a la Mireia?", "retornat:boolean",
   r'''first(.prestecs[] | select((.qui_deu | ascii_downcase) == "joan" and (.a_qui | ascii_downcase) == "mireia")) | {retornat: .retornat}''', {"retornat": False})
ex(q, "De quant és el préstec de la fiança?", "euros:number",
   r'''first(.prestecs[] | select(.motiu | ascii_downcase | contains("fiança"))) | {euros: .euros}''', {"euros": 200})
ex(q, "Qui va deixar els diners dels bitllets de tren?", "qui:string",
   r'''first(.prestecs[] | select(.motiu | ascii_downcase | contains("bitllets"))) | {qui: .a_qui}''', {"qui": "Oriol"})
ex(q, "A qui deu diners en Pau per les pizzes?", "qui:string",
   r'''first(.prestecs[] | select(.motiu | ascii_downcase | contains("pizzes"))) | {qui: .a_qui}''', {"qui": "Mireia"})
ex(q, "Nombre de préstecs apuntats", "total:integer",
   r'''{total: (.prestecs | length)}''', {"total": 10})
ex(q, "Quants encara no s'han tornat?", "total:integer",
   r'''{total: ([.prestecs[] | select(.retornat | not)] | length)}''', {"total": 7})
ex(q, "Quantes vegades ha demanat diners la Laia?", "total:integer",
   r'''{total: ([.prestecs[] | select((.qui_deu | ascii_downcase) == "laia")] | length)}''', {"total": 2})
ex(q, "Quants préstecs ha fet l'Oriol?", "total:integer",
   r'''{total: ([.prestecs[] | select((.a_qui | ascii_downcase) == "oriol")] | length)}''', {"total": 3})
ex(q, "Quant deu en total en Pau?", "euros:number",
   r'''{euros: (([.prestecs[] | select((.qui_deu | ascii_downcase) == "pau" and (.retornat | not)) | .euros] | add) // 0)}''', {"euros": 130})
ex(q, "Total d'euros pendents de tornar", "euros:number",
   r'''{euros: (([.prestecs[] | select(.retornat | not) | .euros] | add) // 0)}''', {"euros": 485})
ex(q, "Quin és l'import mitjà dels préstecs?", "euros:number",
   r'''{euros: ([.prestecs[] | .euros] | add / length)}''', {"euros": 60})
ex(q, "Quant ha deixat la Mireia en total?", "euros:number",
   r'''{euros: (([.prestecs[] | select((.a_qui | ascii_downcase) == "mireia") | .euros] | add) // 0)}''', {"euros": 210})
ex(q, "Qui deu diners a la Laia encara?", "noms:list",
   r'''{noms: [.prestecs[] | select((.a_qui | ascii_downcase) == "laia" and (.retornat | not)) | .qui_deu]}''', {"noms": ["Mireia", "Joan"]})
ex(q, "Motius dels préstecs ja retornats", "motius:list",
   r'''{motius: [.prestecs[] | select(.retornat) | .motiu]}''', {"motius": ["entrades de concert", "taxi", "reparació de la bici"]})
ex(q, "Qui ha deixat més de 100 euros?", "noms:list",
   r'''{noms: [.prestecs[] | select(.euros > 100) | .a_qui]}''', {"noms": ["Oriol", "Mireia"]})
ex(q, "Per què ha demanat diners en Joan?", "motius:list",
   r'''{motius: [.prestecs[] | select((.qui_deu | ascii_downcase) == "joan") | .motiu]}''', {"motius": ["fiança del pis", "gasolina"]})
ex(q, "Quin és el préstec més gran?", "qui_deu:string,a_qui:string,euros:number",
   r'''.prestecs | max_by(.euros) | {qui_deu: .qui_deu, a_qui: .a_qui, euros: .euros}''', {"qui_deu": "Joan", "a_qui": "Mireia", "euros": 200})
ex(q, "Qui és l'últim que ha demanat diners?", "qui:string",
   r'''[.prestecs[] | select(.data <= "2026-08-28")] | max_by(.data) | {qui: .qui_deu}''', {"qui": "Mireia"})
ex(q, "Quin és el préstec més petit que encara no s'ha tornat?", "qui_deu:string,euros:number",
   r'''[.prestecs[] | select(.retornat | not)] | min_by(.euros) | {qui_deu: .qui_deu, euros: .euros}''', {"qui_deu": "Pau", "euros": 10})
ex(q, "Quants diners s'han deixat aquesta setmana?", "euros:number",
   r'''{euros: (([.prestecs[] | select(.data >= "2026-08-24" and .data <= "2026-08-30") | .euros] | add) // 0)}''', {"euros": 95})
ex(q, "Qui va demanar diners ahir?", "qui:string",
   r'''first(.prestecs[] | select(.data == "2026-08-27")) | {qui: .qui_deu}''', {"qui": "Pau"})
ex(q, "Quants préstecs hi ha hagut aquest mes?", "total:integer",
   r'''{total: ([.prestecs[] | select(.data >= "2026-08-01" and .data <= "2026-08-31")] | length)}''', {"total": 8})
ex(q, "Qui ha demanat diners els últims 7 dies?", "noms:list",
   r'''{noms: [.prestecs[] | select(.data >= "2026-08-22" and .data <= "2026-08-28") | .qui_deu]}''', {"noms": ["Laia", "Mireia", "Pau", "Joan"]})
ex(q, "De quant va ser el préstec del taxi i ja s'ha tornat?", "euros:number,retornat:boolean",
   r'''first(.prestecs[] | select(.motiu | ascii_downcase | contains("taxi"))) | {euros: .euros, retornat: .retornat}''', {"euros": 15, "retornat": True})
ex(q, "Quants préstecs falten per tornar i quants euros sumen?", "total:integer,euros:number",
   r'''[.prestecs[] | select(.retornat | not)] | {total: length, euros: (map(.euros) | add)}''', {"total": 7, "euros": 485})
ex([PR, FA], "Quant deu en Pau en total i quant falta per pagar de factures?", "deute_pau:number,factures_pendents:number",
   r'''{deute_pau: (([.prestecs[] | select((.qui_deu | ascii_downcase) == "pau" and (.retornat | not)) | .euros] | add) // 0), factures_pendents: (([.factures[] | select(.pagada | not) | .euros] | add) // 0)}''',
   {"deute_pau": 130, "factures_pendents": 606.5})
ex([], "Quin interès s'ha aplicat al préstec de la Mireia?", "interes:number", None, None)

# ---------------- tool 4: rebuts per a la declaració ----------------
q = [RE]
ex(q, "Quant van costar les ulleres?", "euros:number",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("ulleres"))) | {euros: .euros}''', {"euros": 210})
ex(q, "On vam comprar el portàtil?", "establiment:string",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("portàtil"))) | {establiment: .establiment}''', {"establiment": "FNAC"})
ex(q, "Quan vam fer la donació a la Marató?", "dia:date",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("donació"))) | {dia: .data}''', {"dia": "2026-08-27"})
ex(q, "Es pot desgravar la quota de l'AMPA?", "deduible:boolean",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("ampa"))) | {deduible: .deduible}''', {"deduible": True})
ex(q, "De qui és el rebut del dentista?", "titular:string",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("dentista"))) | {titular: .titular}''', {"titular": "Carme"})
ex(q, "Establiment del rebut dels llibres de text", "establiment:string",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("llibres de text"))) | {establiment: .establiment}''', {"establiment": "Llibreria Ona"})
ex(q, "Qui va pagar la quota del sindicat?", "qui:string",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("sindicat"))) | {qui: .titular}''', {"qui": "Ramon"})
ex(q, "Quants rebuts tenim guardats?", "total:integer",
   r'''{total: (.rebuts | length)}''', {"total": 10})
ex(q, "Quants rebuts es poden desgravar?", "total:integer",
   r'''{total: ([.rebuts[] | select(.deduible)] | length)}''', {"total": 7})
ex(q, "Quants rebuts ha guardat la Carme?", "total:integer",
   r'''{total: ([.rebuts[] | select((.titular | ascii_downcase) == "carme")] | length)}''', {"total": 5})
ex(q, "Nombre de sessions de fisioterapeuta pagades", "total:integer",
   r'''{total: ([.rebuts[] | select(.concepte | ascii_downcase | contains("fisio"))] | length)}''', {"total": 2})
ex(q, "Quant sumen els rebuts deduïbles?", "euros:number",
   r'''{euros: (([.rebuts[] | select(.deduible) | .euros] | add) // 0)}''', {"euros": 515})
ex(q, "Total d'euros pagats per en Ramon", "euros:number",
   r'''{euros: (([.rebuts[] | select((.titular | ascii_downcase) == "ramon") | .euros] | add) // 0)}''', {"euros": 1114})
ex(q, "Import mitjà dels rebuts que no es poden desgravar", "euros:number",
   r'''{euros: ([.rebuts[] | select(.deduible | not) | .euros] | add / length)}''', {"euros": 334})
ex(q, "Quant ha pagat la Carme en coses desgravables?", "euros:number",
   r'''{euros: (([.rebuts[] | select((.titular | ascii_downcase) == "carme" and .deduible) | .euros] | add) // 0)}''', {"euros": 200})
ex(q, "Quins rebuts no es poden desgravar?", "conceptes:list",
   r'''{conceptes: [.rebuts[] | select(.deduible | not) | .concepte]}''', {"conceptes": ["Material escolar", "Portàtil per treballar", "Llibres de text"]})
ex(q, "Què ha pagat la Carme?", "conceptes:list",
   r'''{conceptes: [.rebuts[] | select((.titular | ascii_downcase) == "carme") | .concepte]}''',
   {"conceptes": ["Revisió dentista", "Material escolar", "Donació a la Marató", "Llibres de text", "Quota de l'AMPA"]})
ex(q, "Conceptes dels rebuts de més de 100 euros", "conceptes:list",
   r'''{conceptes: [.rebuts[] | select(.euros > 100) | .concepte]}''', {"conceptes": ["Revisió dentista", "Ulleres noves", "Portàtil per treballar", "Llibres de text"]})
ex(q, "En quins llocs hem pagat menys de 50 euros en coses desgravables?", "establiments:list",
   r'''{establiments: ([.rebuts[] | select(.deduible and .euros < 50) | .establiment] | unique)}''',
   {"establiments": ["AMPA Escola Sant Jordi", "Fisio Laietana", "Sindicat CCOO"]})
ex(q, "Quin és el rebut més car?", "concepte:string,euros:number",
   r'''.rebuts | max_by(.euros) | {concepte: .concepte, euros: .euros}''', {"concepte": "Portàtil per treballar", "euros": 799})
ex(q, "Quin va ser l'últim rebut que vam guardar?", "concepte:string,data:date",
   r'''[.rebuts[] | select(.data <= "2026-08-28")] | max_by(.data) | {concepte: .concepte, data: .data}''', {"concepte": "Fisioterapeuta", "data": "2026-08-28"})
ex(q, "Quin és el rebut desgravable més barat?", "concepte:string,euros:number",
   r'''[.rebuts[] | select(.deduible)] | min_by(.euros) | {concepte: .concepte, euros: .euros}''', {"concepte": "Quota del sindicat", "euros": 15})
ex(q, "Quants euros hem pagat aquesta setmana en rebuts?", "euros:number",
   r'''{euros: (([.rebuts[] | select(.data >= "2026-08-24" and .data <= "2026-08-30") | .euros] | add) // 0)}''', {"euros": 159.5})
ex(q, "Què vam guardar ahir?", "conceptes:list",
   r'''{conceptes: [.rebuts[] | select(.data == "2026-08-27") | .concepte]}''', {"conceptes": ["Donació a la Marató"]})
ex(q, "Quants rebuts són d'aquest mes?", "total:integer",
   r'''{total: ([.rebuts[] | select(.data >= "2026-08-01" and .data <= "2026-08-31")] | length)}''', {"total": 8})
ex(q, "Total d'euros dels rebuts de la setmana passada", "euros:number",
   r'''{euros: (([.rebuts[] | select(.data >= "2026-08-17" and .data <= "2026-08-23") | .euros] | add) // 0)}''', {"euros": 183.5})
ex(q, "Quant van costar les ulleres i on les vam comprar?", "euros:number,establiment:string",
   r'''first(.rebuts[] | select(.concepte | ascii_downcase | contains("ulleres"))) | {euros: .euros, establiment: .establiment}''', {"euros": 210, "establiment": "Òptica Mataró"})
ex(q, "Quants rebuts deduïbles hi ha i quant sumen?", "total:integer,euros:number",
   r'''[.rebuts[] | select(.deduible)] | {total: length, euros: (map(.euros) | add)}''', {"total": 7, "euros": 515})
ex([RE, FA], "Quant sumen els rebuts de la Carme i quant ens falta per pagar de factures?", "rebuts_carme:number,factures_pendents:number",
   r'''{rebuts_carme: (([.rebuts[] | select((.titular | ascii_downcase) == "carme") | .euros] | add) // 0), factures_pendents: (([.factures[] | select(.pagada | not) | .euros] | add) // 0)}''',
   {"rebuts_carme": 403, "factures_pendents": 606.5})
ex([], "Quin percentatge de la declaració ens tornaran?", "percentatge:number", None, None)

# ---------------- tool 5: paga setmanal ----------------
q = [PA]
ex(q, "Quant va rebre la Bruna per posar la taula?", "euros:number",
   r'''first(.pagues[] | select(.motiu | ascii_downcase | contains("taula"))) | {euros: .euros}''', {"euros": 2.5})
ex(q, "Quan va cobrar l'Arnau per rentar el cotxe?", "dia:date",
   r'''first(.pagues[] | select(.motiu | ascii_downcase | contains("cotxe"))) | {dia: .data}''', {"dia": "2026-08-25"})
ex(q, "Per què va rebre diners la Jana el 9 d'agost?", "motiu:string",
   r'''first(.pagues[] | select((.fill | ascii_downcase) == "jana" and .data == "2026-08-09")) | {motiu: .motiu}''', {"motiu": "Aniversari de l'àvia"})
ex(q, "La Bruna ja ha cobrat la paga d'avui?", "cobrada:boolean",
   r'''first(.pagues[] | select((.fill | ascii_downcase) == "bruna" and .data == "2026-08-28")) | {cobrada: .cobrada}''', {"cobrada": False})
ex(q, "Quant va cobrar la Jana per regar les plantes?", "euros:number",
   r'''first(.pagues[] | select(.motiu | ascii_downcase | contains("regar"))) | {euros: .euros}''', {"euros": 6})
ex(q, "Import de la paga setmanal de la Jana", "euros:number",
   r'''first(.pagues[] | select((.fill | ascii_downcase) == "jana" and (.motiu | ascii_downcase | contains("paga setmanal")))) | {euros: .euros}''', {"euros": 8})
ex(q, "Qui va rebre diners pel seu aniversari?", "fill:string",
   r'''first(.pagues[] | select(.motiu | ascii_downcase | contains("aniversari"))) | {fill: .fill}''', {"fill": "Jana"})
ex(q, "Quants moviments hi ha apuntats?", "total:integer",
   r'''{total: (.pagues | length)}''', {"total": 11})
ex(q, "Quantes vegades ha cobrat la paga l'Arnau?", "total:integer",
   r'''{total: ([.pagues[] | select((.fill | ascii_downcase) == "arnau" and (.motiu | ascii_downcase | contains("paga setmanal")))] | length)}''', {"total": 3})
ex(q, "Quants pagaments encara no s'han cobrat?", "total:integer",
   r'''{total: ([.pagues[] | select(.cobrada | not)] | length)}''', {"total": 2})
ex(q, "Nombre de pagues setmanals fetes", "total:integer",
   r'''{total: ([.pagues[] | select(.motiu | ascii_downcase | contains("paga setmanal"))] | length)}''', {"total": 7})
ex(q, "Quants diners ha rebut l'Arnau en total?", "euros:number",
   r'''{euros: (([.pagues[] | select((.fill | ascii_downcase) == "arnau") | .euros] | add) // 0)}''', {"euros": 25})
ex(q, "Quant ha cobrat la Jana?", "euros:number",
   r'''{euros: (([.pagues[] | select((.fill | ascii_downcase) == "jana") | .euros] | add) // 0)}''', {"euros": 37})
ex(q, "Mitjana d'euros per cobrament de l'Arnau", "euros:number",
   r'''{euros: ([.pagues[] | select((.fill | ascii_downcase) == "arnau") | .euros] | add / length)}''', {"euros": 6.25})
ex(q, "Total d'euros pendents de cobrar", "euros:number",
   r'''{euros: (([.pagues[] | select(.cobrada | not) | .euros] | add) // 0)}''', {"euros": 5.5})
ex(q, "Per quines coses ha rebut diners la Jana?", "motius:list",
   r'''{motius: ([.pagues[] | select((.fill | ascii_downcase) == "jana") | .motiu] | unique)}''', {"motius": ["Aniversari de l'àvia", "Paga setmanal", "Regar les plantes"]})
ex(q, "Qui té diners per cobrar encara?", "fills:list",
   r'''{fills: ([.pagues[] | select(.cobrada | not) | .fill] | unique)}''', {"fills": ["Bruna"]})
ex(q, "Motius dels pagaments de més de 9 euros", "motius:list",
   r'''{motius: [.pagues[] | select(.euros > 9) | .motiu]}''', {"motius": ["Ajudar a rentar el cotxe", "Aniversari de l'àvia"]})
ex(q, "Quins dies ha cobrat l'Arnau?", "dies:list",
   r'''{dies: [.pagues[] | select((.fill | ascii_downcase) == "arnau") | .data]}''', {"dies": ["2026-08-28", "2026-08-21", "2026-08-25", "2026-08-14"]})
ex(q, "Quin és el cobrament més gran?", "fill:string,euros:number,motiu:string",
   r'''.pagues | max_by(.euros) | {fill: .fill, euros: .euros, motiu: .motiu}''', {"fill": "Jana", "euros": 15, "motiu": "Aniversari de l'àvia"})
ex(q, "Quin va ser l'últim cobrament de l'Arnau?", "motiu:string,data:date",
   r'''[.pagues[] | select((.fill | ascii_downcase) == "arnau" and .data <= "2026-08-28")] | max_by(.data) | {motiu: .motiu, data: .data}''', {"motiu": "Paga setmanal", "data": "2026-08-28"})
ex(q, "Quin és el pagament més petit?", "fill:string,euros:number",
   r'''.pagues | min_by(.euros) | {fill: .fill, euros: .euros}''', {"fill": "Bruna", "euros": 2.5})
ex(q, "Quants euros s'han repartit avui?", "euros:number",
   r'''{euros: (([.pagues[] | select(.data == "2026-08-28") | .euros] | add) // 0)}''', {"euros": 16})
ex(q, "Quant va rebre la Jana la setmana passada?", "euros:number",
   r'''{euros: (([.pagues[] | select((.fill | ascii_downcase) == "jana" and .data >= "2026-08-17" and .data <= "2026-08-23") | .euros] | add) // 0)}''', {"euros": 14})
ex(q, "Nombre de moviments d'aquesta setmana", "total:integer",
   r'''{total: ([.pagues[] | select(.data >= "2026-08-24" and .data <= "2026-08-30")] | length)}''', {"total": 5})
ex(q, "Qui ha cobrat els últims 7 dies?", "fills:list",
   r'''{fills: ([.pagues[] | select(.data >= "2026-08-22" and .data <= "2026-08-28") | .fill] | unique)}''', {"fills": ["Arnau", "Bruna", "Jana"]})
ex(q, "Quant va cobrar la Bruna per posar la taula i ja ho ha cobrat?", "euros:number,cobrada:boolean",
   r'''first(.pagues[] | select(.motiu | ascii_downcase | contains("taula"))) | {euros: .euros, cobrada: .cobrada}''', {"euros": 2.5, "cobrada": False})
ex(q, "Quants cobraments té l'Arnau i quant sumen?", "total:integer,euros:number",
   r'''[.pagues[] | select((.fill | ascii_downcase) == "arnau")] | {total: length, euros: (map(.euros) | add)}''', {"total": 4, "euros": 25})
ex([PA, DL], "Quant ha rebut en total l'Arnau i quant va costar el gimnàs dels nens?", "rebut_arnau:number,gimnas:number",
   r'''{rebut_arnau: (([.pagues[] | select((.fill | ascii_downcase) == "arnau") | .euros] | add) // 0), gimnas: (first(.despeses_llar[] | select(.concepte | ascii_downcase | contains("gimnàs"))) | .euros)}''',
   {"rebut_arnau": 25, "gimnas": 45})
ex([], "Quants diners ha estalviat la Jana per a la bicicleta?", "estalviat:number", None, None)

# ---------------- tool 6: club d'inversió ----------------
q = [AP]
ex(q, "Quant va aportar l'Aina el 24 d'agost?", "euros:number",
   r'''first(.aportacions[] | select((.soci | ascii_downcase) == "aina" and .data == "2026-08-24")) | {euros: .euros}''', {"euros": 100})
ex([IN], "Qui va proposar comprar Inditex?", "qui:string",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("inditex"))) | {qui: .proposat_per}''', {"qui": "Ferran"})
ex([IN], "Quant vam pagar pels bons del tresor?", "euros:number",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("bons del tresor"))) | {euros: .euros}''', {"euros": 300})
ex([IN], "Quin dia vam comprar el fons de l'S&P 500?", "dia:date",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("s&p"))) | {dia: .data_compra}''', {"dia": "2026-08-28"})
ex([IN], "Tipus de la inversió de Banc Sabadell", "tipus:string",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("sabadell"))) | {tipus: .tipus}''', {"tipus": "accions"})
ex(q, "Com va pagar la Sílvia l'aportació d'agost?", "metode:string",
   r'''first(.aportacions[] | select((.soci | ascii_downcase) == "sílvia" and .data >= "2026-08-01")) | {metode: .metode}''', {"metode": "bizum"})
ex([IN], "Qui va proposar l'acció de Telefónica?", "qui:string",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("telefónica"))) | {qui: .proposat_per}''', {"qui": "Marc"})
ex([IN], "Quantes inversions hem fet?", "total:integer",
   r'''{total: (.inversions | length)}''', {"total": 8})
ex(q, "Nombre d'aportacions registrades", "total:integer",
   r'''{total: (.aportacions | length)}''', {"total": 9})
ex([IN], "Quantes accions tenim?", "total:integer",
   r'''{total: ([.inversions[] | select(.tipus == "accions")] | length)}''', {"total": 3})
ex(q, "Quantes vegades ha aportat en Ferran?", "total:integer",
   r'''{total: ([.aportacions[] | select((.soci | ascii_downcase) == "ferran")] | length)}''', {"total": 3})
ex([IN], "Quant hem invertit en total?", "euros:number",
   r'''{euros: (([.inversions[] | .euros] | add) // 0)}''', {"euros": 2600.5})
ex(q, "Quant ha aportat la Sílvia en total?", "euros:number",
   r'''{euros: (([.aportacions[] | select((.soci | ascii_downcase) == "sílvia") | .euros] | add) // 0)}''', {"euros": 400})
ex(q, "Quina és l'aportació mitjana?", "euros:number",
   r'''{euros: ([.aportacions[] | .euros] | add / length)}''', {"euros": 150})
ex([IN], "Total d'euros invertits en fons", "euros:number",
   r'''{euros: (([.inversions[] | select(.tipus == "fons") | .euros] | add) // 0)}''', {"euros": 1350})
ex(q, "Quins socis han pagat per bizum?", "socis:list",
   r'''{socis: ([.aportacions[] | select(.metode == "bizum") | .soci] | unique)}''', {"socis": ["Aina", "Ferran", "Sílvia"]})
ex([IN], "Quines inversions són de renda fixa?", "actius:list",
   r'''{actius: [.inversions[] | select(.tipus == "renda fixa") | .actiu]}''', {"actius": ["Bons del Tresor", "Lletres del Tresor"]})
ex([IN], "Què ha proposat en Marc?", "actius:list",
   r'''{actius: [.inversions[] | select((.proposat_per | ascii_downcase) == "marc") | .actiu]}''', {"actius": ["Fons indexat MSCI World", "Acció de Telefónica"]})
ex([IN], "Inversions que han costat més de 400 euros", "actius:list",
   r'''{actius: [.inversions[] | select(.euros > 400) | .actiu]}''', {"actius": ["Fons indexat MSCI World", "Acció d'Inditex", "Fons indexat S&P 500"]})
ex([IN], "Quina és la inversió més gran?", "actiu:string,euros:number",
   r'''.inversions | max_by(.euros) | {actiu: .actiu, euros: .euros}''', {"actiu": "Fons indexat MSCI World", "euros": 600})
ex([IN], "Quina va ser l'última inversió?", "actiu:string,proposat_per:string",
   r'''[.inversions[] | select(.data_compra <= "2026-08-28")] | max_by(.data_compra) | {actiu: .actiu, proposat_per: .proposat_per}''', {"actiu": "Fons indexat S&P 500", "proposat_per": "Ferran"})
ex(q, "Qui ha fet l'aportació més petita?", "soci:string,euros:number",
   r'''.aportacions | min_by(.euros) | {soci: .soci, euros: .euros}''', {"soci": "Ferran", "euros": 50})
ex(q, "Quant s'ha aportat aquest mes?", "euros:number",
   r'''{euros: (([.aportacions[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0)}''', {"euros": 700})
ex([IN], "Actius comprats aquesta setmana", "actius:list",
   r'''{actius: [.inversions[] | select(.data_compra >= "2026-08-24" and .data_compra <= "2026-08-30") | .actiu]}''', {"actius": ["Acció de Banc Sabadell", "Fons indexat S&P 500"]})
ex(q, "Nombre d'aportacions dels últims 7 dies", "total:integer",
   r'''{total: ([.aportacions[] | select(.data >= "2026-08-22" and .data <= "2026-08-28")] | length)}''', {"total": 2})
ex([IN], "Quant vam invertir la setmana passada?", "euros:number",
   r'''{euros: (([.inversions[] | select(.data_compra >= "2026-08-17" and .data_compra <= "2026-08-23") | .euros] | add) // 0)}''', {"euros": 450})
ex([IN], "Quant vam pagar per l'acció d'Inditex i quan la vam comprar?", "euros:number,data:date",
   r'''first(.inversions[] | select(.actiu | ascii_downcase | contains("inditex"))) | {euros: .euros, data: .data_compra}''', {"euros": 420, "data": "2026-07-24"})
ex(q, "Quantes aportacions ha fet l'Aina i quant sumen?", "total:integer,euros:number",
   r'''[.aportacions[] | select((.soci | ascii_downcase) == "aina")] | {total: length, euros: (map(.euros) | add)}''', {"total": 2, "euros": 200})
ex([AP, DL], "Quant hem aportat al club aquest mes i quant hem gastat a la llar aquest mes?", "aportat:number,gastat:number",
   r'''{aportat: (([.aportacions[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0), gastat: (([.despeses_llar[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .euros] | add) // 0)}''',
   {"aportat": 700, "gastat": 1329.5})
ex([], "Quin rendiment té el fons indexat?", "rendiment:number", None, None)

# ---------------- verification ----------------
def close(a, b):
    if isinstance(a, float) or isinstance(b, float):
        return isinstance(a, (int, float)) and isinstance(b, (int, float)) and abs(a - b) < 1e-9
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(close(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(close(x, y) for x, y in zip(a, b))
    return a == b


TYPES = {"string": str, "number": (int, float), "integer": int, "boolean": bool, "array": list}
kept, dropped = [], []
for i, e in enumerate(EX):
    exp = e.pop("_exp")
    if e["filter"] is None:
        kept.append(e)
        continue
    inp = {n: DATA[n] for n in e["queries"]}
    p = subprocess.run(["jq", "-c", e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    why = None
    if p.returncode != 0:
        why = "jq error: " + p.stderr.strip()
    else:
        out = json.loads(p.stdout)
        props = e["schema"]["properties"]
        if not isinstance(out, dict) or set(out) != set(props):
            why = f"keys {out}"
        elif any(v is None for v in out.values()):
            why = f"null {out}"
        else:
            for k, v in out.items():
                t = props[k]["type"]
                if not isinstance(v, TYPES[t]) or (t != "boolean" and isinstance(v, bool)):
                    why = f"type {k}={v}"
        if why is None and not close(out, exp):
            why = f"MISMATCH got {out} expected {exp}"
    if why:
        dropped.append((i, e["question"], why))
        print("DROP", i, e["question"], why)
    else:
        kept.append(e)

tools = [
    ("Pressupost de la llar", [(DL, "Retorna les despeses de la llar, amb el concepte, la categoria, els euros, la data i qui les ha pagat.")]),
    ("Factures pendents", [(FA, "Retorna les factures de la casa, amb el proveïdor, el tipus, els euros, la data de venciment, si ja està pagada i qui la paga.")]),
    ("Préstecs entre amics", [(PR, "Retorna els préstecs entre amics, amb qui deu els diners, a qui, els euros, la data, si ja s'han tornat i el motiu.")]),
    ("Rebuts per a la declaració", [(RE, "Retorna els rebuts guardats per a la declaració de la renda, amb el concepte, l'establiment, els euros, la data, si es poden desgravar i de qui són.")]),
    ("Paga setmanal", [(PA, "Retorna els diners que han rebut els fills, amb el nom del fill, els euros, la data, el motiu i si ja ho ha cobrat.")]),
    ("Club d'inversió", [
        (AP, "Retorna les aportacions dels socis del club, amb el soci, els euros, la data i el mètode de pagament."),
        (IN, "Retorna les inversions fetes pel club, amb l'actiu, el tipus, els euros, la data de compra i qui l'ha proposada."),
    ]),
]
out = {"date": DATE,
       "tools": [{"name": n, "queries": [{"name": qn, "description": d, "records": DATA[qn]} for qn, d in qs]} for n, qs in tools],
       "examples": kept}
json.dump(out, open(OUT, "w"), ensure_ascii=False, indent=1)
print(f"done {len(kept)} dropped {len(dropped)}")
