import json, subprocess

D = "2026-10-09"
data = {}
descs = {}
tools = []
examples = []
dropped = []


def qdef(name, desc, fields, rows):
    data[name] = [dict(zip(fields, r)) for r in rows]
    descs[name] = desc


def tool(name, qnames):
    tools.append({"name": name, "queries": [
        {"name": q, "description": descs[q], "records": data[q]} for q in qnames]})


def props(spec):
    p = {}
    for s in spec.split(","):
        n, t = s.strip().split(":")
        if t == "date":
            p[n] = {"type": "string", "description": "AAAA-MM-DD"}
        elif t == "array":
            p[n] = {"type": "array", "items": {"type": "string"}}
        else:
            p[n] = {"type": t}
    return p


def ex(q, question, spec, filt):
    schema = {"type": "object", "properties": props(spec), "required": list(props(spec).keys())}
    if q is None:
        examples.append({"question": question, "schema": schema, "queries": [], "filter": None})
        return
    qs = [q] if isinstance(q, str) else q
    f = filt.replace("§", q) if isinstance(q, str) else filt
    examples.append({"question": question, "schema": schema, "queries": qs, "filter": f})


# ---------------- data ----------------
qdef("assajos_cor", "Llista els assajos del cor amb la data, l'hora, el lloc, la peça que es treballa, qui dirigeix i quanta gent ha vingut o ha confirmat.",
     ["data", "hora", "lloc", "peca", "qui_dirigeix", "confirmats"], [
    ["2026-09-15", "19:30", "Local de l'Ateneu", "Locus iste", "Marta Puig", 24],
    ["2026-09-22", "19:30", "Local de l'Ateneu", "Ave verum", "Marta Puig", 21],
    ["2026-09-29", "20:00", "Església de Sant Esteve", "Locus iste", "Jordi Camps", 27],
    ["2026-10-02", "19:00", "Casal de Gràcia", "El cant dels ocells", "Marta Puig", 19],
    ["2026-10-06", "19:30", "Local de l'Ateneu", "Ave verum", "Marta Puig", 23],
    ["2026-10-08", "20:00", "Església de Sant Esteve", "Virolai", "Jordi Camps", 26],
    ["2026-10-13", "19:30", "Local de l'Ateneu", "El cant dels ocells", "Marta Puig", 22],
    ["2026-10-15", "20:00", "Església de Sant Esteve", "Virolai", "Jordi Camps", 18],
    ["2026-10-20", "19:30", "Casal de Gràcia", "Locus iste", "Marta Puig", 12],
    ["2026-10-27", "19:30", "Local de l'Ateneu", "Ave verum", "Núria Vidal", 9],
    ["2026-11-03", "19:30", "Local de l'Ateneu", "Virolai", "Marta Puig", 4]])

qdef("repertori_banda", "Llista les cançons de la banda amb el títol, l'estil, els minuts que duren, qui les canta i la data del concert on es toquen.",
     ["titol", "estil", "minuts", "qui_canta", "data_concert"], [
    ["Ai, ai, ai", "rumba", 4, "Pol", "2026-09-19"],
    ["Mediterràneo", "pop", 5, "Laia", "2026-09-19"],
    ["Boig per tu", "rock", 4, "Pol", "2026-10-10"],
    ["Una nit al Born", "rumba", 6, "Laia", "2026-10-10"],
    ["Camins de ferro", "folk", 5, "Biel", "2026-10-10"],
    ["Tramuntana", "rock", 7, "Biel", "2026-10-24"],
    ["Sense claus", "pop", 3, "Laia", "2026-10-24"],
    ["Pluja d'estiu", "folk", 4, "Pol", "2026-10-24"],
    ["El meu poble", "rock", 5, "Pol", "2026-11-07"],
    ["Mar de fons", "pop", 6, "Laia", "2026-11-07"]])

qdef("papers_obra", "Llista els personatges de l'obra de teatre amb qui els fa, quantes frases tenen, amb quins actors surten, si ja tenen vestit i la data del seu proper assaig.",
     ["personatge", "qui_el_fa", "frases", "amb_qui_surt", "ja_te_vestit", "proper_assaig"], [
    ["Mercè", "Anna Roca", 120, ["Pere Soler", "Lola Martí"], True, "2026-10-12"],
    ["Pare Anselm", "Josep Bosch", 85, ["Anna Roca", "Teresa Font"], True, "2026-10-12"],
    ["El Notari", "Pere Soler", 60, ["Anna Roca", "Josep Bosch"], False, "2026-10-14"],
    ["La Vídua", "Teresa Font", 95, ["Josep Bosch", "Lola Martí"], False, "2026-10-14"],
    ["El Marquès", "Marc Ribes", 40, ["Lola Martí"], False, "2026-10-10"],
    ["La Cambrera", "Lola Martí", 55, ["Anna Roca", "Marc Ribes", "Pere Soler"], True, "2026-10-16"],
    ["Jove Pere", "Oriol Casas", 70, ["Anna Roca", "Teresa Font"], True, "2026-10-09"],
    ["Tia Roser", "Montse Gil", 30, ["Teresa Font"], False, "2026-10-19"],
    ["L'Inspector", "Quim Serra", 45, ["Pere Soler", "Montse Gil"], False, "2026-10-19"],
    ["La Nena", "Júlia Pons", 15, ["Anna Roca", "Teresa Font"], True, "2026-10-12"]])

