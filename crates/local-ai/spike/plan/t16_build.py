import json, subprocess, sys

OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t16.json"
TODAY = "2027-02-25"
TOMORROW = "2027-02-26"


def rec(keys, rows):
    return [dict(zip(keys, r)) for r in rows]


def sch(spec):
    props = {}
    for k, v in spec.items():
        if v == "date":
            props[k] = {"type": "string", "description": "AAAA-MM-DD"}
        elif v == "list":
            props[k] = {"type": "array", "items": {"type": "string"}}
        else:
            props[k] = {"type": v}
    return {"type": "object", "properties": props, "required": list(spec)}


QUERIES = {}
TOOLS = []
EXAMPLES = []


def tool(name, qname, desc, keys, rows):
    QUERIES[qname] = rec(keys, rows)
    TOOLS.append({"name": name, "queries": [{"name": qname, "description": desc, "records": QUERIES[qname]}]})


def ex(qname, question, spec, f, queries=None):
    if f is None:
        EXAMPLES.append({"question": question, "schema": sch(spec), "queries": [], "filter": None})
        return
    EXAMPLES.append({"question": question, "schema": sch(spec),
                     "queries": queries or [qname], "filter": f.replace("@", qname)})


# ---------------- 1. sessions d'estudi
Q = "sessions_estudi"
tool("Grup d'estudi", Q,
     "Torna les sessions d'estudi del grup, amb l'assignatura, el dia, el lloc, qui porta els apunts, les hores que duren i la llista d'assistents.",
     ["assignatura", "dia", "lloc", "qui_porta_apunts", "hores", "assistents"],
     [
         ["Estadística", "2027-01-19", "Biblioteca Jaume Fuster", "Marta", 2, ["Marta", "Pau", "Laia"]],
         ["Càlcul", "2027-01-22", "Aula 3B", "Pau", 3, ["Pau", "Joan", "Núria", "Laia"]],
         ["Estadística", "2027-01-28", "Biblioteca Jaume Fuster", "Laia", 2, ["Laia", "Marta"]],
         ["Física", "2027-02-03", "Cafeteria de la facultat", "Joan", 1, ["Joan", "Pau", "Núria"]],
         ["Càlcul", "2027-02-09", "Aula 3B", "Núria", 3, ["Núria", "Marta", "Pau", "Joan"]],
         ["Programació", "2027-02-16", "Sala d'estudi Can Baró", "Marta", 4, ["Marta", "Laia", "Joan"]],
         ["Física", "2027-02-22", "Biblioteca Jaume Fuster", "Pau", 2, ["Pau", "Núria"]],
         ["Estadística", "2027-02-25", "Aula 3B", "Marta", 2, ["Marta", "Pau", "Núria", "Laia"]],
         ["Programació", "2027-03-02", "Sala d'estudi Can Baró", "Joan", 3, ["Joan", "Laia", "Pau"]],
         ["Càlcul", "2027-03-10", "Biblioteca Jaume Fuster", "Laia", 3, ["Laia", "Núria"]],
     ])
a = lambda n: f'(.assignatura | ascii_downcase) == "{n}"'
ex(Q, "On és la sessió de programació del 2 de març?", {"lloc": "string"},
   f'first(.@[] | select({a("programació")} and .dia == "2027-03-02")) | {{lloc: .lloc}}')
ex(Q, "Qui porta els apunts de física el 22 de febrer?", {"persona": "string"},
   f'first(.@[] | select({a("física")} and .dia == "2027-02-22")) | {{persona: .qui_porta_apunts}}')
ex(Q, "Quantes hores dura la sessió de càlcul del 9 de febrer?", {"hores": "number"},
   f'first(.@[] | select({a("càlcul")} and .dia == "2027-02-09")) | {{hores: .hores}}')
ex(Q, "Qui va venir a la sessió d'estadística del 28 de gener?", {"assistents": "list"},
   f'first(.@[] | select({a("estadística")} and .dia == "2027-01-28")) | {{assistents: .assistents}}')
ex(Q, "Quan és la sessió de programació que porta en Joan?", {"dia": "date"},
   f'first(.@[] | select({a("programació")} and (.qui_porta_apunts | ascii_downcase) == "joan")) | {{dia: .dia}}')
ex(Q, "On es fa la sessió de càlcul que porta la Núria?", {"lloc": "string"},
   f'first(.@[] | select({a("càlcul")} and (.qui_porta_apunts | ascii_downcase) == "núria")) | {{lloc: .lloc}}')
ex(Q, "De què va la sessió del 3 de febrer?", {"assignatura": "string"},
   'first(.@[] | select(.dia == "2027-02-03")) | {assignatura: .assignatura}')
ex(Q, "Quantes sessions d'estadística tenim?", {"total": "integer"},
   f'{{total: ([.@[] | select({a("estadística")})] | length)}}')
ex(Q, "Quantes sessions hi ha apuntades?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quantes sessions són a la biblioteca?", {"total": "integer"},
   '{total: ([.@[] | select(.lloc | ascii_downcase | contains("biblioteca"))] | length)}')
ex(Q, "A quantes sessions ha vingut la Laia?", {"total": "integer"},
   '{total: ([.@[] | select(any(.assistents[]; ascii_downcase == "laia"))] | length)}')
ex(Q, "Quantes hores d'estudi fem en total?", {"hores": "number"},
   '{hores: (([.@[] | .hores] | add) // 0)}')
ex(Q, "Quantes hores de càlcul tenim programades?", {"hores": "number"},
   f'{{hores: (([.@[] | select({a("càlcul")}) | .hores] | add) // 0)}}')
ex(Q, "Quant duren de mitjana les sessions?", {"hores_mitjanes": "number"},
   '{hores_mitjanes: ([.@[] | .hores] | add / length)}')
ex(Q, "Quant dura de mitjana una sessió d'estadística?", {"hores_mitjanes": "number"},
   f'{{hores_mitjanes: ([.@[] | select({a("estadística")}) | .hores] | add / length)}}')
