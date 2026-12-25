import json
TY={"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},"a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
def mk(alias):
    out=[]
    def ex(q,props,queries,filt):
        if filt is not None: filt=filt.replace("§",alias)
        pr={}
        for p in props.split():
            n,t=p.split(":"); pr[n]=TY[t]
        out.append({"question":q,"schema":{"type":"object","properties":pr,"required":list(pr)},"queries":queries if filt is not None else [],"filter":filt})
    return out,ex
def R(keys,rows): return [dict(zip(keys,r)) for r in rows]
tools=[];ALL=[]
def tool(name,qn,desc,keys,rows):
    tools.append({"name":name,"queries":[{"name":qn,"description":desc,"records":R(keys,rows)}]})
    out,ex=mk("."+qn); ALL.append(out); return ex
# ---------- 1 coop
ex=tool("Cooperativa d'aliments","comandes_coop","Torna les comandes de la cooperativa: qui la fa, producte, quilos, euros, dia de recollida i si està pagada.",
["qui","producte","quantitat_kg","euros","data_recollida","pagada"],[
["Marta","patates",10,12.5,"2027-02-05",True],["Pau","ous",3,9.0,"2027-02-08",True],["Jordi","oli d'oliva",5,42.0,"2027-02-10",False],
["Núria","llenties",4,11.5,"2027-02-11",True],["Laia","taronges",8,10.5,"2027-02-13",False],["Marta","ous",2,6.0,"2027-02-19",False],
["Oriol","farina",10,9.5,"2027-02-15",True],["Montse","patates",6,7.5,"2027-01-29",True],["Pau","taronges",5,6.5,"2027-02-17",False],["Jordi","llenties",1.5,5.5,"2027-02-03",True]])
ex("Quan ha de passar a recollir la Núria?","dia_recollida:d",["comandes_coop"],'first(§[] | select((.qui | ascii_downcase) == "núria")) | {dia_recollida: .data_recollida}')
ex("Quant val la comanda d'oli?","euros:n",["comandes_coop"],'first(§[] | select(.producte | ascii_downcase | contains("oli"))) | {euros: .euros}')
ex("El Jordi ja ha pagat l'oli?","pagat:b",["comandes_coop"],'first(§[] | select((.qui | ascii_downcase) == "jordi" and (.producte | ascii_downcase | contains("oli")))) | {pagat: .pagada}')
ex("Qui s'ha demanat la farina?","persona:s",["comandes_coop"],'first(§[] | select(.producte | ascii_downcase | contains("farina"))) | {persona: .qui}')
ex("quants quilos de llenties ha demanat el jordi","quilos:n",["comandes_coop"],'first(§[] | select((.qui | ascii_downcase) == "jordi" and (.producte | ascii_downcase | contains("llenties")))) | {quilos: .quantitat_kg}')
ex("Quin dia es recullen les taronges de la Laia?","dia:d",["comandes_coop"],'first(§[] | select((.qui | ascii_downcase) == "laia" and (.producte | ascii_downcase | contains("taronges")))) | {dia: .data_recollida}')
ex("Què ha demanat la Montse?","producte:s",["comandes_coop"],'first(§[] | select((.qui | ascii_downcase) == "montse")) | {producte: .producte}')
ex("Quantes comandes hi ha en total?","total:i",["comandes_coop"],'{total: (§ | length)}')
ex("Quantes comandes encara no s'han pagat?","total:i",["comandes_coop"],'{total: ([§[] | select(.pagada | not)] | length)}')
ex("quantes comandes porten ous?","total:i",["comandes_coop"],'{total: ([§[] | select(.producte | ascii_downcase | contains("ous"))] | length)}')
ex("Quantes comandes ha fet en Pau?","total:i",["comandes_coop"],'{total: ([§[] | select((.qui | ascii_downcase) == "pau")] | length)}')
ex("Quants diners falten per cobrar?","euros:n",["comandes_coop"],'{euros: (([§[] | select(.pagada | not) | .euros] | add) // 0)}')
ex("Quants quilos de patates s'han demanat?","quilos:n",["comandes_coop"],'{quilos: (([§[] | select(.producte | ascii_downcase | contains("patates")) | .quantitat_kg] | add) // 0)}')
ex("Quin és el preu mitjà d'una comanda?","euros:n",["comandes_coop"],'{euros: ([§[] | .euros] | add / length)}')
ex("Quants euros ha gastat la Marta en total?","euros:n",["comandes_coop"],'{euros: (([§[] | select((.qui | ascii_downcase) == "marta") | .euros] | add) // 0)}')
ex("Qui té comandes sense pagar?","noms:a",["comandes_coop"],'{noms: [§[] | select(.pagada | not) | .qui]}')
ex("Qui ha demanat més de 5 quilos?","noms:a",["comandes_coop"],'{noms: [§[] | select(.quantitat_kg > 5) | .qui]}')
ex("Digue'm els productes que costen menys de 7 euros","productes:a",["comandes_coop"],'{productes: [§[] | select(.euros < 7) | .producte]}')
ex("Qui ja ha pagat la seva comanda?","noms:a",["comandes_coop"],'{noms: [§[] | select(.pagada) | .qui]}')
ex("Quina és la comanda més cara?","qui:s producte:s",["comandes_coop"],'§ | max_by(.euros) | {qui: .qui, producte: .producte}')
ex("Qui ha demanat menys quilos?","qui:s quilos:n",["comandes_coop"],'§ | min_by(.quantitat_kg) | {qui: .qui, quilos: .quantitat_kg}')
ex("Quina va ser l'última comanda que ja s'ha recollit?","qui:s producte:s",["comandes_coop"],'[§[] | select(.data_recollida <= "2027-02-12")] | max_by(.data_recollida) | {qui: .qui, producte: .producte}')
ex("Quantes comandes es recullen demà?","total:i",["comandes_coop"],'{total: ([§[] | select(.data_recollida == "2027-02-13")] | length)}')
ex("Què es va recollir ahir?","productes:a",["comandes_coop"],'{productes: [§[] | select(.data_recollida == "2027-02-11") | .producte]}')
ex("Quants euros de comandes es recullen aquesta setmana?","euros:n",["comandes_coop"],'{euros: (([§[] | select(.data_recollida >= "2027-02-08" and .data_recollida <= "2027-02-14") | .euros] | add) // 0)}')
ex("Qui ha de recollir la setmana que ve?","noms:a",["comandes_coop"],'{noms: [§[] | select(.data_recollida >= "2027-02-15" and .data_recollida <= "2027-02-21") | .qui]}')
ex("Quantes comandes hi ha i quants euros sumen?","total:i euros:n",["comandes_coop"],'{total: (§ | length), euros: ([§[] | .euros] | add)}')
ex("Quina és la comanda més barata i de qui és?","qui:s euros:n",["comandes_coop"],'§ | min_by(.euros) | {qui: .qui, euros: .euros}')
ex("Quin telèfon té la Laia?","telefon:s",[],None)
# ---------- 2 nevera
ex=tool("Nevera comunitària","nevera","Torna els aliments de la nevera comunitària: aliment, qui l'ha deixat, racions, dia que caduca, barri i si ja s'ha recollit.",
["aliment","qui_ho_deixa","racions","caduca","lloc","recollit"],[
["Croquetes","Anna",12,"2027-02-14","Gràcia",False],["Llet","Ramon",6,"2027-02-18","Sants",False],["Pa de pagès","Anna",4,"2027-02-11","Gràcia",True],
["Amanida de cigrons","Sílvia",5,"2027-02-13","Poblenou",False],["Iogurts","Ramon",8,"2027-02-20","Sants",True],["Pastís de poma","Carles",10,"2027-02-10","Poblenou",True],
["Llenties cuites","Sílvia",6,"2027-02-16","Gràcia",False],["Fruita variada","Carles",15,"2027-02-12","Sants",False],["Formatge fresc","Berta",3,"2027-02-25","Poblenou",False],["Sopa de verdures","Berta",7,"2027-02-09","Gràcia",True]])
ex("Quan caduquen les croquetes?","caduca:d",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("croquetes"))) | {caduca: .caduca}')
ex("Qui ha deixat el formatge?","persona:s",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("formatge"))) | {persona: .qui_ho_deixa}')
ex("On és l'amanida de cigrons?","barri:s",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("amanida"))) | {barri: .lloc}')
ex("Quantes racions de llet queden?","racions:i",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("llet"))) | {racions: .racions}')
ex("Algú s'ha endut la sopa?","recollida:b",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("sopa"))) | {recollida: .recollit}')
ex("Quin dia caduca el pa de pagès?","dia:d",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("pa de pagès"))) | {dia: .caduca}')
ex("Qui ha portat les llenties?","qui:s",["nevera"],'first(§[] | select(.aliment | ascii_downcase | contains("llenties"))) | {qui: .qui_ho_deixa}')
ex("Quants aliments hi ha a la nevera?","total:i",["nevera"],'{total: (§ | length)}')
ex("Quantes coses hi ha a Gràcia?","total:i",["nevera"],'{total: ([§[] | select(.lloc | ascii_downcase | contains("gràcia"))] | length)}')
ex("Quantes coses no s'han recollit encara?","total:i",["nevera"],'{total: ([§[] | select(.recollit | not)] | length)}')
ex("Quantes coses ha deixat l'Anna?","total:i",["nevera"],'{total: ([§[] | select((.qui_ho_deixa | ascii_downcase) == "anna")] | length)}')
ex("Quantes racions hi ha en total?","racions:i",["nevera"],'{racions: ([§[] | .racions] | add)}')
ex("Quantes racions queden per endur-se?","racions:i",["nevera"],'{racions: (([§[] | select(.recollit | not) | .racions] | add) // 0)}')
ex("De mitjana, quantes racions té cada cosa?","racions:n",["nevera"],'{racions: ([§[] | .racions] | add / length)}')
ex("Quantes racions ha deixat en Ramon?","racions:i",["nevera"],'{racions: (([§[] | select((.qui_ho_deixa | ascii_downcase) == "ramon") | .racions] | add) // 0)}')
ex("Què hi ha a Sants?","aliments:a",["nevera"],'{aliments: [§[] | select(.lloc | ascii_downcase | contains("sants")) | .aliment]}')
ex("Què ha caducat ja o caduca avui?","aliments:a",["nevera"],'{aliments: [§[] | select(.caduca <= "2027-02-12") | .aliment]}')
ex("Qui ha deixat coses de més de 8 racions?","noms:a",["nevera"],'{noms: ([§[] | select(.racions > 8) | .qui_ho_deixa] | unique)}')
ex("Què puc agafar a Poblenou?","aliments:a",["nevera"],'{aliments: [§[] | select((.lloc | ascii_downcase | contains("poblenou")) and (.recollit | not)) | .aliment]}')
ex("Què caduca més tard?","aliment:s caduca:d",["nevera"],'§ | max_by(.caduca) | {aliment: .aliment, caduca: .caduca}')
ex("Quin aliment té menys racions?","aliment:s racions:i",["nevera"],'§ | min_by(.racions) | {aliment: .aliment, racions: .racions}')
ex("Què és el següent que caduca a partir d'avui?","aliment:s caduca:d",["nevera"],'[§[] | select(.caduca >= "2027-02-12")] | min_by(.caduca) | {aliment: .aliment, caduca: .caduca}')
ex("Què caduca demà?","aliments:a",["nevera"],'{aliments: [§[] | select(.caduca == "2027-02-13") | .aliment]}')
ex("Quantes coses van caducar ahir?","total:i",["nevera"],'{total: ([§[] | select(.caduca == "2027-02-11")] | length)}')
ex("Què caduca aquesta setmana?","aliments:a",["nevera"],'{aliments: [§[] | select(.caduca >= "2027-02-08" and .caduca <= "2027-02-14") | .aliment]}')
ex("Quantes racions caduquen la setmana que ve?","racions:i",["nevera"],'{racions: (([§[] | select(.caduca >= "2027-02-15" and .caduca <= "2027-02-21") | .racions] | add) // 0)}')
ex("Quants aliments hi ha i quantes racions fan?","total:i racions:i",["nevera"],'{total: (§ | length), racions: ([§[] | .racions] | add)}')
ex("Qui ha deixat l'aliment amb més racions i quin és?","qui:s aliment:s",["nevera"],'§ | max_by(.racions) | {qui: .qui_ho_deixa, aliment: .aliment}')
ex("A quina hora obre la nevera de Sants?","hora:s",[],None)
# ---------- 3 forn
ex=tool("Comandes del forn","comandes_forn","Torna les comandes del forn de pa: client, producte, unitats, euros, dia d'entrega i estat (pendent o entregat).",
["client","producte","unitats","euros","dia_entrega","estat"],[
["Escola Bressol Els Pins","pa de motlle",30,45.0,"2027-02-12","pendent"],["Bar Cal Pere","barres de pa",40,32.0,"2027-02-11","entregat"],
["Mercè Soler","coca de rovell",2,18.0,"2027-02-14","pendent"],["Josep Vidal","croissants",24,28.5,"2027-02-13","pendent"],
["Associació de Veïns","magdalenes",60,54.0,"2027-02-20","pendent"],["Bar Cal Pere","barres de pa",40,32.0,"2027-02-08","entregat"],
["Cristina Pons","pastissos de nata",3,36.0,"2027-02-16","pendent"],["Escola Bressol Els Pins","pa de motlle",30,45.0,"2027-02-05","entregat"],
["Mercè Soler","croissants",12,14.5,"2027-02-03","entregat"],["Josep Vidal","panets de llet",36,21.0,"2027-02-19","pendent"]])
ex("Quan s'ha d'entregar la coca de rovell?","dia:d",["comandes_forn"],'first(§[] | select(.producte | ascii_downcase | contains("coca"))) | {dia: .dia_entrega}')
ex("Quant val la comanda de magdalenes?","euros:n",["comandes_forn"],'first(§[] | select(.producte | ascii_downcase | contains("magdalenes"))) | {euros: .euros}')
ex("Quantes unitats de pastissos ha demanat la Cristina?","unitats:i",["comandes_forn"],'first(§[] | select((.client | ascii_downcase | contains("cristina")) and (.producte | ascii_downcase | contains("pastissos")))) | {unitats: .unitats}')
ex("Per a qui són els panets de llet?","client:s",["comandes_forn"],'first(§[] | select(.producte | ascii_downcase | contains("panets"))) | {client: .client}')
ex("Com va la comanda de coca de la Mercè?","estat:s",["comandes_forn"],'first(§[] | select((.client | ascii_downcase | contains("mercè")) and (.producte | ascii_downcase | contains("coca")))) | {estat: .estat}')
ex("Què ha encarregat l'associació?","producte:s",["comandes_forn"],'first(§[] | select(.client | ascii_downcase | contains("associació"))) | {producte: .producte}')
ex("Quan vol els croissants en Josep?","dia:d",["comandes_forn"],'first(§[] | select((.client | ascii_downcase | contains("josep")) and (.producte | ascii_downcase | contains("croissants")))) | {dia: .dia_entrega}')
ex("Quantes comandes tenim?","total:i",["comandes_forn"],'{total: (§ | length)}')
ex("Quantes comandes falta entregar?","total:i",["comandes_forn"],'{total: ([§[] | select(.estat == "pendent")] | length)}')
ex("Quantes comandes ha fet el Bar Cal Pere?","total:i",["comandes_forn"],'{total: ([§[] | select(.client | ascii_downcase | contains("cal pere"))] | length)}')
ex("quantes comandes porten croissants?","total:i",["comandes_forn"],'{total: ([§[] | select(.producte | ascii_downcase | contains("croissants"))] | length)}')
ex("Quant hem de cobrar de lo que encara no s'ha entregat?","euros:n",["comandes_forn"],'{euros: (([§[] | select(.estat == "pendent") | .euros] | add) // 0)}')
ex("Quantes unitats de pa de motlle s'han demanat?","unitats:i",["comandes_forn"],'{unitats: (([§[] | select(.producte | ascii_downcase | contains("pa de motlle")) | .unitats] | add) // 0)}')
ex("Quin és l'import mitjà d'una comanda?","euros:n",["comandes_forn"],'{euros: ([§[] | .euros] | add / length)}')
ex("Quants diners ha gastat l'escola bressol?","euros:n",["comandes_forn"],'{euros: (([§[] | select(.client | ascii_downcase | contains("escola")) | .euros] | add) // 0)}')
ex("Quins clients tenen alguna cosa pendent?","clients:a",["comandes_forn"],'{clients: ([§[] | select(.estat == "pendent") | .client] | unique)}')
ex("Digues els productes de més de 30 euros","productes:a",["comandes_forn"],'{productes: ([§[] | select(.euros > 30) | .producte] | unique)}')
ex("Què s'ha entregat ja?","productes:a",["comandes_forn"],'{productes: ([§[] | select(.estat == "entregat") | .producte] | unique)}')
ex("Qui ha encarregat més de 30 unitats?","clients:a",["comandes_forn"],'{clients: ([§[] | select(.unitats > 30) | .client] | unique)}')
ex("Quina és la comanda amb més unitats?","client:s unitats:i",["comandes_forn"],'§ | max_by(.unitats) | {client: .client, unitats: .unitats}')
ex("Quina és la comanda més petita?","client:s producte:s",["comandes_forn"],'§ | min_by(.unitats) | {client: .client, producte: .producte}')
ex("Quina és la propera entrega pendent?","client:s dia:d",["comandes_forn"],'[§[] | select(.estat == "pendent" and .dia_entrega >= "2027-02-12")] | min_by(.dia_entrega) | {client: .client, dia: .dia_entrega}')
ex("Què s'ha d'entregar demà?","productes:a",["comandes_forn"],'{productes: [§[] | select(.dia_entrega == "2027-02-13") | .producte]}')
ex("Què van entregar ahir?","productes:a",["comandes_forn"],'{productes: [§[] | select(.dia_entrega == "2027-02-11") | .producte]}')
ex("Quantes comandes hi ha aquesta setmana?","total:i",["comandes_forn"],'{total: ([§[] | select(.dia_entrega >= "2027-02-08" and .dia_entrega <= "2027-02-14")] | length)}')
ex("Quants euros hem de cobrar la setmana que ve?","euros:n",["comandes_forn"],'{euros: (([§[] | select(.dia_entrega >= "2027-02-15" and .dia_entrega <= "2027-02-21") | .euros] | add) // 0)}')
ex("Quantes comandes pendents hi ha i de quants euros?","total:i euros:n",["comandes_forn"],'{total: ([§[] | select(.estat == "pendent")] | length), euros: (([§[] | select(.estat == "pendent") | .euros] | add) // 0)}')
ex("Qui té la comanda més cara i quant paga?","client:s euros:n",["comandes_forn"],'§ | max_by(.euros) | {client: .client, euros: .euros}')
ex("Quina adreça té en Josep Vidal?","adreca:s",[],None)
# ---------- 4 mercat
ex=tool("Parades del mercat","parades","Torna les parades del mercat: nom, titular, què venen, metres, quota mensual en euros i dia de l'últim pagament.",
["nom","titular","producte","metres","quota","ultim_pagament"],[
["Fruites Roca","Enric Roca","fruita",6,85.0,"2027-02-02"],["Peix Fresc Mar","Glòria Mas","peix",8,120.0,"2027-01-28"],
["Formatges de la Cerdanya","Pere Bosch","formatge",4,60.0,"2027-02-09"],["Verdures Can Pla","Jaume Pla","verdura",6,85.0,"2027-02-11"],
["Carnisseria Vilà","Rosa Vilà","carn",7,105.0,"2027-02-05"],["Flors Violeta","Anna Mas","flors",3,45.0,"2027-01-15"],
["Olives i conserves","Pere Bosch","conserves",3,45.0,"2027-02-12"],["Ous del Pagès","Maria Puig","ous",2,30.0,"2027-02-10"],
["Pa i Pastes","Joan Serra","forn",5,75.0,"2027-02-08"],["Fruits Secs Tona","Maria Puig","fruits secs",3,45.0,"2027-01-20"]])
ex("Qui porta la parada de peix?","titular:s",["parades"],'first(§[] | select(.producte | ascii_downcase | contains("peix"))) | {titular: .titular}')
ex("Quants metres fa la carnisseria?","metres:n",["parades"],'first(§[] | select(.nom | ascii_downcase | contains("carnisseria"))) | {metres: .metres}')
ex("Quant paga al mes la parada de flors?","euros:n",["parades"],'first(§[] | select(.producte | ascii_downcase | contains("flors"))) | {euros: .quota}')
ex("Quan va pagar l'última vegada en Jaume?","dia:d",["parades"],'first(§[] | select((.titular | ascii_downcase) | contains("jaume"))) | {dia: .ultim_pagament}')
ex("Què ven l'Enric Roca?","producte:s",["parades"],'first(§[] | select(.titular | ascii_downcase | contains("enric"))) | {producte: .producte}')
ex("Com es diu la parada del Joan Serra?","nom:s",["parades"],'first(§[] | select(.titular | ascii_downcase | contains("joan serra"))) | {nom: .nom}')
ex("Quants metres té la parada d'ous?","metres:n",["parades"],'first(§[] | select(.producte | ascii_downcase | contains("ous"))) | {metres: .metres}')
ex("Quantes parades hi ha al mercat?","total:i",["parades"],'{total: (§ | length)}')
ex("Quantes parades porta en Pere Bosch?","total:i",["parades"],'{total: ([§[] | select((.titular | ascii_downcase) == "pere bosch")] | length)}')
ex("Quantes parades fan 6 metres o més?","total:i",["parades"],'{total: ([§[] | select(.metres >= 6)] | length)}')
ex("Quantes parades tenen una quota de 45 euros?","total:i",["parades"],'{total: ([§[] | select(.quota == 45)] | length)}')
ex("Quants euros de quotes es recapten al mes?","euros:n",["parades"],'{euros: ([§[] | .quota] | add)}')
ex("Quants metres ocupen totes les parades juntes?","metres:n",["parades"],'{metres: ([§[] | .metres] | add)}')
ex("Quina és la quota mitjana?","euros:n",["parades"],'{euros: ([§[] | .quota] | add / length)}')
ex("Quants metres té en total la Maria Puig?","metres:n",["parades"],'{metres: (([§[] | select((.titular | ascii_downcase) == "maria puig") | .metres] | add) // 0)}')
ex("Quines parades porta en Pere Bosch?","noms:a",["parades"],'{noms: [§[] | select((.titular | ascii_downcase) == "pere bosch") | .nom]}')
ex("Digues les parades que paguen més de 100 euros","noms:a",["parades"],'{noms: [§[] | select(.quota > 100) | .nom]}')
ex("Quins titulars tenen parades de 5 metres o més?","noms:a",["parades"],'{noms: [§[] | select(.metres >= 5) | .titular]}')
ex("Què es ven a les parades de menys de 4 metres?","productes:a",["parades"],'{productes: [§[] | select(.metres < 4) | .producte]}')
ex("Quina és la parada més gran?","nom:s metres:n",["parades"],'§ | max_by(.metres) | {nom: .nom, metres: .metres}')
ex("Qui ha pagat més recentment?","titular:s dia:d",["parades"],'[§[] | select(.ultim_pagament <= "2027-02-12")] | max_by(.ultim_pagament) | {titular: .titular, dia: .ultim_pagament}')
ex("Quina parada fa més temps que no paga?","nom:s titular:s",["parades"],'§ | min_by(.ultim_pagament) | {nom: .nom, titular: .titular}')
ex("Quantes parades han pagat avui?","total:i",["parades"],'{total: ([§[] | select(.ultim_pagament == "2027-02-12")] | length)}')
ex("Qui va pagar ahir?","titulars:a",["parades"],'{titulars: [§[] | select(.ultim_pagament == "2027-02-11") | .titular]}')
ex("Quines parades han pagat aquesta setmana?","noms:a",["parades"],'{noms: [§[] | select(.ultim_pagament >= "2027-02-08" and .ultim_pagament <= "2027-02-14") | .nom]}')
ex("Quines parades no han pagat aquest mes?","noms:a",["parades"],'{noms: [§[] | select(.ultim_pagament < "2027-02-01") | .nom]}')
ex("Quantes parades tenim i quants metres sumen?","total:i metres:n",["parades"],'{total: (§ | length), metres: ([§[] | .metres] | add)}')
ex("Qui porta la parada més cara i quant paga?","titular:s euros:n",["parades"],'§ | max_by(.quota) | {titular: .titular, euros: .quota}')
ex("Quin dia de la setmana obre el mercat?","dia:s",[],None)
# ---------- 5 celler
ex=tool("Celler","celler","Torna els vins del celler: nom del vi, tipus, productor, ampolles que en queden, preu per ampolla i dia de l'última cata.",
["vi","tipus","productor","ampolles","preu","darrera_cata"],[
["Salmos","negre","Torres",6,28.0,"2027-01-20"],["Mas la Plana","negre","Torres",4,45.0,"2027-02-06"],["Raimat Chardonnay","blanc","Raimat",12,9.5,"2027-02-11"],
["Gramona Imperial","escumós","Gramona",5,22.0,"2027-01-05"],["Abadal Rosat","rosat","Abadal",8,8.5,"2027-02-12"],["Abadal 3.9","negre","Abadal",6,14.5,"2027-02-08"],
["Lignum Blanc","blanc","Albet i Noya",3,12.0,"2027-02-10"],["Cava Rovellats","escumós","Rovellats",10,11.0,"2027-01-30"],
["Martinet Bru","negre","Mas Martinet",2,60.0,"2027-02-09"],["Jean Leon Chardonnay","blanc","Jean Leon",4,20.0,"2027-02-04"]])
ex("Quantes ampolles de Salmos ens queden?","ampolles:i",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("salmos"))) | {ampolles: .ampolles}')
ex("Quant val el Martinet?","preu:n",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("martinet"))) | {preu: .preu}')
ex("De quin productor és el Lignum?","productor:s",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("lignum"))) | {productor: .productor}')
ex("El Raimat és blanc o negre?","tipus:s",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("raimat"))) | {tipus: .tipus}')
ex("Quan vam obrir per última vegada el Gramona?","dia:d",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("gramona"))) | {dia: .darrera_cata}')
ex("Què hem pagat per ampolla de l'Abadal 3.9?","euros:n",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("3.9"))) | {euros: .preu}')
ex("Quan vam tastar el Jean Leon?","dia:d",["celler"],'first(§[] | select(.vi | ascii_downcase | contains("jean leon"))) | {dia: .darrera_cata}')
ex("Quantes referències tenim al celler?","total:i",["celler"],'{total: (§ | length)}')
ex("Quants vins negres hi ha?","total:i",["celler"],'{total: ([§[] | select(.tipus | ascii_downcase | contains("negre"))] | length)}')
ex("Quants vins té Torres?","total:i",["celler"],'{total: ([§[] | select((.productor | ascii_downcase) == "torres")] | length)}')
ex("Quants vins costen més de 20 euros?","total:i",["celler"],'{total: ([§[] | select(.preu > 20)] | length)}')
ex("Quantes ampolles tenim en total?","ampolles:i",["celler"],'{ampolles: ([§[] | .ampolles] | add)}')
ex("Quantes ampolles de blanc hi ha?","ampolles:i",["celler"],'{ampolles: (([§[] | select(.tipus | ascii_downcase | contains("blanc")) | .ampolles] | add) // 0)}')
ex("Quin és el preu mitjà dels vins?","euros:n",["celler"],'{euros: ([§[] | .preu] | add / length)}')
ex("Quantes ampolles d'Abadal tenim?","ampolles:i",["celler"],'{ampolles: (([§[] | select(.productor | ascii_downcase | contains("abadal")) | .ampolles] | add) // 0)}')
ex("Quins vins són de Torres?","vins:a",["celler"],'{vins: [§[] | select((.productor | ascii_downcase) == "torres") | .vi]}')
ex("De quins vins queden menys de 5 ampolles?","vins:a",["celler"],'{vins: [§[] | select(.ampolles < 5) | .vi]}')
ex("Quins escumosos tenim?","vins:a",["celler"],'{vins: [§[] | select(.tipus | ascii_downcase | contains("escumós")) | .vi]}')
ex("De quins productors tenim vins negres?","productors:a",["celler"],'{productors: ([§[] | select(.tipus | ascii_downcase | contains("negre")) | .productor] | unique)}')
ex("Quin és el vi més car?","vi:s preu:n",["celler"],'§ | max_by(.preu) | {vi: .vi, preu: .preu}')
ex("De quin vi tenim més ampolles?","vi:s ampolles:i",["celler"],'§ | max_by(.ampolles) | {vi: .vi, ampolles: .ampolles}')
ex("Quin és l'últim vi que hem tastat?","vi:s dia:d",["celler"],'[§[] | select(.darrera_cata <= "2027-02-12")] | max_by(.darrera_cata) | {vi: .vi, dia: .darrera_cata}')
ex("Què hem obert avui?","vins:a",["celler"],'{vins: [§[] | select(.darrera_cata == "2027-02-12") | .vi]}')
ex("Vam tastar alguna cosa ahir?","si:b",["celler"],'{si: any(§[]; .darrera_cata == "2027-02-11")}')
ex("Quins vins hem tastat aquesta setmana?","vins:a",["celler"],'{vins: [§[] | select(.darrera_cata >= "2027-02-08" and .darrera_cata <= "2027-02-14") | .vi]}')
ex("Quants vins hem tastat aquest mes?","total:i",["celler"],'{total: ([§[] | select(.darrera_cata >= "2027-02-01" and .darrera_cata <= "2027-02-28")] | length)}')
ex("Quants vins tenim i quantes ampolles?","total:i ampolles:i",["celler"],'{total: (§ | length), ampolles: ([§[] | .ampolles] | add)}')
ex("Quin és el vi més barat i de quin productor és?","vi:s productor:s",["celler"],'§ | min_by(.preu) | {vi: .vi, productor: .productor}')
ex("Quina anyada té el Salmos?","anyada:i",[],None)
# ---------- 6 ruscs
ex=tool("Ruscs","ruscs","Torna els ruscs: nom del rusc, apiari, força de la colònia, quilos de mel de l'última collita, dia de la propera revisió i si ja s'ha tractat de la varroa.",
["rusc","apiari","forca","mel_kg","propera_revisio","tractat_varroa"],[
["Rusc 1","Can Torrents","forta",18.5,"2027-02-15",True],["Rusc 2","Can Torrents","mitjana",12.0,"2027-02-15",True],["Rusc 3","Can Torrents","feble",4.5,"2027-02-12",False],
["Rusc 4","El Montseny","forta",22.0,"2027-03-01",True],["Rusc 5","El Montseny","mitjana",14.5,"2027-02-20",False],["Rusc 6","El Montseny","forta",20.5,"2027-03-08",True],
["Rusc 7","Les Garrigues","feble",3.0,"2027-02-13",False],["Rusc 8","Les Garrigues","mitjana",10.0,"2027-02-26",True],["Rusc 9","Les Garrigues","forta",16.0,"2027-02-11",True],["Rusc 10","Can Torrents","mitjana",11.5,"2027-02-09",False]])
ex("Quina força té el rusc 5?","forca:s",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 5")) | {forca: .forca}')
ex("On és el rusc 9?","apiari:s",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 9")) | {apiari: .apiari}')
ex("Quanta mel va donar el rusc 4?","quilos:n",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 4")) | {quilos: .mel_kg}')
ex("Quan cal revisar el rusc 6?","dia:d",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 6")) | {dia: .propera_revisio}')
ex("El rusc 2 està tractat de la varroa?","tractat:b",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 2")) | {tractat: .tractat_varroa}')
ex("Quin rusc de Can Torrents és feble?","rusc:s",["ruscs"],'first(§[] | select((.apiari | ascii_downcase | contains("torrents")) and .forca == "feble")) | {rusc: .rusc}')
ex("A quin apiari està el rusc 1?","apiari:s",["ruscs"],'first(§[] | select((.rusc | ascii_downcase) == "rusc 1")) | {apiari: .apiari}')
ex("Quants ruscs tenim?","total:i",["ruscs"],'{total: (§ | length)}')
ex("Quants ruscs hi ha al Montseny?","total:i",["ruscs"],'{total: ([§[] | select(.apiari | ascii_downcase | contains("montseny"))] | length)}')
ex("Quants ruscs són febles?","total:i",["ruscs"],'{total: ([§[] | select(.forca == "feble")] | length)}')
ex("Quants ruscs no s'han tractat contra la varroa?","total:i",["ruscs"],'{total: ([§[] | select(.tractat_varroa | not)] | length)}')
ex("Quanta mel hem collit en total?","quilos:n",["ruscs"],'{quilos: ([§[] | .mel_kg] | add)}')
ex("Quants quilos de mel han donat els ruscs de Les Garrigues?","quilos:n",["ruscs"],'{quilos: (([§[] | select(.apiari | ascii_downcase | contains("garrigues")) | .mel_kg] | add) // 0)}')
ex("Quina és la producció mitjana per rusc?","quilos:n",["ruscs"],'{quilos: ([§[] | .mel_kg] | add / length)}')
ex("Quanta mel han fet els ruscs forts?","quilos:n",["ruscs"],'{quilos: (([§[] | select(.forca == "forta") | .mel_kg] | add) // 0)}')
ex("Quins ruscs són forts?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.forca == "forta") | .rusc]}')
ex("Quins ruscs falten tractar?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.tractat_varroa | not) | .rusc]}')
ex("Quins apiaris tenen algun rusc feble?","apiaris:a",["ruscs"],'{apiaris: ([§[] | select(.forca == "feble") | .apiari] | unique)}')
ex("Quins ruscs han donat més de 15 quilos?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.mel_kg > 15) | .rusc]}')
ex("Quin rusc ha donat més mel?","rusc:s quilos:n",["ruscs"],'§ | max_by(.mel_kg) | {rusc: .rusc, quilos: .mel_kg}')
ex("Quin és el rusc que menys mel ha fet?","rusc:s quilos:n",["ruscs"],'§ | min_by(.mel_kg) | {rusc: .rusc, quilos: .mel_kg}')
ex("Quin és el proper rusc a revisar?","rusc:s dia:d",["ruscs"],'[§[] | select(.propera_revisio >= "2027-02-12")] | min_by(.propera_revisio) | {rusc: .rusc, dia: .propera_revisio}')
ex("Quins ruscs toca revisar avui?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.propera_revisio == "2027-02-12") | .rusc]}')
ex("Quin rusc tocava revisar ahir?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.propera_revisio == "2027-02-11") | .rusc]}')
ex("Quants ruscs es revisen aquesta setmana?","total:i",["ruscs"],'{total: ([§[] | select(.propera_revisio >= "2027-02-08" and .propera_revisio <= "2027-02-14")] | length)}')
ex("Quins ruscs toquen la setmana que ve?","ruscs:a",["ruscs"],'{ruscs: [§[] | select(.propera_revisio >= "2027-02-15" and .propera_revisio <= "2027-02-21") | .rusc]}')
ex("Quants ruscs forts hi ha i quanta mel han fet?","total:i quilos:n",["ruscs"],'{total: ([§[] | select(.forca == "forta")] | length), quilos: (([§[] | select(.forca == "forta") | .mel_kg] | add) // 0)}')
ex("Quin és el rusc més productiu i on és?","rusc:s apiari:s",["ruscs"],'§ | max_by(.mel_kg) | {rusc: .rusc, apiari: .apiari}')
ex("Quantes abelles té el rusc 1?","abelles:i",[],None)
# ---------- cross (one per tool)
cx=[]
def X(q,props,queries,filt):
    out,e=mk("");e(q,props,queries,filt);cx.append(out[0])
X("Què hi ha per recollir demà a la cooperativa i al forn?","cooperativa:a forn:a",["comandes_coop","comandes_forn"],'{cooperativa: [.comandes_coop[] | select(.data_recollida == "2027-02-13") | .producte], forn: [.comandes_forn[] | select(.dia_entrega == "2027-02-13") | .producte]}')
X("Quantes racions hi ha a la nevera i quantes parades hi ha al mercat?","racions:i parades:i",["nevera","parades"],'{racions: ([.nevera[] | .racions] | add), parades: (.parades | length)}')
X("Quants vins blancs tenim al celler i quantes comandes de croissants hi ha al forn?","vins_blancs:i comandes:i",["celler","comandes_forn"],'{vins_blancs: ([.celler[] | select(.tipus | ascii_downcase | contains("blanc"))] | length), comandes: ([.comandes_forn[] | select(.producte | ascii_downcase | contains("croissants"))] | length)}')
X("Quanta mel han fet els ruscs del Montseny i quant paga la parada de flors?","quilos:n euros:n",["ruscs","parades"],'{quilos: (([.ruscs[] | select(.apiari | ascii_downcase | contains("montseny")) | .mel_kg] | add) // 0), euros: (first(.parades[] | select(.producte | ascii_downcase | contains("flors"))) | .quota)}')
X("Quin és el vi més car del celler i la parada més cara del mercat?","vi:s parada:s",["celler","parades"],'{vi: (.celler | max_by(.preu) | .vi), parada: (.parades | max_by(.quota) | .nom)}')
X("Quants ruscs s'han de revisar demà i quantes comandes es recullen demà a la cooperativa?","ruscs:i comandes:i",["ruscs","comandes_coop"],'{ruscs: ([.ruscs[] | select(.propera_revisio == "2027-02-13")] | length), comandes: ([.comandes_coop[] | select(.data_recollida == "2027-02-13")] | length)}')
# insert cross: one before unanswerable in each tool order -> just append
examples=[]
for i,o in enumerate(ALL): examples+=o[:-1]+[cx[i]]+o[-1:]
json.dump({"date":"2027-02-12","tools":tools,"examples":examples},open("t06_full.json","w"),ensure_ascii=False,indent=1)
