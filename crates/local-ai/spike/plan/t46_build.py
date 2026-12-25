import json, re, subprocess, sys

OUT = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t46.json"
DATE = "2027-02-03"
NAMES = {"@C": "classes_particulars", "@Q": "cua_alumnes", "@P": "pagaments_alumnes",
         "@M": "material_ensenyament", "@X": "calendari_examens", "@L": "lloguers_sala",
         "@S": "suplencies_hores"}

def R(f, a, b):
    return f'{f} >= "{a}" and {f} <= "{b}"'
WEEK = ("2027-02-01", "2027-02-07"); NEXTW = ("2027-02-08", "2027-02-14")
MONTH = ("2027-02-01", "2027-02-28"); LASTM = ("2027-01-01", "2027-01-31")
L7 = ("2027-01-28", "2027-02-03")

def cnt(q, cond): return '{total: ([%s[] | select(%s)] | length)}' % (q, cond)
def sm(key, q, cond, field): return '{%s: (([%s[] | select(%s) | .%s] | add) // 0)}' % (key, q, cond, field)
def nm(f, v): return '(.%s | ascii_downcase | contains("%s"))' % (f, v)

T = []  # (tool index, question, props, filter or None)
def add(t, q, props, f): T.append((t, q, props, f))

# ---------------- tool 0: classes
C, Q, P = "@C", "@Q", "@P"
add(0, "Quants minuts dura la classe de física de la Núria?", ["minuts:i"], 'first(@C[] | select(.assignatura | ascii_downcase | contains("física"))) | {minuts: .minuts}')
add(0, "Amb qui tinc classe demà?", ["alumne:s", "assignatura:s"], 'first(@C[] | select(.data == "2027-02-04")) | {alumne: .alumne, assignatura: .assignatura}')
add(0, "Quant val una classe de la Mònica?", ["euros:n"], 'first(@C[] | select(%s)) | {euros: .preu}' % nm("alumne", "mònica"))
add(0, "Quants diners entraran per les classes que queden?", ["euros:n"], sm("euros", C, ".feta | not", "preu"))
add(0, "Quantes classes em queden per fer?", ["total:i"], cnt(C, ".feta | not"))
add(0, "A qui em queda per fer classe?", ["alumnes:a"], '{alumnes: ([@C[] | select(.feta | not) | .alumne] | unique)}')
add(0, "Quantes classes de la Júlia encara no he fet?", ["total:i"], cnt(C, '%s and (.feta | not)' % nm("alumne", "júlia")))
add(0, "Quants minuts de classe vaig fer el mes passat?", ["minuts:i"], sm("minuts", C, R(".data", *LASTM), "minuts"))
add(0, "Quantes classes vaig fer el mes passat?", ["total:i"], cnt(C, R(".data", *LASTM)))
add(0, "Quan va ser l'última vegada que vaig fer classe a la Núria?", ["data:d"], '[@C[] | select(%s and .data <= "2027-02-03")] | max_by(.data) | {data: .data}' % nm("alumne", "núria"))
add(0, "Quina classe val més i de qui és?", ["alumne:s", "euros:n"], '@C | max_by(.preu) | {alumne: .alumne, euros: .preu}')
add(0, "Quina és la classe més curta que tinc apuntada?", ["alumne:s", "minuts:i"], '@C | min_by(.minuts) | {alumne: .alumne, minuts: .minuts}')
add(0, "Quin és l'últim dia que tinc classe i amb qui?", ["data:d", "alumne:s"], '@C | max_by(.data) | {data: .data, alumne: .alumne}')
add(0, "Amb qui tinc la propera classe?", ["alumne:s"], '[@C[] | select(.data >= "2027-02-03")] | min_by(.data) | {alumne: .alumne}')
add(0, "Quina ha estat la classe més llarga que ja he fet?", ["alumne:s", "minuts:i"], '[@C[] | select(.feta)] | max_by(.minuts) | {alumne: .alumne, minuts: .minuts}')
add(0, "Quantes classes tinc aquesta setmana?", ["total:i"], cnt(C, R(".data", *WEEK)))
add(0, "Quant puja tot plegat el que cobraré aquesta setmana?", ["euros:n"], sm("euros", C, R(".data", *WEEK), "preu"))
add(0, "Quantes classes hi ha la setmana que ve?", ["total:i"], cnt(C, R(".data", *NEXTW)))
add(0, "Quants minuts de classe faré la setmana que ve?", ["minuts:i"], sm("minuts", C, R(".data", *NEXTW), "minuts"))
add(0, "Quantes classes vaig fer ahir?", ["total:i"], cnt(C, '.data == "2027-02-02"'))
add(0, "Què hi ha a la cua?", ["noms:a"], '{noms: [@Q[] | .nom]}')
add(0, "Quanta gent espera plaça?", ["total:i"], '{total: (@Q | length)}')
add(0, "Quants dels que esperen són urgents?", ["total:i"], cnt(Q, ".urgent"))
add(0, "Qui espera i no corre pressa?", ["noms:a"], '{noms: [@Q[] | select(.urgent | not) | .nom]}')
add(0, "Qui fa més temps que espera?", ["nom:s", "des_de:d"], '@Q | min_by(.des_de) | {nom: .nom, des_de: .des_de}')
add(0, "Quants s'han apuntat a la cua aquesta setmana?", ["total:i"], cnt(Q, R(".des_de", *WEEK)))
add(0, "Des de quan espera la Sílvia?", ["data:d"], 'first(@Q[] | select(%s)) | {data: .des_de}' % nm("nom", "sílvia"))
add(0, "Quant em deuen en total i quants minuts de classe em queden?", ["euros:n", "minuts:i"], '{euros: (([@P[] | select(.pagat | not) | .euros] | add) // 0), minuts: (([@C[] | select(.feta | not) | .minuts] | add) // 0)}')
add(0, "Quina nota ha tret la Júlia a l'últim examen?", [], None)
add(0, "Quin és el telèfon de la mare del Pau?", [], None)

