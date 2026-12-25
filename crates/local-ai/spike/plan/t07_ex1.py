EX = []
def e(q, props, queries, f):
    EX.append((q, props, queries, f))

# ---------------- deures ----------------
D = ["deures"]
e("Quan s'ha d'entregar el treball dels ecosistemes?", "data_limit:d", D,
  'first(.deures[] | select(.tasca | ascii_downcase | contains("ecosistemes"))) | {data_limit: .data_entrega}')
e("Quant em portarà la redacció de la tardor?", "minuts:i", D,
  'first(.deures[] | select(.tasca | ascii_downcase | contains("redacció"))) | {minuts: .minuts}')
e("El dictat ja el tinc fet?", "feta:b", D,
  'first(.deures[] | select(.tasca | ascii_downcase | contains("dictat"))) | {feta: .feta}')
e("De quina matèria és el vocabulari de la unit 5?", "assignatura:s", D,
  'first(.deures[] | select(.tasca | ascii_downcase | contains("vocabulari"))) | {assignatura: .assignatura}')
e("Què hem de fer de música?", "tasca:s", D,
  'first(.deures[] | select((.assignatura | ascii_downcase) == "música")) | {tasca: .tasca}')
e("Què tinc d'anglès per demà?", "tasca:s", D,
  'first(.deures[] | select((.assignatura | ascii_downcase) == "anglès" and .data_entrega == "2026-12-01")) | {tasca: .tasca}')
e("Per quin dia és la partitura?", "data:d", D,
  'first(.deures[] | select(.tasca | ascii_downcase | contains("partitura"))) | {data: .data_entrega}')
e("Quants deures tinc apuntats?", "total:i", D, '{total: (.deures | length)}')
e("Quants deures em falten per fer?", "pendents:i", D,
  '{pendents: ([.deures[] | select(.feta | not)] | length)}')
e("Quants deures de català hi ha?", "total:i", D,
  '{total: ([.deures[] | select((.assignatura | ascii_downcase) == "català")] | length)}')
e("Quants deures duren més de mitja hora?", "total:i", D,
  '{total: ([.deures[] | select(.minuts > 30)] | length)}')
e("Quants minuts de deures em queden en total?", "minuts:n", D,
  '{minuts: (([.deures[] | select(.feta | not) | .minuts] | add) // 0)}')
e("Quant triga de mitjana un deure de mates?", "minuts_mitjans:n", D,
  '{minuts_mitjans: ([.deures[] | select((.assignatura | ascii_downcase) == "matemàtiques") | .minuts] | add / length)}')
e("Quants minuts sumen els deures de ciències?", "minuts:n", D,
  '{minuts: (([.deures[] | select((.assignatura | ascii_downcase) == "ciències") | .minuts] | add) // 0)}')
e("De mitjana, quant dura cada deure?", "minuts_mitjans:n", D,
  '{minuts_mitjans: ([.deures[] | .minuts] | add / length)}')
e("Quins deures de socials tinc?", "tasques:a", D,
  '{tasques: [.deures[] | select((.assignatura | ascii_downcase) == "socials") | .tasca]}')
e("De quines assignatures ja he fet deures?", "assignatures:a", D,
  '{assignatures: ([.deures[] | select(.feta) | .assignatura] | unique)}')
e("Quins deures s'han d'entregar al desembre?", "tasques:a", D,
  '{tasques: [.deures[] | select(.data_entrega >= "2026-12-01" and .data_entrega <= "2026-12-31") | .tasca]}')
e("Quins deures pendents es fan en menys de 25 minuts?", "tasques:a", D,
  '{tasques: [.deures[] | select((.feta | not) and .minuts < 25) | .tasca]}')
e("Quin és el deure que porta més temps?", "tasca:s,minuts:i", D,
  '.deures | max_by(.minuts) | {tasca: .tasca, minuts: .minuts}')
e("Què és el primer que he d'entregar a partir d'avui?", "tasca:s,data:d", D,
  '[.deures[] | select(.data_entrega >= "2026-11-30")] | min_by(.data_entrega) | {tasca: .tasca, data: .data_entrega}')
e("Quin deure té la data d'entrega més llunyana?", "tasca:s,data:d", D,
  '.deures | max_by(.data_entrega) | {tasca: .tasca, data: .data_entrega}')