ex(Q, "Quins dies hi ha sessió de física?", {"dies": "list"},
   f'{{dies: [.@[] | select({a("física")}) | .dia]}}')
ex(Q, "Quines assignatures treballem a l'Aula 3B?", {"assignatures": "list"},
   '{assignatures: ([.@[] | select(.lloc | ascii_downcase | contains("aula 3b")) | .assignatura] | unique)}')
ex(Q, "Qui ha portat els apunts en sessions de més de dues hores?", {"persones": "list"},
   '{persones: ([.@[] | select(.hores > 2) | .qui_porta_apunts] | unique)}')
ex(Q, "Quins dies de gener vam quedar per estudiar?", {"dies": "list"},
   '{dies: [.@[] | select(.dia >= "2027-01-01" and .dia <= "2027-01-31") | .dia]}')
ex(Q, "Quina és la sessió més llarga?", {"assignatura": "string", "hores": "number"},
   '.@ | max_by(.hores) | {assignatura: .assignatura, hores: .hores}')
ex(Q, "Quan és la propera sessió d'estudi?", {"assignatura": "string", "dia": "date"},
   f'[.@[] | select(.dia >= "{TODAY}")] | min_by(.dia) | {{assignatura: .assignatura, dia: .dia}}')
ex(Q, "Quina va ser l'última sessió de física?", {"dia": "date"},
   f'[.@[] | select({a("física")} and .dia <= "{TODAY}")] | max_by(.dia) | {{dia: .dia}}')
ex(Q, "Quines sessions tenim aquesta setmana?", {"assignatures": "list"},
   '{assignatures: [.@[] | select(.dia >= "2027-02-22" and .dia <= "2027-02-28") | .assignatura]}')
ex(Q, "Quantes sessions vam fer la setmana passada?", {"total": "integer"},
   '{total: ([.@[] | select(.dia >= "2027-02-15" and .dia <= "2027-02-21")] | length)}')
ex(Q, "Quantes hores d'estudi tenim aquest mes?", {"hores": "number"},
   '{hores: (([.@[] | select(.dia >= "2027-02-01" and .dia <= "2027-02-28") | .hores] | add) // 0)}')
ex(Q, "On és la sessió d'avui?", {"lloc": "string"},
   f'first(.@[] | select(.dia == "{TODAY}")) | {{lloc: .lloc}}')
ex(Q, "Quina assignatura toca avui i qui porta els apunts?", {"assignatura": "string", "persona": "string"},
   f'first(.@[] | select(.dia == "{TODAY}")) | {{assignatura: .assignatura, persona: .qui_porta_apunts}}')
ex(Q, "Quantes sessions hi ha i quantes hores sumen?", {"total": "integer", "hores": "number"},
   '{total: (.@ | length), hores: (([.@[] | .hores] | add) // 0)}')
ex(Q, "Quan és la propera sessió d'estudi i què he de lliurar de la tesi demà?", {"dia": "date", "capitol": "string"},
   f'{{dia: ([.sessions_estudi[] | select(.dia >= "{TODAY}")] | min_by(.dia) | .dia), capitol: (first(.capitols_tesi[] | select(.data_limit == "{TOMORROW}")) | .capitol)}}',
   ["sessions_estudi", "capitols_tesi"])
ex(Q, "Quin és el wifi de la biblioteca?", {"contrasenya": "string"}, None)

# ---------------- 2. tesi
Q = "capitols_tesi"
tool("Progrés de la tesi", Q,
     "Torna els capítols de la tesi, amb l'estat, les paraules escrites, la data límit d'entrega i qui el revisa.",
     ["capitol", "estat", "paraules", "data_limit", "qui_revisa"],
     [
         ["Introducció", "revisat", 3200, "2027-01-20", "Dra. Ferrer"],
         ["Marc teòric", "revisat", 9800, "2027-02-01", "Dra. Ferrer"],
         ["Metodologia", "revisat", 5400, "2027-02-10", "Dr. Vidal"],
         ["Resultats del camp", "en curs", 7100, "2027-02-26", "Dr. Vidal"],
         ["Anàlisi estadística", "en curs", 4300, "2027-03-05", "Dra. Ferrer"],
         ["Discussió", "pendent", 0, "2027-03-20", "Dra. Ferrer"],
         ["Conclusions", "pendent", 0, "2027-03-30", "Dr. Vidal"],
         ["Bibliografia", "en curs", 2100, "2027-04-03", "Dra. Ferrer"],
         ["Annexos", "pendent", 0, "2027-04-05", "Dr. Vidal"],
     ])
c = lambda n: f'(.capitol | ascii_downcase) == "{n}"'
ex(Q, "Quantes paraules té el marc teòric?", {"paraules": "integer"},
   f'first(.@[] | select({c("marc teòric")})) | {{paraules: .paraules}}')
ex(Q, "Quan he d'entregar la metodologia?", {"data": "date"},
   f'first(.@[] | select({c("metodologia")})) | {{data: .data_limit}}')
ex(Q, "Com va la discussió?", {"estat": "string"},
   f'first(.@[] | select({c("discussió")})) | {{estat: .estat}}')
ex(Q, "Qui revisa els resultats del camp?", {"persona": "string"},
   f'first(.@[] | select({c("resultats del camp")})) | {{persona: .qui_revisa}}')
ex(Q, "Per quin dia he de tenir les conclusions?", {"data": "date"},
   f'first(.@[] | select({c("conclusions")})) | {{data: .data_limit}}')
ex(Q, "Quantes paraules porto de la bibliografia?", {"paraules": "integer"},
   f'first(.@[] | select({c("bibliografia")})) | {{paraules: .paraules}}')
ex(Q, "L'anàlisi estadística ja està revisada?", {"revisada": "boolean"},
   f'first(.@[] | select({c("anàlisi estadística")})) | {{revisada: (.estat == "revisat")}}')