# ---------------- tool 1: pagaments
add(1, "Quant ha de pagar encara la Júlia?", ["euros:n"], sm("euros", P, '%s and (.pagat | not)' % nm("nom", "júlia"), "euros"))
add(1, "Quants diners falten per cobrar en total?", ["euros:n"], sm("euros", P, ".pagat | not", "euros"))
add(1, "Quants pagaments estan pendents?", ["total:i"], cnt(P, ".pagat | not"))
add(1, "Quants diners hem cobrat fins ara?", ["euros:n"], sm("euros", P, ".pagat", "euros"))
add(1, "Quants pagaments tenim ja cobrats?", ["total:i"], cnt(P, ".pagat"))
add(1, "Qui no ha pagat les classes de gener?", ["noms:a"], '{noms: [@P[] | select((.concepte | ascii_downcase) == "classes de gener" and (.pagat | not)) | .nom]}')
add(1, "Quins alumnes han pagat en efectiu?", ["noms:a"], '{noms: [@P[] | select((.forma | ascii_downcase) == "efectiu") | .nom]}')
add(1, "Quants han pagat per bizum?", ["total:i"], cnt(P, '(.forma | ascii_downcase) == "bizum"'))
add(1, "Quant hem cobrat per transferència?", ["euros:n"], sm("euros", P, '(.forma | ascii_downcase) == "transferència"', "euros"))
add(1, "Quin és el pagament més gran i de qui és?", ["nom:s", "euros:n"], '@P | max_by(.euros) | {nom: .nom, euros: .euros}')
add(1, "Quin és el pagament més petit i per què és?", ["concepte:s", "euros:n"], '@P | min_by(.euros) | {concepte: .concepte, euros: .euros}')
add(1, "Qui té la propera data límit pendent i quin dia és?", ["nom:s", "data:d"], '[@P[] | select((.pagat | not) and .data_limit >= "2027-02-03")] | min_by(.data_limit) | {nom: .nom, data: .data_limit}')
add(1, "Qui deu des de fa més temps i quant?", ["nom:s", "euros:n"], '[@P[] | select(.pagat | not)] | min_by(.data_limit) | {nom: .nom, euros: .euros}')
add(1, "Quants diners venen aquesta setmana?", ["euros:n"], sm("euros", P, R(".data_limit", *WEEK), "euros"))
add(1, "Quants pagaments venen aquesta setmana?", ["total:i"], cnt(P, R(".data_limit", *WEEK)))
add(1, "Quants diners vam facturar el mes passat?", ["euros:n"], sm("euros", P, R(".data_limit", *LASTM), "euros"))
add(1, "Quants pagaments tocaven el mes passat?", ["total:i"], cnt(P, R(".data_limit", *LASTM)))
add(1, "Quant ens queda per cobrar aquest mes?", ["euros:n"], sm("euros", P, '%s and (.pagat | not)' % R(".data_limit", *MONTH), "euros"))
add(1, "Quants pagaments venen la setmana que ve?", ["total:i"], cnt(P, R(".data_limit", *NEXTW)))
add(1, "Com ha pagat l'Arnau?", ["forma:s"], 'first(@P[] | select(%s and .pagat)) | {forma: .forma}' % nm("nom", "arnau"))
add(1, "Quantes classes tenim sense cobrar?", ["classes:i"], sm("classes", P, ".pagat | not", "classes"))
add(1, "Quantes classes ha tingut en Pau en total?", ["classes:i"], sm("classes", P, nm("nom", "pau"), "classes"))
add(1, "Quant paga de mitjana cada pagament?", ["euros:n"], '{euros: ([@P[] | .euros] | add / length)}')
add(1, "Quant ha pagat la Núria i quantes classes són?", ["euros:n", "classes:i"], '{euros: (([@P[] | select(%s) | .euros] | add) // 0), classes: (([@P[] | select(%s) | .classes] | add) // 0)}' % (nm("nom", "núria"), nm("nom", "núria")))
add(1, "Tothom ha pagat el desembre?", ["pagat:b"], '{pagat: ([@P[] | select(.concepte | ascii_downcase | contains("desembre")) | .pagat] | all)}')
add(1, "Hi ha algú que deu més de seixanta euros?", ["hi_ha:b"], '{hi_ha: any(@P[]; (.pagat | not) and .euros > 60)}')
add(1, "Qui em deu diners?", ["noms:a"], '{noms: ([@P[] | select(.pagat | not) | .nom] | unique)}')
add(1, "Quant em deuen i quan és el proper examen?", ["euros:n", "data:d"], '{euros: (([@P[] | select(.pagat | not) | .euros] | add) // 0), data: ([@X[] | select(.data >= "2027-02-03")] | min_by(.data) | .data)}')
add(1, "A quin compte he de fer els pagaments?", [], None)
add(1, "Quin pagament va vèncer ahir i de quant era?", ["nom:s", "euros:n"], 'first(@P[] | select(.data_limit == "2027-02-02")) | {nom: .nom, euros: .euros}')