e("Què s'ha d'entregar avui?", "tasques:a", D,
  '{tasques: [.deures[] | select(.data_entrega == "2026-11-30") | .tasca]}')
e("Quins deures s'entreguen aquesta setmana?", "tasques:a", D,
  '{tasques: [.deures[] | select(.data_entrega >= "2026-11-30" and .data_entrega <= "2026-12-06") | .tasca]}')
e("Quants minuts de deures hi ha per la setmana que ve?", "minuts:n", D,
  '{minuts: (([.deures[] | select(.data_entrega >= "2026-12-07" and .data_entrega <= "2026-12-13") | .minuts] | add) // 0)}')
e("Quants deures tocava entregar la setmana passada?", "total:i", D,
  '{total: ([.deures[] | select(.data_entrega >= "2026-11-23" and .data_entrega <= "2026-11-29")] | length)}')
e("Quants deures em queden i quants minuts són?", "pendents:i,minuts:n", D,
  '{pendents: ([.deures[] | select(.feta | not)] | length), minuts: (([.deures[] | select(.feta | not) | .minuts] | add) // 0)}')
e("Quin és el deure més curt i de quina assignatura és?", "tasca:s,assignatura:s", D,
  '.deures | min_by(.minuts) | {tasca: .tasca, assignatura: .assignatura}')
e("Quan és l'examen de mates i quants deures de mates em falten?", "data_examen:d,deures_pendents:i", ["deures", "examens"],
  '{data_examen: (first(.examens[] | select((.assignatura | ascii_downcase) == "matemàtiques" and .data >= "2026-11-30")) | .data), deures_pendents: ([.deures[] | select((.assignatura | ascii_downcase) == "matemàtiques" and (.feta | not))] | length)}')
e("Quina nota vaig treure al darrer treball?", "nota:n", [], None)