ex(Q, "Quants capítols té la tesi?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quants capítols estan revisats?", {"total": "integer"},
   '{total: ([.@[] | select(.estat == "revisat")] | length)}')
ex(Q, "Quants capítols ha de revisar la Ferrer?", {"total": "integer"},
   '{total: ([.@[] | select(.qui_revisa | ascii_downcase | contains("ferrer"))] | length)}')
ex(Q, "Quants capítols em falta començar?", {"total": "integer"},
   '{total: ([.@[] | select(.estat == "pendent")] | length)}')
ex(Q, "Quantes paraules duc escrites en total?", {"paraules": "integer"},
   '{paraules: (([.@[] | .paraules] | add) // 0)}')
ex(Q, "Quantes paraules sumen els capítols revisats?", {"paraules": "integer"},
   '{paraules: (([.@[] | select(.estat == "revisat") | .paraules] | add) // 0)}')
ex(Q, "Quantes paraules tenen de mitjana els capítols de la Dra. Ferrer?", {"paraules_mitjanes": "number"},
   '{paraules_mitjanes: ([.@[] | select(.qui_revisa | ascii_downcase | contains("ferrer")) | .paraules] | add / length)}')
ex(Q, "Quantes paraules sumen els capítols que revisa el Dr. Vidal?", {"paraules": "integer"},
   '{paraules: (([.@[] | select(.qui_revisa | ascii_downcase | contains("vidal")) | .paraules] | add) // 0)}')
ex(Q, "Quins capítols estan pendents?", {"capitols": "list"},
   '{capitols: [.@[] | select(.estat == "pendent") | .capitol]}')
ex(Q, "Quins capítols tinc en curs?", {"capitols": "list"},
   '{capitols: [.@[] | select(.estat == "en curs") | .capitol]}')
ex(Q, "Quins capítols del Dr. Vidal tenen més de 5000 paraules?", {"capitols": "list"},
   '{capitols: [.@[] | select(.qui_revisa | ascii_downcase | contains("vidal")) | select(.paraules > 5000) | .capitol]}')
ex(Q, "Quins capítols s'han d'entregar abans de març?", {"capitols": "list"},
   '{capitols: [.@[] | select(.data_limit <= "2027-02-28") | .capitol]}')
ex(Q, "Quin és el capítol més llarg?", {"capitol": "string", "paraules": "integer"},
   '.@ | max_by(.paraules) | {capitol: .capitol, paraules: .paraules}')
ex(Q, "Quin és el proper termini?", {"capitol": "string", "data": "date"},
   f'[.@[] | select(.data_limit >= "{TODAY}")] | min_by(.data_limit) | {{capitol: .capitol, data: .data_limit}}')
ex(Q, "Quin ha estat l'últim termini que ha vençut?", {"capitol": "string", "data": "date"},
   f'[.@[] | select(.data_limit <= "{TODAY}")] | max_by(.data_limit) | {{capitol: .capitol, data: .data_limit}}')
ex(Q, "Quins capítols s'han de lliurar aquesta setmana?", {"capitols": "list"},
   '{capitols: [.@[] | select(.data_limit >= "2027-02-22" and .data_limit <= "2027-02-28") | .capitol]}')
ex(Q, "Quants capítols venç la setmana que ve?", {"total": "integer"},
   '{total: ([.@[] | select(.data_limit >= "2027-03-01" and .data_limit <= "2027-03-07")] | length)}')
ex(Q, "Quantes paraules sumen els capítols amb termini aquest mes?", {"paraules": "integer"},
   '{paraules: (([.@[] | select(.data_limit >= "2027-02-01" and .data_limit <= "2027-02-28") | .paraules] | add) // 0)}')
ex(Q, "Què he de lliurar demà?", {"capitol": "string"},
   f'first(.@[] | select(.data_limit == "{TOMORROW}")) | {{capitol: .capitol}}')
ex(Q, "Quants capítols estan revisats i quantes paraules sumen?", {"total": "integer", "paraules": "integer"},
   '{total: ([.@[] | select(.estat == "revisat")] | length), paraules: (([.@[] | select(.estat == "revisat") | .paraules] | add) // 0)}')
ex(Q, "Quan s'ha d'entregar el marc teòric i qui el revisa?", {"data": "date", "persona": "string"},
   f'first(.@[] | select({c("marc teòric")})) | {{data: .data_limit, persona: .qui_revisa}}')
ex(Q, "Què he de lliurar demà i quina xerrada hi ha avui?", {"capitol": "string", "xerrada": "string"},
   f'{{capitol: (first(.capitols_tesi[] | select(.data_limit == "{TOMORROW}")) | .capitol), xerrada: (first(.xerrades_congres[] | select(.dia == "{TODAY}")) | .titol)}}',
   ["capitols_tesi", "xerrades_congres"])
ex(Q, "Quantes vegades he canviat el títol de la tesi?", {"total": "integer"}, None)

# ---------------- 3. xerrades
Q = "xerrades_congres"
tool("Xerrades del congrés", Q,
     "Torna les xerrades del congrés, amb el títol, qui les fa, el dia, la sala i els minuts que duren.",
     ["titol", "ponent", "dia", "sala", "durada_minuts"],
     [
         ["Models climàtics a escala local", "Anna Soler", "2027-01-21", "Sala A", 30],
         ["Biodiversitat als aiguamolls", "Jordi Puig", "2027-01-28", "Sala B", 20],
         ["Dades obertes i ciutat", "Carme Vila", "2027-02-04", "Sala A", 45],
         ["Energia comunitària", "Jordi Puig", "2027-02-11", "Sala C", 30],
         ["Aprenentatge automàtic al camp", "Marc Ribes", "2027-02-23", "Sala A", 25],
         ["Mobilitat sostenible", "Carme Vila", "2027-02-25", "Sala B", 30],
         ["Agricultura de precisió", "Marc Ribes", "2027-03-04", "Sala C", 20],
         ["Residus i economia circular", "Anna Soler", "2027-03-11", "Sala A", 40],
         ["Ciència ciutadana", "Laia Camps", "2027-03-18", "Sala B", 30],
         ["Qualitat de l'aire", "Jordi Puig", "2027-03-25", "Sala C", 25],
     ])