# ---------------- tool 2: material
M = "@M"
add(2, "Quants objectes tenim en total?", ["unitats:i"], sm("unitats", M, "true", "unitats"))
add(2, "Quantes coses diferents tenim apuntades?", ["total:i"], '{total: (@M | length)}')
add(2, "Quant val tot plegat?", ["euros:n"], sm("euros", M, "true", "valor"))
add(2, "Quant val el que tenim deixat?", ["euros:n"], sm("euros", M, ".prestat", "valor"))
add(2, "Quantes unitats tenim fora?", ["unitats:i"], sm("unitats", M, ".prestat", "unitats"))
add(2, "Què no ha tornat encara?", ["materials:a"], '{materials: [@M[] | select(.prestat) | .material]}')
add(2, "Què tenim disponible?", ["materials:a"], '{materials: [@M[] | select(.prestat | not) | .material]}')
add(2, "Quants materials no estan deixats?", ["total:i"], cnt(M, ".prestat | not"))
add(2, "Què és el més car i quant val?", ["material:s", "euros:n"], '@M | max_by(.valor) | {material: .material, euros: .valor}')
add(2, "Quin és el material més barat?", ["material:s"], '@M | min_by(.valor) | {material: .material}')
add(2, "De quin material en tenim més unitats?", ["material:s", "unitats:i"], '@M | max_by(.unitats) | {material: .material, unitats: .unitats}')
add(2, "Què fa més temps que no es revisa i des de quin dia?", ["material:s", "data:d"], '@M | min_by(.ultima_revisio) | {material: .material, data: .ultima_revisio}')
add(2, "Què s'ha revisat més recentment i quin dia?", ["material:s", "data:d"], '[@M[] | select(.ultima_revisio <= "2027-02-03")] | max_by(.ultima_revisio) | {material: .material, data: .ultima_revisio}')
add(2, "Quantes coses s'han revisat aquesta setmana?", ["total:i"], cnt(M, R(".ultima_revisio", *WEEK)))
add(2, "El mes passat quants materials es van revisar?", ["total:i"], cnt(M, R(".ultima_revisio", *LASTM)))
add(2, "Quantes unitats vam revisar el mes passat?", ["unitats:i"], sm("unitats", M, R(".ultima_revisio", *LASTM), "unitats"))
add(2, "Quantes coses hem revisat en els últims 7 dies?", ["total:i"], cnt(M, R(".ultima_revisio", *L7)))
add(2, "Què van revisar ahir?", ["material:s"], 'first(@M[] | select(.ultima_revisio == "2027-02-02")) | {material: .material}')
add(2, "On és la pissarra?", ["armari:s"], 'first(@M[] | select(.material | ascii_downcase | contains("pissarra"))) | {armari: .armari}')
add(2, "Quantes calculadores tenim?", ["unitats:i"], 'first(@M[] | select(.material | ascii_downcase | contains("calculadores"))) | {unitats: .unitats}')
add(2, "Quin valor té el que no està prestat?", ["euros:n"], sm("euros", M, ".prestat | not", "valor"))
add(2, "Què hi ha a l'armari A1?", ["materials:a"], '{materials: [@M[] | select((.armari | ascii_downcase) == "a1") | .material]}')
add(2, "Quantes unitats hi ha a l'armari B2?", ["unitats:i"], sm("unitats", M, '(.armari | ascii_downcase) == "b2"', "unitats"))
add(2, "Hi ha algun material de física?", ["hi_ha:b"], '{hi_ha: any(@M[]; .material | ascii_downcase | contains("física"))}')
add(2, "Ha tornat tot?", ["tornat:b"], '{tornat: all(@M[]; .prestat | not)}')
add(2, "Quant val de mitjana cada cosa?", ["euros:n"], '{euros: ([@M[] | .valor] | add / length)}')
add(2, "Quantes unitats de lectures tenim i on són?", ["unitats:i", "armari:s"], 'first(@M[] | select(.material | ascii_downcase | contains("lectures"))) | {unitats: .unitats, armari: .armari}')
add(2, "Quantes unitats de material tenim i quantes hores de sala hem llogat?", ["unitats:i", "hores:i"], '{unitats: (([@M[] | .unitats] | add) // 0), hores: (([@L[] | .hores] | add) // 0)}')
add(2, "Qui va deixar els diccionaris?", [], None)
add(2, "Quina és la marca dels auriculars?", [], None)