# ---------------- examens ----------------
X = ["examens"]
e("A quina hora és l'examen de música?", "hora:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "música")) | {hora: .hora}')
e("On és l'examen d'educació física?", "lloc:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "educació física")) | {lloc: .aula}')
e("Quin dia és l'oral d'anglès?", "dia:d", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "anglès" and .tipus == "oral")) | {dia: .data}')
e("Quant dura l'examen de música?", "minuts:i", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "música")) | {minuts: .durada}')
e("Com és l'examen de català, escrit o què?", "tipus:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "català")) | {tipus: .tipus}')
e("A quina aula és l'examen escrit d'anglès?", "aula:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "anglès" and .tipus == "escrit")) | {aula: .aula}')
e("A quina hora és l'examen de socials del 16 de desembre?", "hora:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "socials" and .data == "2026-12-16")) | {hora: .hora}')
e("Quants exàmens hi ha apuntats?", "total:i", X, '{total: (.examens | length)}')
e("Quants exàmens escrits tenim?", "total:i", X,
  '{total: ([.examens[] | select(.tipus == "escrit")] | length)}')
e("Quants exàmens es fan a l'aula 3?", "total:i", X,
  '{total: ([.examens[] | select((.aula | ascii_downcase) == "aula 3")] | length)}')
e("Quants exàmens de ciències hi ha?", "total:i", X,
  '{total: ([.examens[] | select((.assignatura | ascii_downcase) == "ciències")] | length)}')
e("Quants minuts sumen els exàmens pràctics?", "minuts:n", X,
  '{minuts: (([.examens[] | select(.tipus == "pràctic") | .durada] | add) // 0)}')
e("Quant dura de mitjana un examen escrit?", "minuts_mitjans:n", X,
  '{minuts_mitjans: ([.examens[] | select(.tipus == "escrit") | .durada] | add / length)}')
e("Quants minuts d'examen té anglès entre l'oral i l'escrit?", "minuts:n", X,
  '{minuts: (([.examens[] | select((.assignatura | ascii_downcase) == "anglès") | .durada] | add) // 0)}')
e("Quants minuts seran tots els exàmens de desembre junts?", "minuts:n", X,
  '{minuts: (([.examens[] | select(.data >= "2026-12-01" and .data <= "2026-12-31") | .durada] | add) // 0)}')
e("Quines assignatures fan examen a l'aula 5?", "assignatures:a", X,
  '{assignatures: ([.examens[] | select((.aula | ascii_downcase) == "aula 5") | .assignatura] | unique)}')
e("Quines dates té l'examen de mates?", "dates:a", X,
  '{dates: [.examens[] | select((.assignatura | ascii_downcase) == "matemàtiques") | .data]}')
e("Quines assignatures tenen examen abans de les deu del matí?", "assignatures:a", X,
  '{assignatures: ([.examens[] | select(.hora < "10:00") | .assignatura] | unique)}')
e("Quins exàmens són pràctics?", "assignatures:a", X,
  '{assignatures: [.examens[] | select(.tipus == "pràctic") | .assignatura]}')
e("Quin és l'examen més curt?", "assignatura:s,minuts:i", X,
  '.examens | min_by(.durada) | {assignatura: .assignatura, minuts: .durada}')
e("Quin és el pròxim examen?", "assignatura:s,data:d", X,
  '[.examens[] | select(.data >= "2026-11-30")] | min_by(.data) | {assignatura: .assignatura, data: .data}')
e("Quin va ser l'últim examen que vam fer?", "assignatura:s,data:d", X,
  '[.examens[] | select(.data <= "2026-11-30")] | max_by(.data) | {assignatura: .assignatura, data: .data}')
e("Què tenim demà d'exàmens?", "assignatures:a", X,
  '{assignatures: [.examens[] | select(.data == "2026-12-01") | .assignatura]}')
e("Quins exàmens tinc aquesta setmana?", "assignatures:a", X,
  '{assignatures: [.examens[] | select(.data >= "2026-11-30" and .data <= "2026-12-06") | .assignatura]}')
e("Quants exàmens hi ha la setmana que ve?", "total:i", X,
  '{total: ([.examens[] | select(.data >= "2026-12-07" and .data <= "2026-12-13")] | length)}')
e("Quants exàmens vam tenir la setmana passada?", "total:i", X,
  '{total: ([.examens[] | select(.data >= "2026-11-23" and .data <= "2026-11-29")] | length)}')
e("Quan és l'examen de música i a quina aula?", "data:d,aula:s", X,
  'first(.examens[] | select((.assignatura | ascii_downcase) == "música")) | {data: .data, aula: .aula}')
e("Quants exàmens hi ha en total i quants minuts sumen?", "total:i,minuts:n", X,
  '{total: (.examens | length), minuts: (([.examens[] | .durada] | add) // 0)}')
e("Quin dia és l'oral d'anglès i quin dia tinc anglès d'extraescolar?", "dia_examen:d,dia_extraescolar:s", ["examens", "extraescolars"],
  '{dia_examen: (first(.examens[] | select((.assignatura | ascii_downcase) == "anglès" and .tipus == "oral") | .data)), dia_extraescolar: (first(.extraescolars[] | select((.activitat | ascii_downcase) == "anglès")) | .dia)}')
e("Quin professor corregeix l'examen de català?", "professor:s", [], None)

# ---------------- assistencia ----------------
A = ["assistencia"]
e("Per què va faltar la Núria?", "motiu:s", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "núria" and .estat == "absent")) | {motiu: .motiu}')
e("Quant va trigar en Pau a arribar?", "minuts:i", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "pau" and .estat == "retard")) | {minuts: .minuts_perduts}')
e("Què va passar amb en Jan el 18 de novembre?", "estat:s", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "jan" and .data == "2026-11-18")) | {estat: .estat}')
e("Quin dia va faltar en Biel?", "dia:d", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "biel" and .estat == "absent")) | {dia: .data}')
e("Com ha arribat avui la Mariona?", "estat:s", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "mariona" and .data == "2026-11-30")) | {estat: .estat}')
e("Per què va arribar tard en Jan?", "motiu:s", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "jan" and .estat == "retard")) | {motiu: .motiu}')
e("Quan va arribar tard la Núria?", "data:d", A,
  'first(.assistencia[] | select((.alumne | ascii_downcase) == "núria" and .estat == "retard")) | {data: .data}')
e("Quantes incidències hi ha apuntades?", "total:i", A, '{total: (.assistencia | length)}')
e("Quantes vegades ha faltat la Laia?", "total:i", A,
  '{total: ([.assistencia[] | select((.alumne | ascii_downcase) == "laia" and .estat == "absent")] | length)}')
e("Quants retards hi ha hagut en total?", "total:i", A,
  '{total: ([.assistencia[] | select(.estat == "retard")] | length)}')
e("Quantes absències hi ha per grip?", "total:i", A,
  '{total: ([.assistencia[] | select(.estat == "absent" and (.motiu | ascii_downcase) == "grip")] | length)}')