t = lambda n: f'(.titol | ascii_downcase) == "{n}"'
p = lambda n: f'(.ponent | ascii_downcase) == "{n}"'
s = lambda n: f'(.sala | ascii_downcase) == "{n}"'
ex(Q, "Qui fa la xerrada d'energia comunitària?", {"persona": "string"},
   'first(.@[] | select(.titol | ascii_downcase | contains("energia"))) | {persona: .ponent}')
ex(Q, "En quina sala és la de mobilitat sostenible?", {"sala": "string"},
   f'first(.@[] | select({t("mobilitat sostenible")})) | {{sala: .sala}}')
ex(Q, "Quan és la xerrada de ciència ciutadana?", {"dia": "date"},
   f'first(.@[] | select({t("ciència ciutadana")})) | {{dia: .dia}}')
ex(Q, "Quants minuts dura la de dades obertes?", {"minuts": "integer"},
   'first(.@[] | select(.titol | ascii_downcase | contains("dades obertes"))) | {minuts: .durada_minuts}')
ex(Q, "Com es diu la xerrada de la Laia Camps?", {"titol": "string"},
   f'first(.@[] | select({p("laia camps")})) | {{titol: .titol}}')
ex(Q, "Quina xerrada fa en Marc Ribes a la sala C?", {"titol": "string"},
   f'first(.@[] | select({p("marc ribes")} and {s("sala c")})) | {{titol: .titol}}')
ex(Q, "Qui parla de residus?", {"persona": "string"},
   'first(.@[] | select(.titol | ascii_downcase | contains("residus"))) | {persona: .ponent}')
ex(Q, "Quantes xerrades hi ha en total?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quantes xerrades fa en Jordi Puig?", {"total": "integer"},
   f'{{total: ([.@[] | select({p("jordi puig")})] | length)}}')
ex(Q, "Quantes xerrades hi ha a la sala A?", {"total": "integer"},
   f'{{total: ([.@[] | select({s("sala a")})] | length)}}')
ex(Q, "Quantes xerrades duren 30 minuts?", {"total": "integer"},
   '{total: ([.@[] | select(.durada_minuts == 30)] | length)}')
ex(Q, "Quants minuts de xerrades hi ha en total?", {"minuts": "integer"},
   '{minuts: (([.@[] | .durada_minuts] | add) // 0)}')
ex(Q, "Quant temps parla en total la Carme Vila?", {"minuts": "integer"},
   f'{{minuts: (([.@[] | select({p("carme vila")}) | .durada_minuts] | add) // 0)}}')
ex(Q, "Quant duren de mitjana les xerrades de la sala A?", {"minuts_mitjans": "number"},
   f'{{minuts_mitjans: ([.@[] | select({s("sala a")}) | .durada_minuts] | add / length)}}')
ex(Q, "Quant duren de mitjana les xerrades d'en Jordi Puig?", {"minuts_mitjans": "number"},
   f'{{minuts_mitjans: ([.@[] | select({p("jordi puig")}) | .durada_minuts] | add / length)}}')
ex(Q, "Quines xerrades fa l'Anna Soler?", {"titols": "list"},
   f'{{titols: [.@[] | select({p("anna soler")}) | .titol]}}')
ex(Q, "Quins ponents parlen a la sala C?", {"persones": "list"},
   f'{{persones: ([.@[] | select({s("sala c")}) | .ponent] | unique)}}')
ex(Q, "Quines xerrades duren més de 30 minuts?", {"titols": "list"},
   '{titols: [.@[] | select(.durada_minuts > 30) | .titol]}')
ex(Q, "Quins dies de març hi ha xerrades?", {"dies": "list"},
   '{dies: [.@[] | select(.dia >= "2027-03-01" and .dia <= "2027-03-31") | .dia]}')
ex(Q, "Quina és la xerrada més llarga?", {"titol": "string", "minuts": "integer"},
   '.@ | max_by(.durada_minuts) | {titol: .titol, minuts: .durada_minuts}')
ex(Q, "Quina és la propera xerrada?", {"titol": "string", "dia": "date"},
   f'[.@[] | select(.dia >= "{TODAY}")] | min_by(.dia) | {{titol: .titol, dia: .dia}}')
ex(Q, "Quina és l'última xerrada d'en Jordi Puig que ja s'ha fet?", {"titol": "string"},
   f'[.@[] | select({p("jordi puig")} and .dia <= "{TODAY}")] | max_by(.dia) | {{titol: .titol}}')
ex(Q, "Quines xerrades hi ha aquesta setmana?", {"titols": "list"},
   '{titols: [.@[] | select(.dia >= "2027-02-22" and .dia <= "2027-02-28") | .titol]}')
ex(Q, "Quantes xerrades hi ha la setmana que ve?", {"total": "integer"},
   '{total: ([.@[] | select(.dia >= "2027-03-01" and .dia <= "2027-03-07")] | length)}')
ex(Q, "Quines xerrades hi ha avui?", {"titols": "list"},
   f'{{titols: [.@[] | select(.dia == "{TODAY}") | .titol]}}')
ex(Q, "Quantes xerrades hi ha hagut els últims 7 dies?", {"total": "integer"},
   f'{{total: ([.@[] | select(.dia >= "2027-02-19" and .dia <= "{TODAY}")] | length)}}')
ex(Q, "Qui fa la xerrada d'avui i en quina sala?", {"persona": "string", "sala": "string"},
   f'first(.@[] | select(.dia == "{TODAY}")) | {{persona: .ponent, sala: .sala}}')
ex(Q, "Quantes xerrades hi ha i quants minuts sumen?", {"total": "integer", "minuts": "integer"},
   '{total: (.@ | length), minuts: (([.@[] | .durada_minuts] | add) // 0)}')