# ---------------- tool 3: examens
X = "@X"
add(3, "Quin examen hi ha demà?", ["alumne:s", "assignatura:s"], 'first(@X[] | select(.data == "2027-02-04")) | {alumne: .alumne, assignatura: .assignatura}')
add(3, "Qui té examen avui?", ["alumne:s"], 'first(@X[] | select(.data == "2027-02-03")) | {alumne: .alumne}')
add(3, "Quan és el proper examen de la Júlia?", ["data:d"], '[@X[] | select(%s and .data >= "2027-02-03")] | min_by(.data) | {data: .data}' % nm("alumne", "júlia"))
add(3, "Quants exàmens ens queden per davant?", ["total:i"], cnt(X, '.data >= "2027-02-03"'))
add(3, "Quants exàmens ja han passat?", ["total:i"], cnt(X, '.data < "2027-02-03"'))
add(3, "Quants minuts de prova ens queden per fer?", ["minuts:i"], sm("minuts", X, '.data >= "2027-02-03"', "durada_minuts"))
add(3, "Qui no s'ho ha preparat encara?", ["noms:a"], '{noms: [@X[] | select(.preparat | not) | .alumne]}')
add(3, "Quants exàmens no estan preparats?", ["total:i"], cnt(X, ".preparat | not"))
add(3, "Quina durada mitjana tenen els exàmens?", ["minuts:n"], '{minuts: ([@X[] | .durada_minuts] | add / length)}')
add(3, "Quin examen dura més i quants minuts?", ["assignatura:s", "minuts:i"], '@X | max_by(.durada_minuts) | {assignatura: .assignatura, minuts: .durada_minuts}')
add(3, "Quin examen compta més per a la nota i de qui és?", ["alumne:s", "percentatge:i"], '@X | max_by(.pes_nota) | {alumne: .alumne, percentatge: .pes_nota}')
add(3, "Quin és l'examen més curt i de qui?", ["alumne:s", "minuts:i"], '@X | min_by(.durada_minuts) | {alumne: .alumne, minuts: .durada_minuts}')
add(3, "Quin és l'últim examen del calendari i quin dia?", ["alumne:s", "data:d"], '@X | max_by(.data) | {alumne: .alumne, data: .data}')
add(3, "Quin és l'últim examen que s'ha fet fins avui?", ["alumne:s"], '[@X[] | select(.data <= "2027-02-03")] | max_by(.data) | {alumne: .alumne}')
add(3, "Quants exàmens hi ha aquesta setmana?", ["total:i"], cnt(X, R(".data", *WEEK)))
add(3, "Quants exàmens hi ha la setmana que ve?", ["total:i"], cnt(X, R(".data", *NEXTW)))
add(3, "Quants minuts d'examen tenim la setmana que ve?", ["minuts:i"], sm("minuts", X, R(".data", *NEXTW), "durada_minuts"))
add(3, "Quants exàmens vam tenir el mes passat?", ["total:i"], cnt(X, R(".data", *LASTM)))
add(3, "Quants exàmens tenim aquest mes?", ["total:i"], cnt(X, R(".data", *MONTH)))
add(3, "Quanta estona durarà tot plegat aquest mes?", ["minuts:i"], sm("minuts", X, R(".data", *MONTH), "durada_minuts"))
add(3, "Quina assignatura s'examina el Pau?", ["assignatura:s"], 'first(@X[] | select(%s)) | {assignatura: .assignatura}' % nm("alumne", "pau"))
add(3, "Quan és el pròxim examen de química?", ["data:d"], '[@X[] | select((.assignatura | ascii_downcase | contains("química")) and .data >= "2027-02-03")] | min_by(.data) | {data: .data}')
add(3, "El Pau s'ha preparat l'examen d'avui?", ["preparat:b"], 'first(@X[] | select(%s and .data == "2027-02-03")) | {preparat: .preparat}' % nm("alumne", "pau"))
add(3, "Hi ha algun examen que valgui més del 35%?", ["hi_ha:b"], '{hi_ha: any(@X[]; .pes_nota > 35)}')
add(3, "Quan és el proper examen de la Núria i quant dura?", ["data:d", "minuts:i"], '[@X[] | select(%s and .data >= "2027-02-03")] | min_by(.data) | {data: .data, minuts: .durada_minuts}' % nm("alumne", "núria"))
add(3, "Quin és el proper examen i quina la propera classe?", ["data_examen:d", "data_classe:d"], '{data_examen: ([@X[] | select(.data >= "2027-02-03")] | min_by(.data) | .data), data_classe: ([@C[] | select(.data >= "2027-02-03")] | min_by(.data) | .data)}')
add(3, "Quina nota ha tret la Núria?", [], None)
add(3, "Quin dia és el claustre?", [], None)
add(3, "Quants minuts dura l'examen d'anglès?", ["minuts:i"], 'first(@X[] | select(.assignatura | ascii_downcase | contains("anglès"))) | {minuts: .durada_minuts}')
add(3, "Quants exàmens de la Júlia no estan preparats?", ["total:i"], cnt(X, '%s and (.preparat | not)' % nm("alumne", "júlia")))