e("Quants minuts de classe ha perdut en Pau?", "minuts:n", A,
  '{minuts: (([.assistencia[] | select((.alumne | ascii_downcase) == "pau") | .minuts_perduts] | add) // 0)}')
e("Quants minuts s'han perdut en total per retards?", "minuts:n", A,
  '{minuts: (([.assistencia[] | select(.estat == "retard") | .minuts_perduts] | add) // 0)}')
e("Quant triga de mitjana qui arriba tard?", "minuts_mitjans:n", A,
  '{minuts_mitjans: ([.assistencia[] | select(.estat == "retard") | .minuts_perduts] | add / length)}')
e("Quants minuts de classe s'han perdut per la grip?", "minuts:n", A,
  '{minuts: (([.assistencia[] | select((.motiu | ascii_downcase) == "grip") | .minuts_perduts] | add) // 0)}')
e("Qui ha faltat per anar al dentista?", "alumnes:a", A,
  '{alumnes: [.assistencia[] | select((.motiu | ascii_downcase) == "dentista") | .alumne]}')
e("Quins alumnes han arribat tard alguna vegada?", "alumnes:a", A,
  '{alumnes: ([.assistencia[] | select(.estat == "retard") | .alumne] | unique)}')
e("Quins dies va faltar la Laia?", "dates:a", A,
  '{dates: [.assistencia[] | select((.alumne | ascii_downcase) == "laia" and .estat == "absent") | .data]}')
e("Quins dies hi ha hagut retards per l'autobús?", "dates:a", A,
  '{dates: [.assistencia[] | select(.estat == "retard" and (.motiu | ascii_downcase) == "autobús") | .data]}')
e("Qui ha arribat més tard de tots?", "alumne:s,minuts:i", A,
  '[.assistencia[] | select(.estat == "retard")] | max_by(.minuts_perduts) | {alumne: .alumne, minuts: .minuts_perduts}')
e("Quan va ser l'última vegada que va faltar la Laia?", "data:d", A,
  '[.assistencia[] | select((.alumne | ascii_downcase) == "laia" and .estat == "absent")] | max_by(.data) | {data: .data}')
e("Quin és l'incident més antic de la llista?", "alumne:s,data:d", A,
  '.assistencia | min_by(.data) | {alumne: .alumne, data: .data}')
e("Qui ha faltat avui?", "alumnes:a", A,
  '{alumnes: [.assistencia[] | select(.estat == "absent" and .data == "2026-11-30") | .alumne]}')
e("Quantes faltes hi va haver la setmana passada?", "total:i", A,
  '{total: ([.assistencia[] | select(.estat == "absent" and .data >= "2026-11-23" and .data <= "2026-11-29")] | length)}')
e("Quants retards hi ha hagut els últims 7 dies?", "total:i", A,
  '{total: ([.assistencia[] | select(.estat == "retard" and .data >= "2026-11-24" and .data <= "2026-11-30")] | length)}')
e("Quantes faltes portem aquest mes?", "total:i", A,
  '{total: ([.assistencia[] | select(.estat == "absent" and .data >= "2026-11-01" and .data <= "2026-11-30")] | length)}')
e("Quantes faltes i quants retards ha tingut en Pau?", "faltes:i,retards:i", A,
  '{faltes: ([.assistencia[] | select((.alumne | ascii_downcase) == "pau" and .estat == "absent")] | length), retards: ([.assistencia[] | select((.alumne | ascii_downcase) == "pau" and .estat == "retard")] | length)}')
e("Quantes faltes ha fet en Jan i quants minuts ha perdut en total?", "faltes:i,minuts:n", A,
  '{faltes: ([.assistencia[] | select((.alumne | ascii_downcase) == "jan" and .estat == "absent")] | length), minuts: (([.assistencia[] | select((.alumne | ascii_downcase) == "jan") | .minuts_perduts] | add) // 0)}')
e("A quines extraescolars va en Pau i quantes faltes ha fet?", "extraescolars:a,faltes:i", ["assistencia", "extraescolars"],
  '{extraescolars: [.extraescolars[] | select(any(.apuntats[]; ascii_downcase == "pau")) | .activitat], faltes: ([.assistencia[] | select((.alumne | ascii_downcase) == "pau" and .estat == "absent")] | length)}')
e("Qui és la tutora de la Laia?", "tutora:s", [], None)