ex(Q, "Qui fa la xerrada d'avui i qui té la centrífuga reservada?", {"ponent": "string", "reserva": "string"},
   f'{{ponent: (first(.xerrades_congres[] | select(.dia == "{TODAY}")) | .ponent), reserva: (first(.reserves_laboratori[] | select((.equip | ascii_downcase) == "centrífuga" and .dia == "{TODAY}")) | .qui)}}',
   ["xerrades_congres", "reserves_laboratori"])
ex(Q, "Es pot seguir la xerrada en línia?", {"enllac": "string"}, None)

# ---------------- 4. laboratori
Q = "reserves_laboratori"
tool("Reserves del laboratori", Q,
     "Torna les reserves de material del laboratori, amb l'equip, qui el reserva, el dia, les hores reservades i si la reserva està confirmada.",
     ["equip", "qui", "dia", "hores", "confirmada"],
     [
         ["Microscopi", "Roser", "2027-01-18", 2, True],
         ["Centrífuga", "Oriol", "2027-01-25", 1, True],
         ["Espectròmetre", "Roser", "2027-02-02", 3, True],
         ["Microscopi", "Biel", "2027-02-08", 4, True],
         ["Incubadora", "Oriol", "2027-02-17", 12, True],
         ["Espectròmetre", "Mireia", "2027-02-24", 2, True],
         ["Centrífuga", "Roser", "2027-02-25", 1, True],
         ["Microscopi", "Mireia", "2027-02-26", 3, False],
         ["Incubadora", "Biel", "2027-03-03", 10, True],
         ["Espectròmetre", "Oriol", "2027-03-09", 2, False],
         ["Microscopi", "Roser", "2027-03-16", 3, True],
     ])
e = lambda n: f'(.equip | ascii_downcase) == "{n}"'
w = lambda n: f'(.qui | ascii_downcase) == "{n}"'
ex(Q, "Qui té reservada la centrífuga avui?", {"persona": "string"},
   f'first(.@[] | select({e("centrífuga")} and .dia == "{TODAY}")) | {{persona: .qui}}')
ex(Q, "Quantes hores té reservat el microscopi en Biel?", {"hores": "integer"},
   f'first(.@[] | select({e("microscopi")} and {w("biel")})) | {{hores: .hores}}')
ex(Q, "La Mireia té confirmada la reserva del microscopi?", {"confirmada": "boolean"},
   f'first(.@[] | select({e("microscopi")} and {w("mireia")})) | {{confirmada: .confirmada}}')
ex(Q, "Quin dia té l'espectròmetre en Oriol?", {"dia": "date"},
   f'first(.@[] | select({e("espectròmetre")} and {w("oriol")})) | {{dia: .dia}}')
ex(Q, "Qui s'ha apuntat a la incubadora el 3 de març?", {"persona": "string"},
   f'first(.@[] | select({e("incubadora")} and .dia == "2027-03-03")) | {{persona: .qui}}')
ex(Q, "Què té reservat la Roser el 2 de febrer?", {"equip": "string"},
   f'first(.@[] | select({w("roser")} and .dia == "2027-02-02")) | {{equip: .equip}}')
ex(Q, "Quanta estona té l'espectròmetre la Mireia?", {"hores": "integer"},
   f'first(.@[] | select({e("espectròmetre")} and {w("mireia")})) | {{hores: .hores}}')
ex(Q, "Quantes reserves hi ha en total?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quantes reserves té la Roser?", {"total": "integer"},
   f'{{total: ([.@[] | select({w("roser")})] | length)}}')
ex(Q, "Quantes reserves del microscopi hi ha?", {"total": "integer"},
   f'{{total: ([.@[] | select({e("microscopi")})] | length)}}')
ex(Q, "Quantes reserves encara no estan confirmades?", {"total": "integer"},
   '{total: ([.@[] | select(.confirmada | not)] | length)}')
ex(Q, "Quantes hores de reserva sumen totes?", {"hores": "integer"},
   '{hores: (([.@[] | .hores] | add) // 0)}')
ex(Q, "Quantes hores té reservades l'Oriol en total?", {"hores": "integer"},
   f'{{hores: (([.@[] | select({w("oriol")}) | .hores] | add) // 0)}}')
ex(Q, "Quantes hores de microscopi hi ha reservades?", {"hores": "integer"},
   f'{{hores: (([.@[] | select({e("microscopi")}) | .hores] | add) // 0)}}')
ex(Q, "Quant dura de mitjana una reserva del microscopi?", {"hores_mitjanes": "number"},
   f'{{hores_mitjanes: ([.@[] | select({e("microscopi")}) | .hores] | add / length)}}')
ex(Q, "Què té reservat la Mireia?", {"equips": "list"},
   f'{{equips: [.@[] | select({w("mireia")}) | .equip]}}')
ex(Q, "Qui té reserves sense confirmar?", {"persones": "list"},
   '{persones: [.@[] | select(.confirmada | not) | .qui]}')
ex(Q, "Quins equips es reserven per més de 3 hores?", {"equips": "list"},
   '{equips: ([.@[] | select(.hores > 3) | .equip] | unique)}')
ex(Q, "Quins dies hi ha reserves d'incubadora?", {"dies": "list"},
   f'{{dies: [.@[] | select({e("incubadora")}) | .dia]}}')
ex(Q, "Quina és la reserva més llarga?", {"equip": "string", "persona": "string", "hores": "integer"},
   '.@ | max_by(.hores) | {equip: .equip, persona: .qui, hores: .hores}')
ex(Q, "Quina és la propera reserva?", {"equip": "string", "dia": "date"},
   f'[.@[] | select(.dia >= "{TODAY}")] | min_by(.dia) | {{equip: .equip, dia: .dia}}')
ex(Q, "Qui va fer l'última reserva de l'espectròmetre?", {"persona": "string", "dia": "date"},
   f'[.@[] | select({e("espectròmetre")} and .dia <= "{TODAY}")] | max_by(.dia) | {{persona: .qui, dia: .dia}}')