# ---------------- tool 4: lloguers
L = "@L"
add(4, "Quants diners entraran aquest mes per les sales?", ["euros:n"], sm("euros", L, R(".data", *MONTH), "euros"))
add(4, "Quants lloguers hi ha aquest mes?", ["total:i"], cnt(L, R(".data", *MONTH)))
add(4, "Quanta fiança hem de tornar encara dels lloguers que ja s'han fet?", ["euros:n"], sm("euros", L, '.data <= "2027-02-03" and (.fianca_retornada | not)', "fianca"))
add(4, "Quantes fiances falta tornar dels lloguers ja fets?", ["total:i"], cnt(L, '.data <= "2027-02-03" and (.fianca_retornada | not)'))
add(4, "Qui encara no ha recuperat la fiança?", ["entitats:a"], '{entitats: [@L[] | select(.data <= "2027-02-03" and (.fianca_retornada | not)) | .entitat]}')
add(4, "Quantes hores hem llogat la sala gran?", ["hores:i"], sm("hores", L, '(.sala | ascii_downcase) == "sala gran"', "hores"))
add(4, "Quants cops s'ha llogat la sala gran?", ["total:i"], cnt(L, '(.sala | ascii_downcase) == "sala gran"'))
add(4, "Quant hem facturat en total pels lloguers?", ["euros:n"], sm("euros", L, "true", "euros"))
add(4, "Quantes hores en total s'han llogat les sales?", ["hores:i"], sm("hores", L, "true", "hores"))
add(4, "Quin lloguer és el més car i qui el fa?", ["entitat:s", "euros:n"], '@L | max_by(.euros) | {entitat: .entitat, euros: .euros}')
add(4, "Quina és la durada del lloguer més breu?", ["hores:i"], '@L | min_by(.hores) | {hores: .hores}')
add(4, "Qui té el proper lloguer i quin dia?", ["entitat:s", "data:d"], '[@L[] | select(.data >= "2027-02-03")] | min_by(.data) | {entitat: .entitat, data: .data}')
add(4, "Qui va llogar la sala per última vegada?", ["entitat:s"], '[@L[] | select(.data <= "2027-02-03")] | max_by(.data) | {entitat: .entitat}')
add(4, "Quin és el lloguer més llunyà que tenim i de qui?", ["entitat:s", "data:d"], '@L | max_by(.data) | {entitat: .entitat, data: .data}')
add(4, "Quin és el lloguer més antic de la llista?", ["entitat:s", "data:d"], '@L | min_by(.data) | {entitat: .entitat, data: .data}')
add(4, "Quants lloguers hi ha aquesta setmana?", ["total:i"], cnt(L, R(".data", *WEEK)))
add(4, "Quants diners entren aquesta setmana pels lloguers?", ["euros:n"], sm("euros", L, R(".data", *WEEK), "euros"))
add(4, "Quantes hores de sala hi ha la setmana que ve?", ["hores:i"], sm("hores", L, R(".data", *NEXTW), "hores"))
add(4, "Hi ha algun lloguer demà?", ["hi_ha:b"], '{hi_ha: any(@L[]; .data == "2027-02-04")}')
add(4, "Què es va llogar ahir i qui ho va fer?", ["sala:s", "entitat:s"], 'first(@L[] | select(.data == "2027-02-02")) | {sala: .sala, entitat: .entitat}')
add(4, "Quanta fiança deixa l'esplai?", ["euros:n"], 'first(@L[] | select(.entitat | ascii_downcase | contains("esplai"))) | {euros: .fianca}')
add(4, "Quina sala lloga l'aula d'idiomes?", ["sala:s"], 'first(@L[] | select(.entitat | ascii_downcase | contains("idiomes"))) | {sala: .sala}')
add(4, "La colla gegantera ha recuperat la fiança del primer lloguer?", ["retornada:b"], '[@L[] | select(.entitat | ascii_downcase | contains("gegantera"))] | min_by(.data) | {retornada: .fianca_retornada}')
add(4, "Quan és el proper lloguer de la sala gran i quantes hores serà?", ["data:d", "hores:i"], '[@L[] | select((.sala | ascii_downcase) == "sala gran" and .data >= "2027-02-03")] | min_by(.data) | {data: .data, hores: .hores}')
add(4, "Quant paga de mitjana cada lloguer?", ["euros:n"], '{euros: ([@L[] | .euros] | add / length)}')
add(4, "Quantes hores dura de mitjana un lloguer?", ["hores:n"], '{hores: ([@L[] | .hores] | add / length)}')
add(4, "Quants diners entren pels lloguers i quant en paguem als suplents?", ["ingressos:n", "despeses:n"], '{ingressos: (([@L[] | .euros] | add) // 0), despeses: (([@S[] | .euros] | add) // 0)}')
add(4, "Quina és la capacitat de la sala gran?", [], None)
add(4, "Quant van pagar els lloguers del mes passat?", ["euros:n"], sm("euros", L, R(".data", *LASTM), "euros"))
add(4, "Quant han pagat els lloguers que no són de la sala gran?", ["euros:n"], sm("euros", L, '(.sala | ascii_downcase) != "sala gran"', "euros"))