qdef("pelis_cineclub", "Llista les pel·lícules del cineclub amb el títol, qui les dirigeix, el dia de la projecció, qui les proposa, els minuts que duren i si ja s'han vist.",
     ["titol", "direccio", "dia", "qui_la_proposa", "minuts", "ja_vista"], [
    ["Pa negre", "Agustí Villaronga", "2026-09-11", "Carme", 108, True],
    ["Estiu 1993", "Carla Simón", "2026-09-18", "Ramon", 97, True],
    ["Alcarràs", "Carla Simón", "2026-09-25", "Carme", 120, True],
    ["Tres dies amb la família", "Mar Coll", "2026-10-02", "Joana", 100, True],
    ["Incerta glòria", "Agustí Villaronga", "2026-10-09", "Ramon", 115, False],
    ["El cosmonauta", "Nicolás Alcalá", "2026-10-16", "Joana", 110, False],
    ["Dies d'agost", "Marc Recha", "2026-10-23", "Carme", 90, False],
    ["Tots volem el millor per a ella", "Mar Coll", "2026-10-30", "Ramon", 95, False],
    ["Bicicleta, cullera, poma", "Carles Bosch", "2026-11-06", "Joana", 100, False],
    ["Sis dies corrents", "Neus Ballús", "2026-11-13", "Carme", 87, False]])

qdef("llibres_club", "Llista els llibres del club de lectura amb el títol, l'autoria, les pàgines, el dia de la trobada, qui el proposa i qui l'ha acabat de llegir.",
     ["titol", "autoria", "pagines", "data_trobada", "qui_el_proposa", "qui_l_ha_acabat"], [
    ["Mirall trencat", "Mercè Rodoreda", 408, "2026-09-04", "Elisenda", ["Elisenda", "Pau", "Roser", "Jaume"]],
    ["Laura a la ciutat dels sants", "Miquel Llor", 330, "2026-09-11", "Roser", ["Roser", "Pau", "Jaume", "Elisenda"]],
    ["Solitud", "Víctor Català", 272, "2026-09-18", "Pau", ["Elisenda", "Pau", "Roser"]],
    ["Antologia poètica", "Miquel Martí i Pol", 120, "2026-09-25", "Jaume", ["Jaume", "Pau", "Roser"]],
    ["Les veus del Pamano", "Jaume Cabré", 640, "2026-10-02", "Roser", ["Roser", "Pau", "Jaume"]],
    ["Pedra de tartera", "Maria Barbal", 160, "2026-10-16", "Jaume", ["Jaume", "Elisenda"]],
    ["Mecanoscrit del segon origen", "Manuel de Pedrolo", 250, "2026-10-23", "Pau", ["Pau"]],
    ["Canto jo i la muntanya balla", "Irene Solà", 232, "2026-10-30", "Elisenda", ["Elisenda"]],
    ["Terra baixa", "Àngel Guimerà", 110, "2026-11-13", "Roser", ["Roser"]]])

qdef("fotos_concurs", "Llista les fotos presentades al concurs amb el títol, qui l'ha feta, la categoria, els vots, la data d'enviament i si és finalista.",
     ["titol", "qui_l_ha_feta", "categoria", "vots", "data_enviament", "es_finalista"], [
    ["Boira a Montserrat", "Laia Serra", "paisatge", 34, "2026-09-22", True],
    ["El mercat de Vic", "Joan Pla", "carrer", 21, "2026-09-25", False],
    ["Mans de ceramista", "Neus Bosch", "retrat", 41, "2026-09-29", True],
    ["Capvespre al delta", "Laia Serra", "paisatge", 28, "2026-10-01", False],
    ["Castellers a Valls", "Pere Mas", "carrer", 52, "2026-10-03", True],
    ["La iaia Pepa", "Neus Bosch", "retrat", 37, "2026-10-05", False],
    ["Pluja a Gràcia", "Joan Pla", "carrer", 15, "2026-10-06", False],
    ["Neu al Pedraforca", "Joan Pla", "paisatge", 19, "2026-10-07", False],
    ["Ball de bastons", "Pere Mas", "carrer", 25, "2026-10-08", False],
    ["Ulls de nen", "Laia Serra", "retrat", 30, "2026-10-09", False]])

tool("Cor", ["assajos_cor"])
tool("Banda", ["repertori_banda"])
tool("Grup de teatre", ["papers_obra"])
tool("Cineclub", ["pelis_cineclub"])
tool("Club de lectura", ["llibres_club"])
tool("Concurs de fotos", ["fotos_concurs"])