ex(Q, "Quantes reserves hi ha aquesta setmana?", {"total": "integer"},
   '{total: ([.@[] | select(.dia >= "2027-02-22" and .dia <= "2027-02-28")] | length)}')
ex(Q, "Qui té alguna cosa reservada demà?", {"persona": "string"},
   f'first(.@[] | select(.dia == "{TOMORROW}")) | {{persona: .qui}}')
ex(Q, "Quantes hores es van reservar la setmana passada?", {"hores": "integer"},
   '{hores: (([.@[] | select(.dia >= "2027-02-15" and .dia <= "2027-02-21") | .hores] | add) // 0)}')
ex(Q, "Què hi ha reservat la setmana que ve?", {"equips": "list"},
   '{equips: [.@[] | select(.dia >= "2027-03-01" and .dia <= "2027-03-07") | .equip]}')
ex(Q, "Qui té el microscopi demà i quantes hores?", {"persona": "string", "hores": "integer"},
   f'first(.@[] | select({e("microscopi")} and .dia == "{TOMORROW}")) | {{persona: .qui, hores: .hores}}')
ex(Q, "Quantes reserves hi ha i quantes hores sumen?", {"total": "integer", "hores": "integer"},
   '{total: (.@ | length), hores: (([.@[] | .hores] | add) // 0)}')
ex(Q, "Quantes reserves hi ha demà i quin llibre he d'acabar demà?", {"reserves": "integer", "llibre": "string"},
   f'{{reserves: ([.reserves_laboratori[] | select(.dia == "{TOMORROW}")] | length), llibre: (first(.lectures_pendents[] | select(.data_limit == "{TOMORROW}")) | .titol)}}',
   ["reserves_laboratori", "lectures_pendents"])
ex(Q, "Quant costa llogar el microscopi?", {"euros": "number"}, None)

# ---------------- 5. lectures
Q = "lectures_pendents"
tool("Llista de lectures", Q,
     "Torna els llibres de la llista de lectures, amb el títol, l'autor, les pàgines, l'estat de lectura i la data límit per acabar-lo.",
     ["titol", "autor", "pagines", "estat", "data_limit"],
     [
         ["Mètodes de camp", "Carles Pons", 320, "llegit", "2027-01-25"],
         ["Ecologia del paisatge", "Marta Ibars", 450, "llegit", "2027-02-05"],
         ["Estadística per a biòlegs", "Pere Gil", 280, "llegint", "2027-02-26"],
         ["Cartografia digital", "Marta Ibars", 210, "llegint", "2027-03-02"],
         ["Sistemes d'informació geogràfica", "Pau Serra", 390, "pendent", "2027-03-10"],
         ["Teoria de la mostra", "Pere Gil", 260, "pendent", "2027-03-15"],
         ["Aigua i territori", "Carles Pons", 340, "pendent", "2027-03-28"],
         ["Escriure una tesi", "Núria Roca", 180, "llegit", "2027-02-12"],
         ["Climatologia aplicada", "Pau Serra", 410, "pendent", "2027-04-04"],
     ])
t = lambda n: f'(.titol | ascii_downcase) == "{n}"'
au = lambda n: f'(.autor | ascii_downcase) == "{n}"'
ex(Q, "Qui ha escrit Cartografia digital?", {"autor": "string"},
   f'first(.@[] | select({t("cartografia digital")})) | {{autor: .autor}}')
ex(Q, "Quantes pàgines té Aigua i territori?", {"pagines": "integer"},
   f'first(.@[] | select({t("aigua i territori")})) | {{pagines: .pagines}}')
ex(Q, "Per quan he d'acabar Teoria de la mostra?", {"data": "date"},
   f'first(.@[] | select({t("teoria de la mostra")})) | {{data: .data_limit}}')
ex(Q, "Ja he llegit Ecologia del paisatge?", {"llegit": "boolean"},
   f'first(.@[] | select({t("ecologia del paisatge")})) | {{llegit: (.estat == "llegit")}}')
ex(Q, "Quin llibre de la Núria Roca tinc a la llista?", {"titol": "string"},
   f'first(.@[] | select({au("núria roca")})) | {{titol: .titol}}')
ex(Q, "Com va el de climatologia?", {"estat": "string"},
   'first(.@[] | select(.titol | ascii_downcase | contains("climatologia"))) | {estat: .estat}')
ex(Q, "Quin llibre de Pere Gil estic llegint?", {"titol": "string"},
   f'first(.@[] | select({au("pere gil")} and .estat == "llegint")) | {{titol: .titol}}')
ex(Q, "Quants llibres hi ha a la llista?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quants llibres m'he llegit?", {"total": "integer"},
   '{total: ([.@[] | select(.estat == "llegit")] | length)}')
ex(Q, "Quants llibres són de Carles Pons?", {"total": "integer"},
   f'{{total: ([.@[] | select({au("carles pons")})] | length)}}')
ex(Q, "Quants llibres encara no he començat?", {"total": "integer"},
   '{total: ([.@[] | select(.estat == "pendent")] | length)}')
ex(Q, "Quantes pàgines sumen tots els llibres?", {"pagines": "integer"},
   '{pagines: (([.@[] | .pagines] | add) // 0)}')
ex(Q, "Quantes pàgines em falten dels llibres que no he començat?", {"pagines": "integer"},
   '{pagines: (([.@[] | select(.estat == "pendent") | .pagines] | add) // 0)}')
ex(Q, "Quantes pàgines tenen de mitjana els llibres de la Marta Ibars?", {"pagines_mitjanes": "number"},
   f'{{pagines_mitjanes: ([.@[] | select({au("marta ibars")}) | .pagines] | add / length)}}')
ex(Q, "Quantes pàgines tenen de mitjana els llibres que encara no he començat?", {"pagines_mitjanes": "number"},
   '{pagines_mitjanes: ([.@[] | select(.estat == "pendent") | .pagines] | add / length)}')