# ---------------- tool 5: suplencies
S = "@S"
add(5, "Quantes hores hi hem dedicat en total?", ["hores:i"], sm("hores", S, "true", "hores"))
add(5, "Quantes suplències hem fet?", ["total:i"], '{total: (@S | length)}')
add(5, "Quantes hores té apuntades la Sílvia?", ["hores:i"], sm("hores", S, nm("substitut", "sílvia"), "hores"))
add(5, "Quantes vegades ha substituït la Sílvia?", ["total:i"], cnt(S, nm("substitut", "sílvia")))
add(5, "Quants diners falten per pagar a la gent que substitueix?", ["euros:n"], sm("euros", S, ".cobrat | not", "euros"))
add(5, "Quants diners devem de les suplències que ja s'han fet?", ["euros:n"], sm("euros", S, '.data <= "2027-02-03" and (.cobrat | not)', "euros"))
add(5, "Qui no ha cobrat encara les que ja ha fet?", ["noms:a"], '{noms: ([@S[] | select(.data <= "2027-02-03" and (.cobrat | not)) | .substitut] | unique)}')
add(5, "Quantes suplències no s'han pagat?", ["total:i"], cnt(S, ".cobrat | not"))
add(5, "Quants euros ha cobrat ja en Jordi?", ["euros:n"], sm("euros", S, '%s and .cobrat' % nm("substitut", "jordi"), "euros"))
add(5, "Quantes hores té la suplència més llarga?", ["hores:i"], '@S | max_by(.hores) | {hores: .hores}')
add(5, "Quina suplència paga més i a qui?", ["substitut:s", "euros:n"], '@S | max_by(.euros) | {substitut: .substitut, euros: .euros}')
add(5, "Quina és la suplència més barata i on?", ["euros:n", "escola:s"], '@S | min_by(.euros) | {euros: .euros, escola: .escola}')
add(5, "Qui té la propera suplència i quin dia?", ["substitut:s", "data:d"], '[@S[] | select(.data >= "2027-02-03")] | min_by(.data) | {substitut: .substitut, data: .data}')
add(5, "Qui va fer l'última suplència i on?", ["substitut:s", "escola:s"], '[@S[] | select(.data <= "2027-02-03")] | max_by(.data) | {substitut: .substitut, escola: .escola}')
add(5, "Quina és la suplència més llunyana que tenim apuntada?", ["data:d"], '@S | max_by(.data) | {data: .data}')
add(5, "Quina és la suplència més antiga de la llista i de qui?", ["substitut:s", "data:d"], '@S | min_by(.data) | {substitut: .substitut, data: .data}')
add(5, "Quantes hores de suplència hi ha aquesta setmana?", ["hores:i"], sm("hores", S, R(".data", *WEEK), "hores"))
add(5, "Quants euros de suplències hi ha la setmana que ve?", ["euros:n"], sm("euros", S, R(".data", *NEXTW), "euros"))
add(5, "Quantes hores de suplència es van fer el mes passat?", ["hores:i"], sm("hores", S, R(".data", *LASTM), "hores"))
add(5, "Quants euros de suplències tenim aquest mes?", ["euros:n"], sm("euros", S, R(".data", *MONTH), "euros"))
add(5, "Qui va fer suplència ahir?", ["substitut:s"], 'first(@S[] | select(.data == "2027-02-02")) | {substitut: .substitut}')
add(5, "Tenim alguna suplència demà?", ["hi_ha:b"], '{hi_ha: any(@S[]; .data == "2027-02-04")}')
add(5, "A quina escola va la Mireia el dia 8?", ["escola:s"], 'first(@S[] | select(%s and .data == "2027-02-08")) | {escola: .escola}' % nm("substitut", "mireia"))
add(5, "Quant cobra en Jordi per la del dia 10?", ["euros:n"], 'first(@S[] | select(%s and .data == "2027-02-10")) | {euros: .euros}' % nm("substitut", "jordi"))
add(5, "Quantes hores fa en Jordi a l'Escola Vila Nova?", ["hores:i"], sm("hores", S, '%s and (.escola | ascii_downcase | contains("vila nova"))' % nm("substitut", "jordi"), "hores"))
add(5, "Quantes hores dura de mitjana una suplència?", ["hores:n"], '{hores: ([@S[] | .hores] | add / length)}')
add(5, "La Sílvia ja ha cobrat la del 20 de gener?", ["cobrat:b"], 'first(@S[] | select(%s and .data == "2027-01-20")) | {cobrat: .cobrat}' % nm("substitut", "sílvia"))
add(5, "Quan és la propera suplència d'en Jordi i a quina escola?", ["data:d", "escola:s"], '[@S[] | select(%s and .data >= "2027-02-03")] | min_by(.data) | {data: .data, escola: .escola}' % nm("substitut", "jordi"))
add(5, "Quantes hores de suplència tenim i quant ens deuen els alumnes?", ["hores:i", "euros:n"], '{hores: (([@S[] | .hores] | add) // 0), euros: (([@P[] | select(.pagat | not) | .euros] | add) // 0)}')
add(5, "Quin és el telèfon de la Mireia?", [], None)