# ---------------- T1 cor ----------------
q = "assajos_cor"
ex(q, "Qui dirigeix l'assaig del 20 d'octubre?", "director:string", 'first(.§[] | select(.data == "2026-10-20")) | {director: .qui_dirigeix}')
ex(q, "A quina hora quedem el 3 de novembre?", "hora:string", 'first(.§[] | select(.data == "2026-11-03")) | {hora: .hora}')
ex(q, "On assagem el 27 d'octubre?", "lloc:string", 'first(.§[] | select(.data == "2026-10-27")) | {lloc: .lloc}')
ex(q, "Quanta gent va venir el 29 de setembre?", "persones:integer", 'first(.§[] | select(.data == "2026-09-29")) | {persones: .confirmats}')
ex(q, "Quina peça fèiem el 22 de setembre?", "peca:string", 'first(.§[] | select(.data == "2026-09-22")) | {peca: .peca}')
ex(q, "Qui va portar l'assaig del 15 de setembre?", "director:string", 'first(.§[] | select(.data == "2026-09-15")) | {director: .qui_dirigeix}')
ex(q, "On cantarem el 15 d'octubre?", "lloc:string", 'first(.§[] | select(.data == "2026-10-15")) | {lloc: .lloc}')
ex(q, "Quants assajos tenim a Sant Esteve?", "total:integer", '{total: ([.§[] | select(.lloc | ascii_downcase | contains("sant esteve"))] | length)}')
ex(q, "Quants assajos hi ha apuntats?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quants assajos dirigeix la Marta?", "total:integer", '{total: ([.§[] | select(.qui_dirigeix | ascii_downcase | contains("marta"))] | length)}')
ex(q, "Quantes vegades assagem l'Ave verum?", "total:integer", '{total: ([.§[] | select((.peca | ascii_downcase) == "ave verum")] | length)}')
ex(q, "Quants cantaires hem sumat en total a Sant Esteve fins avui?", "persones:integer", '{persones: (([.§[] | select((.lloc | ascii_downcase | contains("sant esteve")) and .data <= "2026-10-09") | .confirmats] | add) // 0)}')
ex(q, "Quanta gent ve de mitjana als assajos del local de l'Ateneu fins ara?", "persones:number", '{persones: ([.§[] | select((.lloc | ascii_downcase | contains("ateneu")) and .data <= "2026-10-09") | .confirmats] | add / length)}')
ex(q, "Quants confirmats hi ha en total per a l'octubre?", "persones:integer", '{persones: (([.§[] | select(.data >= "2026-10-01" and .data <= "2026-10-31") | .confirmats] | add) // 0)}')
ex(q, "Quanta gent ha vingut de mitjana als assajos de la Marta fins ara?", "persones:number", '{persones: ([.§[] | select((.qui_dirigeix | ascii_downcase | contains("marta")) and .data <= "2026-10-09") | .confirmats] | add / length)}')
ex(q, "Quines peces ha dirigit en Jordi?", "peces:array", '{peces: ([.§[] | select(.qui_dirigeix | ascii_downcase | contains("jordi")) | .peca] | unique)}')
ex(q, "Quins dies assagem al Casal de Gràcia?", "dies:array", '{dies: [.§[] | select(.lloc | ascii_downcase | contains("gràcia")) | .data]}')
ex(q, "En quins assajos som més de 25?", "dies:array", '{dies: [.§[] | select(.confirmats > 25) | .data]}')
ex(q, "Quins assajos comencen a les vuit del vespre?", "dies:array", '{dies: [.§[] | select(.hora == "20:00") | .data]}')
ex(q, "Quin assaig ha tingut més gent fins ara?", "data:date,persones:integer", '[.§[] | select(.data <= "2026-10-09")] | max_by(.confirmats) | {data: .data, persones: .confirmats}')
ex(q, "Quan és el següent assaig?", "data:date,hora:string", '[.§[] | select(.data >= "2026-10-09")] | min_by(.data) | {data: .data, hora: .hora}')
ex(q, "Quina peça vam fer l'últim dia?", "peca:string", '[.§[] | select(.data <= "2026-10-09")] | max_by(.data) | {peca: .peca}')
ex(q, "Què vam cantar ahir?", "peca:string", 'first(.§[] | select(.data == "2026-10-08")) | {peca: .peca}')
ex(q, "Quants assajos tenim aquesta setmana?", "total:integer", '{total: ([.§[] | select(.data >= "2026-10-05" and .data <= "2026-10-11")] | length)}')
ex(q, "Quanta gent ha confirmat per la setmana que ve?", "persones:integer", '{persones: (([.§[] | select(.data >= "2026-10-12" and .data <= "2026-10-18") | .confirmats] | add) // 0)}')
ex(q, "Quins dies assagem aquest mes?", "dies:array", '{dies: [.§[] | select(.data >= "2026-10-01" and .data <= "2026-10-31") | .data]}')
ex(q, "On i a quina hora és l'assaig del 13 d'octubre?", "lloc:string,hora:string", 'first(.§[] | select(.data == "2026-10-13")) | {lloc: .lloc, hora: .hora}')
ex(q, "Quants assajos porta en Jordi i quants la Marta?", "jordi:integer,marta:integer", '{jordi: ([.§[] | select(.qui_dirigeix | ascii_downcase | contains("jordi"))] | length), marta: ([.§[] | select(.qui_dirigeix | ascii_downcase | contains("marta"))] | length)}')
ex(["assajos_cor", "repertori_banda"], "Quants assajos té el cor aquest mes i quantes cançons té la banda?", "assajos:integer,cancons:integer",
   '{assajos: ([.assajos_cor[] | select(.data >= "2026-10-01" and .data <= "2026-10-31")] | length), cancons: (.repertori_banda | length)}')
ex(None, "Quant val la quota del cor?", "euros:number", None)