ex(Q, "Quins llibres estic llegint ara?", {"titols": "list"},
   '{titols: [.@[] | select(.estat == "llegint") | .titol]}')
ex(Q, "Quins llibres tenen més de 350 pàgines?", {"titols": "list"},
   '{titols: [.@[] | select(.pagines > 350) | .titol]}')
ex(Q, "Quins autors tinc de llibres que encara no he començat?", {"autors": "list"},
   '{autors: ([.@[] | select(.estat == "pendent") | .autor] | unique)}')
ex(Q, "Quins llibres sense acabar tinc amb termini abans de març?", {"titols": "list"},
   '{titols: [.@[] | select(.estat != "llegit" and .data_limit <= "2027-02-28") | .titol]}')
ex(Q, "Quin és el llibre més llarg?", {"titol": "string", "pagines": "integer"},
   '.@ | max_by(.pagines) | {titol: .titol, pagines: .pagines}')
ex(Q, "Quin és el proper llibre que he d'acabar?", {"titol": "string", "data": "date"},
   f'[.@[] | select(.estat != "llegit" and .data_limit >= "{TODAY}")] | min_by(.data_limit) | {{titol: .titol, data: .data_limit}}')
ex(Q, "Quin és el llibre més curt que encara no he llegit?", {"titol": "string", "pagines": "integer"},
   '[.@[] | select(.estat != "llegit")] | min_by(.pagines) | {titol: .titol, pagines: .pagines}')
ex(Q, "Quins llibres he d'acabar aquesta setmana?", {"titols": "list"},
   '{titols: [.@[] | select(.data_limit >= "2027-02-22" and .data_limit <= "2027-02-28") | .titol]}')
ex(Q, "Quants llibres venç la setmana que ve?", {"total": "integer"},
   '{total: ([.@[] | select(.data_limit >= "2027-03-01" and .data_limit <= "2027-03-07")] | length)}')
ex(Q, "Quantes pàgines tinc amb termini aquest mes?", {"pagines": "integer"},
   '{pagines: (([.@[] | select(.data_limit >= "2027-02-01" and .data_limit <= "2027-02-28") | .pagines] | add) // 0)}')
ex(Q, "Què he d'acabar demà?", {"titol": "string"},
   f'first(.@[] | select(.data_limit == "{TOMORROW}")) | {{titol: .titol}}')
ex(Q, "Qui escriu Teoria de la mostra i quantes pàgines té?", {"autor": "string", "pagines": "integer"},
   f'first(.@[] | select({t("teoria de la mostra")})) | {{autor: .autor, pagines: .pagines}}')
ex(Q, "Quants llibres tinc sense començar i quantes pàgines sumen?", {"total": "integer", "pagines": "integer"},
   '{total: ([.@[] | select(.estat == "pendent")] | length), pagines: (([.@[] | select(.estat == "pendent") | .pagines] | add) // 0)}')
ex(Q, "Quin llibre he d'acabar demà i quina nota vaig treure ahir?", {"titol": "string", "nota": "number"},
   f'{{titol: (first(.lectures_pendents[] | select(.data_limit == "{TOMORROW}")) | .titol), nota: (first(.notes_assignatures[] | select(.dia == "2027-02-24")) | .nota)}}',
   ["lectures_pendents", "notes_assignatures"])
ex(Q, "Quants llibres de la llista hi ha a la biblioteca?", {"total": "integer"}, None)

# ---------------- 6. notes
Q = "notes_assignatures"
tool("Notes del curs", Q,
     "Torna les notes de les proves del curs, amb l'assignatura, la prova, la nota sobre deu, el pes en percentatge i el dia.",
     ["assignatura", "prova", "nota", "pes", "dia"],
     [
         ["Estadística", "Examen parcial", 7.5, 30, "2027-01-19"],
         ["Estadística", "Pràctica 1", 8, 20, "2027-02-02"],
         ["Càlcul", "Examen parcial", 6, 40, "2027-01-27"],
         ["Càlcul", "Control", 5.5, 10, "2027-02-10"],
         ["Física", "Examen parcial", 4.5, 35, "2027-02-04"],
         ["Física", "Informe de laboratori", 9, 15, "2027-02-18"],
         ["Programació", "Projecte", 9.5, 50, "2027-02-24"],
         ["Programació", "Control", 8, 10, "2027-02-12"],
         ["Càlcul", "Pràctica", 7, 20, "2027-02-25"],
         ["Física", "Control", 6, 10, "2027-02-22"],
     ])
a = lambda n: f'(.assignatura | ascii_downcase) == "{n}"'
pr = lambda n: f'(.prova | ascii_downcase) == "{n}"'
ex(Q, "Quina nota vaig treure a l'examen parcial de física?", {"nota": "number"},
   f'first(.@[] | select({a("física")} and {pr("examen parcial")})) | {{nota: .nota}}')
ex(Q, "Quant val el projecte de programació?", {"pes": "integer"},
   f'first(.@[] | select({a("programació")} and {pr("projecte")})) | {{pes: .pes}}')
ex(Q, "Quan va ser l'examen parcial de càlcul?", {"dia": "date"},
   f'first(.@[] | select({a("càlcul")} and {pr("examen parcial")})) | {{dia: .dia}}')
ex(Q, "Quina nota tinc a la pràctica de càlcul?", {"nota": "number"},
   f'first(.@[] | select({a("càlcul")} and {pr("pràctica")})) | {{nota: .nota}}')
ex(Q, "Vaig aprovar l'examen parcial de física?", {"aprovat": "boolean"},
   f'first(.@[] | select({a("física")} and {pr("examen parcial")})) | {{aprovat: (.nota >= 5)}}')
ex(Q, "Quina prova de programació va tenir un 8?", {"prova": "string"},
   f'first(.@[] | select({a("programació")} and .nota == 8)) | {{prova: .prova}}')
ex(Q, "Quin dia vaig entregar l'informe de laboratori?", {"dia": "date"},
   f'first(.@[] | select({pr("informe de laboratori")})) | {{dia: .dia}}')