# ---------------- data
def rec(keys, rows): return [dict(zip(keys, r)) for r in rows]
tools = [
 {"name": "Classes particulars", "queries": [
  {"name": "classes_particulars", "description": "Les classes particulars, una per fila, amb l'alumne, l'assignatura, el dia, els minuts que dura, el preu en euros i si ja s'ha fet.",
   "records": rec(["alumne","assignatura","data","minuts","preu","feta"], [
    ["Arnau Pujol","anglès","2026-12-29",45,14,True],["Júlia Ferrer","matemàtiques","2027-01-12",60,18,True],
    ["Arnau Pujol","anglès","2027-01-19",45,14,True],["Núria Bosch","física","2027-01-26",90,27,True],
    ["Júlia Ferrer","matemàtiques","2027-02-02",60,18,True],["Pau Grau","català","2027-02-03",30,10,False],
    ["Arnau Pujol","anglès","2027-02-04",45,14,False],["Mònica Soler","química","2027-02-05",75,22,False],
    ["Núria Bosch","física","2027-02-09",90,27,False],["Pau Grau","català","2027-02-11",30,10,False],
    ["Júlia Ferrer","matemàtiques","2027-02-17",60,18,False],["Mònica Soler","química","2027-02-24",75,22,False]])},
  {"name": "cua_alumnes", "description": "Els alumnes que esperen plaça, amb el nom, l'assignatura que volen, el dia que s'hi van apuntar i si és urgent.",
   "records": rec(["nom","assignatura","des_de","urgent"], [
    ["Marc Vidal","matemàtiques","2027-01-15",True],["Laia Camps","anglès","2027-01-28",False],
    ["Oriol Serra","física","2027-02-01",True],["Berta Roca","català","2026-12-30",False],
    ["Joan Mas","química","2027-01-20",False],["Sílvia Pons","matemàtiques","2027-02-02",True]])}]},
 {"name": "Pagaments dels alumnes", "queries": [
  {"name": "pagaments_alumnes", "description": "Els pagaments dels alumnes, amb el nom, el concepte, els euros, quantes classes cobreix, la data límit, si s'ha pagat i de quina forma.",
   "records": rec(["nom","concepte","euros","classes","data_limit","pagat","forma"], [
    ["Júlia Ferrer","classes de gener",72,4,"2027-01-31",True,"bizum"],["Arnau Pujol","classes de gener",56,4,"2027-01-31",True,"efectiu"],
    ["Núria Bosch","classes de gener",108,4,"2027-01-31",True,"transferència"],["Pau Grau","classes de gener",40,4,"2027-01-25",False,"pendent"],
    ["Mònica Soler","classes de gener",66,3,"2027-01-31",False,"pendent"],["Júlia Ferrer","classes de febrer",72,4,"2027-02-28",False,"pendent"],
    ["Arnau Pujol","classes de febrer",56,4,"2027-02-28",False,"pendent"],["Mònica Soler","llibre de química",24,0,"2027-02-05",False,"pendent"],
    ["Núria Bosch","fotocòpies",8,0,"2027-02-02",True,"efectiu"],["Pau Grau","classes de desembre",40,4,"2026-12-31",True,"bizum"]])}]},
 {"name": "Material d'ensenyament", "queries": [
  {"name": "material_ensenyament", "description": "El material que tenim, amb el nom, les unitats, el valor en euros, l'armari on és, si està prestat i el dia de l'última revisió.",
   "records": rec(["material","unitats","valor","armari","prestat","ultima_revisio"], [
    ["Calculadores científiques",6,90,"A1",True,"2027-01-20"],["Compàs i escaire",10,25,"A1",False,"2026-12-28"],
    ["Diccionaris d'anglès",4,60,"B2",True,"2027-01-14"],["Manuals de física",3,75,"B2",False,"2027-02-01"],
    ["Pissarra portàtil",1,35,"C3",False,"2027-01-08"],["Taula periòdica plastificada",8,24,"A1",False,"2027-01-27"],
    ["Lectures en català",12,96,"C3",True,"2027-01-30"],["Auriculars",2,30,"B2",False,"2026-12-30"],
    ["Maqueta de molècules",1,48,"C3",True,"2027-02-02"],["Fitxes de gramàtica",40,20,"A1",False,"2027-01-22"]])}]},
 {"name": "Calendari d'exàmens", "queries": [
  {"name": "calendari_examens", "description": "Els exàmens dels alumnes, amb l'alumne, l'assignatura, el dia, la durada en minuts, el pes en la nota en percentatge i si està preparat.",
   "records": rec(["alumne","assignatura","data","durada_minuts","pes_nota","preparat"], [
    ["Júlia Ferrer","matemàtiques","2027-01-28",90,30,True],["Arnau Pujol","anglès","2027-02-01",60,20,True],
    ["Núria Bosch","física","2027-02-04",120,40,True],["Pau Grau","català","2027-02-10",50,25,False],
    ["Mònica Soler","química","2027-02-12",100,35,False],["Júlia Ferrer","matemàtiques","2027-02-18",90,30,False],
    ["Arnau Pujol","anglès","2027-03-02",60,20,False],["Núria Bosch","física","2027-03-09",120,40,False],
    ["Mònica Soler","química","2027-01-14",100,25,True],["Pau Grau","català","2027-02-03",50,15,True]])}]},
 {"name": "Lloguer de sales", "queries": [
  {"name": "lloguers_sala", "description": "Els lloguers de sales, amb l'entitat, la sala, el dia, les hores, els euros del lloguer, la fiança en euros i si la fiança ja s'ha retornat.",
   "records": rec(["entitat","sala","data","hores","euros","fianca","fianca_retornada"], [
    ["Colla gegantera","sala gran","2027-01-09",4,120,50,True],["Associació de veïns","sala petita","2027-01-16",2,40,20,True],
    ["Esplai Estel","sala gran","2027-01-23",5,150,50,False],["Coral Montseny","sala petita","2027-01-30",3,60,20,False],
    ["Ioga Gràcia","sala mitjana","2027-02-02",2,50,30,False],["Colla gegantera","sala gran","2027-02-06",6,180,50,False],
    ["Aula d'idiomes","sala petita","2027-02-13",3,60,20,False],["Associació de veïns","sala mitjana","2027-02-20",2,50,30,False],
    ["Esplai Estel","sala gran","2027-02-27",5,150,50,False],["Coral Montseny","sala petita","2027-01-05",3,60,20,True]])}]},
 {"name": "Hores de suplències", "queries": [
  {"name": "suplencies_hores", "description": "Les suplències, amb qui substitueix, l'escola, el dia, les hores, els euros que costa i si ja s'ha cobrat.",
   "records": rec(["substitut","escola","data","hores","euros","cobrat"], [
    ["Sílvia Mas","Escola del Pi","2027-01-11",6,90,True],["Jordi Planas","Institut Montjuïc","2027-01-13",5,85,True],
    ["Sílvia Mas","Escola Vila Nova","2027-01-20",4,60,True],["Mireia Casals","Escola del Pi","2027-01-27",6,96,False],
    ["Jordi Planas","Escola del Pi","2027-02-01",3,51,False],["Sílvia Mas","Institut Montjuïc","2027-02-02",5,75,False],
    ["Mireia Casals","Escola Vila Nova","2027-02-08",6,96,False],["Jordi Planas","Escola Vila Nova","2027-02-10",4,68,False],
    ["Sílvia Mas","Escola del Pi","2027-02-15",6,90,False],["Mireia Casals","Institut Montjuïc","2026-12-29",5,80,True]])}]},
]
RECS = {q["name"]: q["records"] for t in tools for q in t["queries"]}
TY = {"s": {"type": "string"}, "n": {"type": "number"}, "i": {"type": "integer"}, "b": {"type": "boolean"},
      "a": {"type": "array", "items": {"type": "string"}}, "d": {"type": "string", "description": "AAAA-MM-DD"}}