# ---------------- T2 banda ----------------
q = "repertori_banda"
ex(q, "Qui canta Tramuntana?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "tramuntana")) | {qui: .qui_canta}')
ex(q, "Quant dura Una nit al Born?", "minuts:integer", 'first(.§[] | select((.titol | ascii_downcase) == "una nit al born")) | {minuts: .minuts}')
ex(q, "Quin estil és Pluja d'estiu?", "estil:string", 'first(.§[] | select((.titol | ascii_downcase) == "pluja d\'estiu")) | {estil: .estil}')
ex(q, "Quan toquem El meu poble?", "data:date", 'first(.§[] | select((.titol | ascii_downcase) == "el meu poble")) | {data: .data_concert}')
ex(q, "Qui s'encarrega de cantar Camins de ferro?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "camins de ferro")) | {qui: .qui_canta}')
ex(q, "Quina és la cançó de set minuts?", "titol:string", 'first(.§[] | select(.minuts == 7)) | {titol: .titol}')
ex(q, "Quin dia vam tocar Mediterràneo?", "data:date", 'first(.§[] | select((.titol | ascii_downcase) == "mediterràneo")) | {data: .data_concert}')
ex(q, "Quantes cançons tenim al repertori?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quantes rumbes portem?", "total:integer", '{total: ([.§[] | select((.estil | ascii_downcase) == "rumba")] | length)}')
ex(q, "Quantes cançons canta la Laia?", "total:integer", '{total: ([.§[] | select((.qui_canta | ascii_downcase) == "laia")] | length)}')
ex(q, "Quantes cançons toquem el 24 d'octubre?", "total:integer", '{total: ([.§[] | select(.data_concert == "2026-10-24")] | length)}')
ex(q, "Quants minuts de música tenim en total?", "minuts:integer", '{minuts: (([.§[] | .minuts] | add) // 0)}')
ex(q, "Quant dura el concert del 10 d'octubre?", "minuts:integer", '{minuts: (([.§[] | select(.data_concert == "2026-10-10") | .minuts] | add) // 0)}')
ex(q, "Quants minuts dura de mitjana una cançó de rock?", "minuts:number", '{minuts: ([.§[] | select((.estil | ascii_downcase) == "rock") | .minuts] | add / length)}')
ex(q, "Quants minuts canta en Pol en total?", "minuts:integer", '{minuts: (([.§[] | select((.qui_canta | ascii_downcase) == "pol") | .minuts] | add) // 0)}')
ex(q, "Quines cançons són de folk?", "titols:array", '{titols: [.§[] | select((.estil | ascii_downcase) == "folk") | .titol]}')
ex(q, "Quines cançons canta en Biel?", "titols:array", '{titols: [.§[] | select((.qui_canta | ascii_downcase) == "biel") | .titol]}')
ex(q, "Quines cançons duren menys de cinc minuts?", "titols:array", '{titols: [.§[] | select(.minuts < 5) | .titol]}')
ex(q, "Quins estils toquem?", "estils:array", '{estils: ([.§[] | .estil] | unique)}')
ex(q, "Quina és la cançó més llarga?", "titol:string,minuts:integer", '.§ | max_by(.minuts) | {titol: .titol, minuts: .minuts}')
ex(q, "Quina cançó és la més curta?", "titol:string,minuts:integer", '.§ | min_by(.minuts) | {titol: .titol, minuts: .minuts}')
ex(q, "Quan és el pròxim concert?", "data:date", '[.§[] | select(.data_concert >= "2026-10-09")] | min_by(.data_concert) | {data: .data_concert}')
ex(q, "Què toquem demà?", "titols:array", '{titols: [.§[] | select(.data_concert == "2026-10-10") | .titol]}')
ex(q, "Quantes cançons toquem aquesta setmana?", "total:integer", '{total: ([.§[] | select(.data_concert >= "2026-10-05" and .data_concert <= "2026-10-11")] | length)}')
ex(q, "Quants minuts de música tenim aquest mes?", "minuts:integer", '{minuts: (([.§[] | select(.data_concert >= "2026-10-01" and .data_concert <= "2026-10-31") | .minuts] | add) // 0)}')
ex(q, "Qui canta demà?", "cantants:array", '{cantants: ([.§[] | select(.data_concert == "2026-10-10") | .qui_canta] | unique)}')
ex(q, "Quina és la cançó més llarga i qui la canta?", "titol:string,qui:string", '.§ | max_by(.minuts) | {titol: .titol, qui: .qui_canta}')
ex(q, "Quantes cançons toquem el 7 de novembre i quant duren juntes?", "total:integer,minuts:integer", '{total: ([.§[] | select(.data_concert == "2026-11-07")] | length), minuts: (([.§[] | select(.data_concert == "2026-11-07") | .minuts] | add) // 0)}')
ex(["repertori_banda", "papers_obra"], "Quantes cançons té la banda i quants personatges té l'obra de teatre?", "cancons:integer,personatges:integer",
   '{cancons: (.repertori_banda | length), personatges: (.papers_obra | length)}')
ex(None, "Quant cobrem per concert?", "euros:number", None)

# ---------------- T3 teatre ----------------
q = "papers_obra"
ex(q, "Qui fa de Mercè?", "actor:string", 'first(.§[] | select((.personatge | ascii_downcase) == "mercè")) | {actor: .qui_el_fa}')
ex(q, "Quantes frases té el Notari?", "frases:integer", 'first(.§[] | select((.personatge | ascii_downcase) == "el notari")) | {frases: .frases}')
ex(q, "Quan assaja la Cambrera?", "data:date", 'first(.§[] | select((.personatge | ascii_downcase) == "la cambrera")) | {data: .proper_assaig}')
ex(q, "Ja té vestit el Marquès?", "te_vestit:boolean", 'first(.§[] | select((.personatge | ascii_downcase) == "el marquès")) | {te_vestit: .ja_te_vestit}')
ex(q, "Amb qui surt la Tia Roser?", "amb_qui:array", 'first(.§[] | select((.personatge | ascii_downcase) == "tia roser")) | {amb_qui: .amb_qui_surt}')
ex(q, "Qui fa de Jove Pere?", "actor:string", 'first(.§[] | select((.personatge | ascii_downcase) == "jove pere")) | {actor: .qui_el_fa}')
ex(q, "Quin personatge fa la Teresa?", "personatge:string", 'first(.§[] | select(.qui_el_fa | ascii_downcase | contains("teresa"))) | {personatge: .personatge}')
ex(q, "Quants personatges té l'obra?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quanta gent ja té el vestit?", "total:integer", '{total: ([.§[] | select(.ja_te_vestit == true)] | length)}')
ex(q, "Quants personatges comparteixen escena amb l'Anna Roca?", "total:integer", '{total: ([.§[] | select(any(.amb_qui_surt[]; ascii_downcase == "anna roca"))] | length)}')
ex(q, "Quants personatges assagen el 12 d'octubre?", "total:integer", '{total: ([.§[] | select(.proper_assaig == "2026-10-12")] | length)}')
ex(q, "Quantes frases hi ha en total a l'obra?", "frases:integer", '{frases: (([.§[] | .frases] | add) // 0)}')
ex(q, "Quantes frases té de mitjana cada personatge?", "frases:number", '{frases: ([.§[] | .frases] | add / length)}')
ex(q, "Quantes frases sumen els personatges que ja tenen vestit?", "frases:integer", '{frases: (([.§[] | select(.ja_te_vestit == true) | .frases] | add) // 0)}')
ex(q, "Quantes frases s'assagen el 14 d'octubre?", "frases:integer", '{frases: (([.§[] | select(.proper_assaig == "2026-10-14") | .frases] | add) // 0)}')
ex(q, "Qui encara no té vestit?", "actors:array", '{actors: [.§[] | select(.ja_te_vestit == false) | .qui_el_fa]}')
ex(q, "Quins personatges surten amb la Lola Martí?", "personatges:array", '{personatges: [.§[] | select(any(.amb_qui_surt[]; ascii_downcase == "lola martí")) | .personatge]}')
ex(q, "Quins personatges tenen més de 80 frases?", "personatges:array", '{personatges: [.§[] | select(.frases > 80) | .personatge]}')
ex(q, "Qui assaja el 19 d'octubre?", "actors:array", '{actors: [.§[] | select(.proper_assaig == "2026-10-19") | .qui_el_fa]}')
ex(q, "Qui té més frases?", "qui:string,frases:integer", '.§ | max_by(.frases) | {qui: .qui_el_fa, frases: .frases}')
ex(q, "Quin personatge té menys frases?", "personatge:string,frases:integer", '.§ | min_by(.frases) | {personatge: .personatge, frases: .frases}')
ex(q, "Quan s'acaben els assajos?", "data:date", '.§ | max_by(.proper_assaig) | {data: .proper_assaig}')
ex(q, "Qui assaja avui?", "qui:string", 'first(.§[] | select(.proper_assaig == "2026-10-09")) | {qui: .qui_el_fa}')
ex(q, "Quin personatge assaja demà?", "personatge:string", 'first(.§[] | select(.proper_assaig == "2026-10-10")) | {personatge: .personatge}')
ex(q, "Quants personatges assagen la setmana que ve?", "total:integer", '{total: ([.§[] | select(.proper_assaig >= "2026-10-12" and .proper_assaig <= "2026-10-18")] | length)}')
ex(q, "Quantes frases s'assagen aquesta setmana?", "frases:integer", '{frases: (([.§[] | select(.proper_assaig >= "2026-10-05" and .proper_assaig <= "2026-10-11") | .frases] | add) // 0)}')
ex(q, "Qui fa de Mercè i quantes frases ha de dir?", "actor:string,frases:integer", 'first(.§[] | select((.personatge | ascii_downcase) == "mercè")) | {actor: .qui_el_fa, frases: .frases}')
ex(q, "Quants personatges tenen vestit i quants no?", "amb_vestit:integer,sense_vestit:integer", '{amb_vestit: ([.§[] | select(.ja_te_vestit == true)] | length), sense_vestit: ([.§[] | select(.ja_te_vestit == false)] | length)}')
ex(["papers_obra", "pelis_cineclub"], "Quants personatges té l'obra i quantes pelis hi ha al cineclub?", "personatges:integer,pelis:integer",
   '{personatges: (.papers_obra | length), pelis: (.pelis_cineclub | length)}')
ex(None, "On és l'estrena de l'obra?", "lloc:string", None)

# ---------------- T4 cineclub ----------------
q = "pelis_cineclub"
ex(q, "Qui va dirigir Dies d'agost?", "director:string", 'first(.§[] | select((.titol | ascii_downcase) == "dies d\'agost")) | {director: .direccio}')
ex(q, "Quan fem Sis dies corrents?", "data:date", 'first(.§[] | select((.titol | ascii_downcase) == "sis dies corrents")) | {data: .dia}')
ex(q, "Quant dura Alcarràs?", "minuts:integer", 'first(.§[] | select((.titol | ascii_downcase) == "alcarràs")) | {minuts: .minuts}')
ex(q, "Qui proposa El cosmonauta?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "el cosmonauta")) | {qui: .qui_la_proposa}')
ex(q, "Quina peli veiem el 30 d'octubre?", "titol:string", 'first(.§[] | select(.dia == "2026-10-30")) | {titol: .titol}')
ex(q, "Ja hem vist Pa negre?", "vista:boolean", 'first(.§[] | select((.titol | ascii_downcase) == "pa negre")) | {vista: .ja_vista}')
ex(q, "Qui va proposar Estiu 1993?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "estiu 1993")) | {qui: .qui_la_proposa}')
ex(q, "Quantes pelis de la Carla Simón hem vist?", "total:integer", '{total: ([.§[] | select((.direccio | ascii_downcase | contains("carla")) and .ja_vista == true)] | length)}')
ex(q, "Quantes pelis ens queden per veure?", "total:integer", '{total: ([.§[] | select(.ja_vista == false)] | length)}')
ex(q, "Quantes pelis ha proposat la Carme?", "total:integer", '{total: ([.§[] | select((.qui_la_proposa | ascii_downcase) == "carme")] | length)}')
ex(q, "Quantes pelis hi ha a la llista?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quants minuts de cinema hem fet fins ara?", "minuts:integer", '{minuts: (([.§[] | select(.ja_vista == true) | .minuts] | add) // 0)}')
ex(q, "Quant dura de mitjana una peli?", "minuts:number", '{minuts: ([.§[] | .minuts] | add / length)}')
ex(q, "Quants minuts sumen les pelis que ha triat la Joana?", "minuts:integer", '{minuts: (([.§[] | select((.qui_la_proposa | ascii_downcase) == "joana") | .minuts] | add) // 0)}')
ex(q, "Quant dura de mitjana una peli de la Mar Coll?", "minuts:number", '{minuts: ([.§[] | select(.direccio | ascii_downcase | contains("mar coll")) | .minuts] | add / length)}')
ex(q, "Quines pelis ha dirigit la Carla Simón?", "titols:array", '{titols: [.§[] | select(.direccio | ascii_downcase | contains("carla simón")) | .titol]}')
ex(q, "Quines pelis duren menys de cent minuts?", "titols:array", '{titols: [.§[] | select(.minuts < 100) | .titol]}')
ex(q, "Quines pelis encara no hem vist?", "titols:array", '{titols: [.§[] | select(.ja_vista == false) | .titol]}')
ex(q, "Quins directors tenim al cicle?", "directors:array", '{directors: ([.§[] | .direccio] | unique)}')
ex(q, "Quina és la peli més llarga?", "titol:string,minuts:integer", '.§ | max_by(.minuts) | {titol: .titol, minuts: .minuts}')
ex(q, "Quina és la peli més curta?", "titol:string,minuts:integer", '.§ | min_by(.minuts) | {titol: .titol, minuts: .minuts}')
ex(q, "Quina va ser l'última peli que vam veure?", "titol:string,dia:date", '[.§[] | select(.ja_vista == true)] | max_by(.dia) | {titol: .titol, dia: .dia}')
ex(q, "Quina peli veiem avui?", "titol:string", 'first(.§[] | select(.dia == "2026-10-09")) | {titol: .titol}')
ex(q, "Quines pelis veiem aquest mes?", "titols:array", '{titols: [.§[] | select(.dia >= "2026-10-01" and .dia <= "2026-10-31") | .titol]}')
ex(q, "Quantes pelis veiem la setmana que ve?", "total:integer", '{total: ([.§[] | select(.dia >= "2026-10-12" and .dia <= "2026-10-18")] | length)}')
ex(q, "Quina peli vam veure la setmana passada?", "titol:string", 'first(.§[] | select(.dia >= "2026-09-28" and .dia <= "2026-10-04")) | {titol: .titol}')
ex(q, "Qui dirigeix Alcarràs i quant dura?", "director:string,minuts:integer", 'first(.§[] | select((.titol | ascii_downcase) == "alcarràs")) | {director: .direccio, minuts: .minuts}')
ex(q, "Quantes pelis hem vist ja i quantes en falten?", "vistes:integer,per_veure:integer", '{vistes: ([.§[] | select(.ja_vista == true)] | length), per_veure: ([.§[] | select(.ja_vista == false)] | length)}')
ex(["pelis_cineclub", "llibres_club"], "Quantes pelis hi ha al cineclub i quants llibres al club de lectura?", "pelis:integer,llibres:integer",
   '{pelis: (.pelis_cineclub | length), llibres: (.llibres_club | length)}')
ex(None, "Quina nota li ha posat la gent a Alcarràs?", "nota:number", None)

# ---------------- T5 llibres ----------------
q = "llibres_club"
ex(q, "Quantes pàgines té Solitud?", "pagines:integer", 'first(.§[] | select((.titol | ascii_downcase) == "solitud")) | {pagines: .pagines}')
ex(q, "Qui va proposar Pedra de tartera?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "pedra de tartera")) | {qui: .qui_el_proposa}')
ex(q, "Qui ha escrit Canto jo i la muntanya balla?", "autora:string", 'first(.§[] | select((.titol | ascii_downcase) == "canto jo i la muntanya balla")) | {autora: .autoria}')
ex(q, "Quin dia parlem de Terra baixa?", "data:date", 'first(.§[] | select((.titol | ascii_downcase) == "terra baixa")) | {data: .data_trobada}')
ex(q, "Qui ha acabat el Mecanoscrit del segon origen?", "lectors:array", 'first(.§[] | select((.titol | ascii_downcase) == "mecanoscrit del segon origen")) | {lectors: .qui_l_ha_acabat}')
ex(q, "Quin llibre comentem el 25 de setembre?", "titol:string", 'first(.§[] | select(.data_trobada == "2026-09-25")) | {titol: .titol}')
ex(q, "Qui va escriure Mirall trencat?", "autora:string", 'first(.§[] | select((.titol | ascii_downcase) == "mirall trencat")) | {autora: .autoria}')
ex(q, "Quants llibres tenim a la llista?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quants llibres ha proposat la Roser?", "total:integer", '{total: ([.§[] | select((.qui_el_proposa | ascii_downcase) == "roser")] | length)}')
ex(q, "Quants llibres tenen més de 300 pàgines?", "total:integer", '{total: ([.§[] | select(.pagines > 300)] | length)}')
ex(q, "Quants llibres ha acabat el Pau?", "total:integer", '{total: ([.§[] | select(any(.qui_l_ha_acabat[]; ascii_downcase == "pau"))] | length)}')
ex(q, "Quantes pàgines hem comentat en total fins avui?", "pagines:integer", '{pagines: (([.§[] | select(.data_trobada <= "2026-10-09") | .pagines] | add) // 0)}')
ex(q, "Quantes pàgines té de mitjana un llibre del club?", "pagines:number", '{pagines: ([.§[] | .pagines] | add / length)}')
ex(q, "Quantes pàgines sumen els llibres que ha triat l'Elisenda?", "pagines:integer", '{pagines: (([.§[] | select((.qui_el_proposa | ascii_downcase) == "elisenda") | .pagines] | add) // 0)}')
ex(q, "Quantes pàgines tenen de mitjana els llibres de la Roser?", "pagines:number", '{pagines: ([.§[] | select((.qui_el_proposa | ascii_downcase) == "roser") | .pagines] | add / length)}')
ex(q, "Quins llibres ha acabat l'Elisenda?", "titols:array", '{titols: [.§[] | select(any(.qui_l_ha_acabat[]; ascii_downcase == "elisenda")) | .titol]}')
ex(q, "Quins llibres tenen menys de 200 pàgines?", "titols:array", '{titols: [.§[] | select(.pagines < 200) | .titol]}')
ex(q, "Qui ha proposat llibres?", "persones:array", '{persones: ([.§[] | .qui_el_proposa] | unique)}')
ex(q, "Quins llibres ens queden per comentar?", "titols:array", '{titols: [.§[] | select(.data_trobada > "2026-10-09") | .titol]}')
ex(q, "Quin és el llibre més gruixut?", "titol:string,pagines:integer", '.§ | max_by(.pagines) | {titol: .titol, pagines: .pagines}')
ex(q, "Quin és el proper llibre a comentar?", "titol:string,data:date", '[.§[] | select(.data_trobada >= "2026-10-09")] | min_by(.data_trobada) | {titol: .titol, data: .data_trobada}')
ex(q, "Quin va ser l'últim llibre que vam comentar?", "titol:string", '[.§[] | select(.data_trobada <= "2026-10-09")] | max_by(.data_trobada) | {titol: .titol}')
ex(q, "Quin llibre comentem la setmana que ve?", "titol:string", 'first(.§[] | select(.data_trobada >= "2026-10-12" and .data_trobada <= "2026-10-18")) | {titol: .titol}')
ex(q, "Quantes trobades tenim aquest mes?", "total:integer", '{total: ([.§[] | select(.data_trobada >= "2026-10-01" and .data_trobada <= "2026-10-31")] | length)}')
ex(q, "De quin llibre vam parlar la setmana passada?", "titol:string", 'first(.§[] | select(.data_trobada >= "2026-09-28" and .data_trobada <= "2026-10-04")) | {titol: .titol}')
ex(q, "Quantes pàgines sumen els llibres d'aquest mes?", "pagines:integer", '{pagines: (([.§[] | select(.data_trobada >= "2026-10-01" and .data_trobada <= "2026-10-31") | .pagines] | add) // 0)}')
ex(q, "Qui va escriure Solitud i quantes pàgines té?", "autor:string,pagines:integer", 'first(.§[] | select((.titol | ascii_downcase) == "solitud")) | {autor: .autoria, pagines: .pagines}')
ex(q, "Quants llibres ha triat la Roser i quants l'Elisenda?", "roser:integer,elisenda:integer", '{roser: ([.§[] | select((.qui_el_proposa | ascii_downcase) == "roser")] | length), elisenda: ([.§[] | select((.qui_el_proposa | ascii_downcase) == "elisenda")] | length)}')
ex(["llibres_club", "fotos_concurs"], "Quants llibres tenim al club i quantes fotos s'han presentat al concurs?", "llibres:integer,fotos:integer",
   '{llibres: (.llibres_club | length), fotos: (.fotos_concurs | length)}')
ex(None, "Quant costa comprar el proper llibre?", "euros:number", None)

# ---------------- T6 fotos ----------------
q = "fotos_concurs"
ex(q, "Quants vots té Castellers a Valls?", "vots:integer", 'first(.§[] | select((.titol | ascii_downcase) == "castellers a valls")) | {vots: .vots}')
ex(q, "Qui ha fet La iaia Pepa?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "la iaia pepa")) | {qui: .qui_l_ha_feta}')
ex(q, "De quina categoria és Neu al Pedraforca?", "categoria:string", 'first(.§[] | select((.titol | ascii_downcase) == "neu al pedraforca")) | {categoria: .categoria}')
ex(q, "Quan es va enviar Mans de ceramista?", "data:date", 'first(.§[] | select((.titol | ascii_downcase) == "mans de ceramista")) | {data: .data_enviament}')
ex(q, "És finalista Capvespre al delta?", "finalista:boolean", 'first(.§[] | select((.titol | ascii_downcase) == "capvespre al delta")) | {finalista: .es_finalista}')
ex(q, "Quina foto es va enviar el 8 d'octubre?", "titol:string", 'first(.§[] | select(.data_enviament == "2026-10-08")) | {titol: .titol}')
ex(q, "Qui és l'autor de Pluja a Gràcia?", "qui:string", 'first(.§[] | select((.titol | ascii_downcase) == "pluja a gràcia")) | {qui: .qui_l_ha_feta}')
ex(q, "Quantes fotos s'han presentat?", "total:integer", '{total: (.§ | length)}')
ex(q, "Quantes fotos ha enviat la Laia?", "total:integer", '{total: ([.§[] | select((.qui_l_ha_feta | ascii_downcase) | contains("laia"))] | length)}')
ex(q, "Quantes fotos hi ha de retrat?", "total:integer", '{total: ([.§[] | select((.categoria | ascii_downcase) == "retrat")] | length)}')
ex(q, "Quantes fotos són finalistes?", "total:integer", '{total: ([.§[] | select(.es_finalista == true)] | length)}')
ex(q, "Quants vots té en Joan en total?", "vots:integer", '{vots: (([.§[] | select(.qui_l_ha_feta | ascii_downcase | contains("joan")) | .vots] | add) // 0)}')
ex(q, "Quants vots tenen de mitjana les fotos de carrer?", "vots:number", '{vots: ([.§[] | select((.categoria | ascii_downcase) == "carrer") | .vots] | add / length)}')
ex(q, "Quants vots sumen les fotos de paisatge?", "vots:integer", '{vots: (([.§[] | select((.categoria | ascii_downcase) == "paisatge") | .vots] | add) // 0)}')
ex(q, "Quants vots hi ha en total?", "vots:integer", '{vots: (([.§[] | .vots] | add) // 0)}')
ex(q, "Quines fotos són finalistes?", "titols:array", '{titols: [.§[] | select(.es_finalista == true) | .titol]}')
ex(q, "Quines fotos ha fet la Neus?", "titols:array", '{titols: [.§[] | select(.qui_l_ha_feta | ascii_downcase | contains("neus")) | .titol]}')
ex(q, "Quines fotos tenen més de 35 vots?", "titols:array", '{titols: [.§[] | select(.vots > 35) | .titol]}')
ex(q, "Quines categories hi ha al concurs?", "categories:array", '{categories: ([.§[] | .categoria] | unique)}')
ex(q, "Quina foto guanya ara mateix?", "titol:string,vots:integer", '.§ | max_by(.vots) | {titol: .titol, vots: .vots}')
ex(q, "Quina foto té menys vots?", "titol:string,vots:integer", '.§ | min_by(.vots) | {titol: .titol, vots: .vots}')
ex(q, "Quina és l'última foto que ha arribat?", "titol:string", '[.§[] | select(.data_enviament <= "2026-10-09")] | max_by(.data_enviament) | {titol: .titol}')
ex(q, "Quantes fotos han arribat avui?", "total:integer", '{total: ([.§[] | select(.data_enviament == "2026-10-09")] | length)}')
ex(q, "Quines fotos han arribat aquesta setmana?", "titols:array", '{titols: [.§[] | select(.data_enviament >= "2026-10-05" and .data_enviament <= "2026-10-11") | .titol]}')
ex(q, "Quantes fotos es van enviar la setmana passada?", "total:integer", '{total: ([.§[] | select(.data_enviament >= "2026-09-28" and .data_enviament <= "2026-10-04")] | length)}')
ex(q, "Quants vots tenen les fotos enviades els últims 7 dies?", "vots:integer", '{vots: (([.§[] | select(.data_enviament >= "2026-10-03" and .data_enviament <= "2026-10-09") | .vots] | add) // 0)}')
ex(q, "Qui ha fet Castellers a Valls i quants vots té?", "qui:string,vots:integer", 'first(.§[] | select((.titol | ascii_downcase) == "castellers a valls")) | {qui: .qui_l_ha_feta, vots: .vots}')
ex(q, "Quantes fotos de paisatge hi ha i quants vots sumen?", "total:integer,vots:integer", '{total: ([.§[] | select((.categoria | ascii_downcase) == "paisatge")] | length), vots: (([.§[] | select((.categoria | ascii_downcase) == "paisatge") | .vots] | add) // 0)}')
ex(["fotos_concurs", "assajos_cor"], "Quantes fotos s'han presentat al concurs i quants assajos té el cor?", "fotos:integer,assajos:integer",
   '{fotos: (.fotos_concurs | length), assajos: (.assajos_cor | length)}')
ex(None, "Qui és al jurat del concurs?", "nom:string", None)

# ---------------- verify ----------------
def check_type(v, p):
    t = p["type"]
    if t == "string": return isinstance(v, str)
    if t == "number": return isinstance(v, (int, float)) and not isinstance(v, bool)
    if t == "integer": return isinstance(v, int) and not isinstance(v, bool)
    if t == "boolean": return isinstance(v, bool)
    if t == "array": return isinstance(v, list) and all(isinstance(x, str) for x in v)


kept = []
for e in examples:
    if e["filter"] is None:
        kept.append(e)
        continue
    inp = {n: data[n] for n in e["queries"]}
    r = subprocess.run(["jq", "-c", e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    out = None
    if ok:
        try:
            out = json.loads(r.stdout)
            sp = e["schema"]["properties"]
            ok = isinstance(out, dict) and set(out) == set(sp) and all(out[k] is not None and check_type(out[k], sp[k]) for k in sp)
        except Exception:
            ok = False
    print(("OK  " if ok else "BAD ") + e["question"] + "  ->  " + (r.stdout.strip() if ok else r.stderr.strip() + r.stdout.strip()))
    (kept if ok else dropped).append(e)

json.dump({"date": D, "tools": tools, "examples": kept},
          open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t03.json", "w"), ensure_ascii=False, indent=1)
print("done", len(kept), "dropped", len(dropped))