ex(Q, "Quantes notes tinc apuntades?", {"total": "integer"}, '{total: (.@ | length)}')
ex(Q, "Quantes proves he aprovat?", {"total": "integer"},
   '{total: ([.@[] | select(.nota >= 5)] | length)}')
ex(Q, "Quantes proves tinc de càlcul?", {"total": "integer"},
   f'{{total: ([.@[] | select({a("càlcul")})] | length)}}')
ex(Q, "Quantes proves he tret més d'un 8?", {"total": "integer"},
   '{total: ([.@[] | select(.nota > 8)] | length)}')
ex(Q, "Quina és la nota mitjana de totes les proves?", {"mitjana": "number"},
   '{mitjana: ([.@[] | .nota] | add / length)}')
ex(Q, "Quina mitjana tinc a física?", {"mitjana": "number"},
   f'{{mitjana: ([.@[] | select({a("física")}) | .nota] | add / length)}}')
ex(Q, "Quin percentatge de física tinc ja avaluat?", {"pes": "integer"},
   f'{{pes: (([.@[] | select({a("física")}) | .pes] | add) // 0)}}')
ex(Q, "Quina nota mitjana tinc de programació?", {"mitjana": "number"},
   f'{{mitjana: ([.@[] | select({a("programació")}) | .nota] | add / length)}}')
ex(Q, "Quines assignatures tenen alguna prova suspesa?", {"assignatures": "list"},
   '{assignatures: ([.@[] | select(.nota < 5) | .assignatura] | unique)}')
ex(Q, "Quines proves tinc a estadística?", {"proves": "list"},
   f'{{proves: [.@[] | select({a("estadística")}) | .prova]}}')
ex(Q, "Quines assignatures tenen alguna prova amb un 9 o més?", {"assignatures": "list"},
   '{assignatures: ([.@[] | select(.nota >= 9) | .assignatura] | unique)}')
ex(Q, "Quines assignatures tenen proves per sota del 6?", {"assignatures": "list"},
   '{assignatures: ([.@[] | select(.nota < 6) | .assignatura] | unique)}')
ex(Q, "Quina ha estat la millor nota?", {"assignatura": "string", "prova": "string", "nota": "number"},
   '.@ | max_by(.nota) | {assignatura: .assignatura, prova: .prova, nota: .nota}')
ex(Q, "Quina és la nota més baixa que tinc?", {"assignatura": "string", "prova": "string", "nota": "number"},
   '.@ | min_by(.nota) | {assignatura: .assignatura, prova: .prova, nota: .nota}')
ex(Q, "Quina és l'última prova que m'han corregit?", {"assignatura": "string", "prova": "string"},
   f'[.@[] | select(.dia <= "{TODAY}")] | max_by(.dia) | {{assignatura: .assignatura, prova: .prova}}')
ex(Q, "Quines proves vaig fer la setmana passada?", {"proves": "list"},
   '{proves: [.@[] | select(.dia >= "2027-02-15" and .dia <= "2027-02-21") | .prova]}')
ex(Q, "Quina nota mitjana he tret aquesta setmana?", {"mitjana": "number"},
   '{mitjana: ([.@[] | select(.dia >= "2027-02-22" and .dia <= "2027-02-28") | .nota] | add / length)}')
ex(Q, "Quantes proves he fet aquest mes?", {"total": "integer"},
   '{total: ([.@[] | select(.dia >= "2027-02-01" and .dia <= "2027-02-28")] | length)}')
ex(Q, "Quina nota vaig treure ahir?", {"nota": "number"},
   'first(.@[] | select(.dia == "2027-02-24")) | {nota: .nota}')
ex(Q, "Quina nota i quin pes té el projecte de programació?", {"nota": "number", "pes": "integer"},
   f'first(.@[] | select({a("programació")} and {pr("projecte")})) | {{nota: .nota, pes: .pes}}')
ex(Q, "Quantes proves tinc de física i quina mitjana en trec?", {"total": "integer", "mitjana": "number"},
   f'{{total: ([.@[] | select({a("física")})] | length), mitjana: ([.@[] | select({a("física")}) | .nota] | add / length)}}')
ex(Q, "Quina mitjana tinc a estadística i quantes sessions d'estudi en tenim?", {"mitjana": "number", "sessions": "integer"},
   f'{{mitjana: ([.notes_assignatures[] | select({a("estadística")}) | .nota] | add / length), sessions: ([.sessions_estudi[] | select({a("estadística")})] | length)}}',
   ["notes_assignatures", "sessions_estudi"])
ex(Q, "Quan surten les notes de l'examen final?", {"data": "date"}, None)

# ---------------- verify
bad = []
kept = []
for i, exm in enumerate(EXAMPLES):
    if exm["filter"] is None:
        kept.append(exm)
        print(i, exm["question"], "-> null")
        continue
    inp = {q: QUERIES[q] for q in exm["queries"]}
    r = subprocess.run(["jq", "-c", exm["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    if ok:
        out = json.loads(r.stdout)
        props = exm["schema"]["properties"]
        ok = isinstance(out, dict) and set(out) == set(props) and all(v is not None for v in out.values())
        if ok:
            for k, v in out.items():
                ty = props[k]["type"]
                good = {"string": isinstance(v, str), "number": isinstance(v, (int, float)) and not isinstance(v, bool),
                        "integer": isinstance(v, int) and not isinstance(v, bool) or (isinstance(v, float) and v == int(v)),
                        "boolean": isinstance(v, bool), "array": isinstance(v, list)}[ty]
                ok = ok and good
    print(i, exm["question"], "->", r.stdout.strip() if ok else ("FAIL " + r.stderr.strip() + r.stdout.strip()))
    (kept if ok else bad).append(exm)

json.dump({"date": "2027-02-25", "tools": TOOLS, "examples": kept}, open(OUT, "w"), ensure_ascii=False, indent=1)
print("done", len(kept), "dropped", len(bad))