examples, dropped, per = [], 0, [0]*6
for t, q, props, f in T:
    if f is None:
        examples.append({"question": q, "schema": {"type": "object", "properties": {"resposta": {"type": "string"}}, "required": ["resposta"]}, "queries": [], "filter": None})
        per[t] += 1; continue
    used = []
    for tok, name in NAMES.items():
        if tok in f: used.append(name)
    flt = f
    for tok, name in NAMES.items(): flt = flt.replace(tok, "." + name)
    sch = {"type": "object", "properties": {}, "required": []}
    for p in props:
        k, ty = p.split(":"); sch["properties"][k] = dict(TY[ty]); sch["required"].append(k)
    inp = {n: RECS[n] for n in used}
    r = subprocess.run(["jq", "-c", flt], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode == 0
    if ok:
        try:
            o = json.loads(r.stdout)
            ok = isinstance(o, dict) and set(o) == set(sch["properties"]) and all(v is not None for v in o.values())
        except Exception: ok = False
    print(("OK  " if ok else "BAD ") + q + "  =>  " + (r.stdout.strip() or r.stderr.strip()))
    if not ok: dropped += 1; continue
    examples.append({"question": q, "schema": sch, "queries": used, "filter": flt}); per[t] += 1

json.dump({"date": DATE, "tools": tools, "examples": examples}, open(OUT, "w"), ensure_ascii=False, indent=1)
print("per tool", per, "kept", len(examples), "dropped", dropped, file=sys.stderr)
