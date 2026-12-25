EX = []
def e(q, props, queries, f):
    EX.append((q, props, queries, f))

# ---------------- menu_menjador ----------------
M = ["menu_menjador"]
e("Què hi ha de primer el 4 de desembre?", "primer_plat:s", M,
  'first(.menu_menjador[] | select(.data == "2026-12-04")) | {primer_plat: .primer_plat}')
e("Quantes calories té el menú del 3 de desembre?", "calories:i", M,
  'first(.menu_menjador[] | select(.data == "2026-12-03")) | {calories: .calories}')
e("Quin dia hi ha botifarra amb mongetes?", "dia:d", M,
  'first(.menu_menjador[] | select(.segon_plat | ascii_downcase | contains("botifarra"))) | {dia: .data}')
e("Quan hi ha amanida?", "data:d", M,
  'first(.menu_menjador[] | select(.primer_plat | ascii_downcase | contains("amanida"))) | {data: .data}')
e("Què hi ha de postres el dia de la crema de carbassa?", "postres:s", M,
  'first(.menu_menjador[] | select(.primer_plat | ascii_downcase | contains("crema de carbassa"))) | {postres: .postres}')
e("Amb què acompanyen l'escudella?", "segon_plat:s", M,
  'first(.menu_menjador[] | select(.primer_plat | ascii_downcase | contains("escudella"))) | {segon_plat: .segon_plat}')
e("Quin primer porta el dia que hi ha lluç arrebossat?", "primer_plat:s", M,
  'first(.menu_menjador[] | select(.segon_plat | ascii_downcase | contains("lluç"))) | {primer_plat: .primer_plat}')
e("Quants menús hi ha apuntats?", "total:i", M, '{total: (.menu_menjador | length)}')
e("Quants dies hi ha fruita de postres?", "total:i", M,
  '{total: ([.menu_menjador[] | select((.postres | ascii_downcase) == "fruita")] | length)}')
e("Quants menús passen de les 750 calories?", "total:i", M,
  '{total: ([.menu_menjador[] | select(.calories > 750)] | length)}')
e("Quantes vegades hi ha pollastre rostit?", "total:i", M,
  '{total: ([.menu_menjador[] | select(.segon_plat | ascii_downcase | contains("pollastre"))] | length)}')
e("Quantes calories sumen els menús amb iogurt?", "calories:n", M,
  '{calories: (([.menu_menjador[] | select((.postres | ascii_downcase) == "iogurt") | .calories] | add) // 0)}')
e("Quantes calories té de mitjana un menú?", "calories_mitjanes:n", M,
  '{calories_mitjanes: ([.menu_menjador[] | .calories] | add / length)}')
e("Quantes calories de mitjana tenen els menús que acaben amb flam?", "calories_mitjanes:n", M,
  '{calories_mitjanes: ([.menu_menjador[] | select((.postres | ascii_downcase) == "flam") | .calories] | add / length)}')
e("Quantes calories sumen els dies de truita de patates?", "calories:n", M,
  '{calories: (([.menu_menjador[] | select(.segon_plat | ascii_downcase | contains("truita")) | .calories] | add) // 0)}')
e("Quins dies hi ha macarrons?", "dates:a", M,
  '{dates: [.menu_menjador[] | select(.primer_plat | ascii_downcase | contains("macarrons")) | .data]}')
e("Quins primers plats són sopa?", "primers:a", M,
  '{primers: [.menu_menjador[] | select(.primer_plat | ascii_downcase | contains("sopa")) | .primer_plat]}')
e("Què hi ha de segon quan el menú és de menys de 700 calories?", "segons:a", M,
  '{segons: [.menu_menjador[] | select(.calories < 700) | .segon_plat]}')
e("Quins dies hi ha flam?", "dates:a", M,
  '{dates: [.menu_menjador[] | select((.postres | ascii_downcase) == "flam") | .data]}')
e("Quin és el dia que es menja més calòric?", "data:d,calories:i", M,
  '.menu_menjador | max_by(.calories) | {data: .data, calories: .calories}')
e("Quin és el menú més lleuger i de què és el primer?", "primer_plat:s,calories:i", M,
  '.menu_menjador | min_by(.calories) | {primer_plat: .primer_plat, calories: .calories}')
e("Quan va ser l'última vegada que van posar iogurt?", "data:d", M,
  '[.menu_menjador[] | select((.postres | ascii_downcase) == "iogurt" and .data <= "2026-11-30")] | max_by(.data) | {data: .data}')
e("Què es menja avui?", "primer_plat:s,segon_plat:s", M,
  'first(.menu_menjador[] | select(.data == "2026-11-30")) | {primer_plat: .primer_plat, segon_plat: .segon_plat}')
e("De postres què hi ha demà?", "postres:s", M,
  'first(.menu_menjador[] | select(.data == "2026-12-01")) | {postres: .postres}')
e("Quantes calories sumen els menús d'aquesta setmana?", "calories:n", M,
  '{calories: (([.menu_menjador[] | select(.data >= "2026-11-30" and .data <= "2026-12-06") | .calories] | add) // 0)}')
e("Quins segons plats van fer la setmana passada?", "segons:a", M,
  '{segons: [.menu_menjador[] | select(.data >= "2026-11-23" and .data <= "2026-11-29") | .segon_plat]}')
e("Quantes calories té el menú d'avui i què hi ha de postres?", "calories:i,postres:s", M,
  'first(.menu_menjador[] | select(.data == "2026-11-30")) | {calories: .calories, postres: .postres}')
e("Quants dies hi ha flam i quantes calories sumen aquests menús?", "total:i,calories:n", M,
  '{total: ([.menu_menjador[] | select((.postres | ascii_downcase) == "flam")] | length), calories: (([.menu_menjador[] | select((.postres | ascii_downcase) == "flam") | .calories] | add) // 0)}')
e("Quines postres hi ha demà i quin examen tinc?", "postres:s,examen:s", ["menu_menjador", "examens"],
  '{postres: (first(.menu_menjador[] | select(.data == "2026-12-01")) | .postres), examen: (first(.examens[] | select(.data == "2026-12-01")) | .assignatura)}')
e("Quant val el menjador al mes?", "euros:n", [], None)

# ---------------- quotes_ampa ----------------
Q = ["quotes_ampa"]
e("Quant val l'excursió de Nadal?", "euros:n", Q,
  'first(.quotes_ampa[] | select(.concepte | ascii_downcase | contains("excursió"))) | {euros: .euros}')
e("Els Vidal han pagat la quota anual?", "pagada:b", Q,
  'first(.quotes_ampa[] | select((.familia | ascii_downcase) == "vidal" and (.concepte | ascii_downcase | contains("quota")))) | {pagada: .pagada}')
e("Fins quan es poden pagar les samarretes?", "data_limit:d", Q,
  'first(.quotes_ampa[] | select(.concepte | ascii_downcase | contains("samarretes"))) | {data_limit: .data_limit}')
e("Quant val la quota de l'AMPA de tot l'any?", "euros:n", Q,
  'first(.quotes_ampa[] | select(.concepte | ascii_downcase | contains("quota anual"))) | {euros: .euros}')
e("Fins quin dia tenen els Roca per pagar l'excursió?", "data:d", Q,
  'first(.quotes_ampa[] | select((.familia | ascii_downcase) == "roca" and (.concepte | ascii_downcase | contains("excursió")))) | {data: .data_limit}')
e("Els Mas han pagat les samarretes?", "pagada:b", Q,
  'first(.quotes_ampa[] | select((.familia | ascii_downcase) == "mas" and (.concepte | ascii_downcase | contains("samarretes")))) | {pagada: .pagada}')
e("Els Soler ja han pagat l'excursió?", "pagada:b", Q,
  'first(.quotes_ampa[] | select((.familia | ascii_downcase) == "soler" and (.concepte | ascii_downcase | contains("excursió")))) | {pagada: .pagada}')
e("Quants rebuts hi ha en total?", "total:i", Q, '{total: (.quotes_ampa | length)}')
e("Quants pagaments falten per fer?", "total:i", Q,
  '{total: ([.quotes_ampa[] | select(.pagada | not)] | length)}')
e("Quantes famílies han pagat la quota anual?", "total:i", Q,
  '{total: ([.quotes_ampa[] | select((.concepte | ascii_downcase) == "quota anual" and .pagada)] | length)}')
e("Quants rebuts té la família Puig?", "total:i", Q,
  '{total: ([.quotes_ampa[] | select((.familia | ascii_downcase) == "puig")] | length)}')
e("Quants diners falten per cobrar?", "euros:n", Q,
  '{euros: (([.quotes_ampa[] | select(.pagada | not) | .euros] | add) // 0)}')
e("Quant s'ha recaptat fins ara?", "euros:n", Q,
  '{euros: (([.quotes_ampa[] | select(.pagada) | .euros] | add) // 0)}')
e("Quant han de pagar en total els Puig?", "euros:n", Q,
  '{euros: (([.quotes_ampa[] | select((.familia | ascii_downcase) == "puig") | .euros] | add) // 0)}')
e("Quin import té de mitjana cada rebut?", "euros_mitjans:n", Q,
  '{euros_mitjans: ([.quotes_ampa[] | .euros] | add / length)}')
e("Qui no ha pagat la quota anual?", "families:a", Q,
  '{families: [.quotes_ampa[] | select((.concepte | ascii_downcase) == "quota anual" and (.pagada | not)) | .familia]}')
e("Quines famílies han pagat l'excursió?", "families:a", Q,
  '{families: [.quotes_ampa[] | select((.concepte | ascii_downcase | contains("excursió")) and .pagada) | .familia]}')
e("Què han de pagar els Roca?", "conceptes:a", Q,
  '{conceptes: [.quotes_ampa[] | select((.familia | ascii_downcase) == "roca") | .concepte]}')
e("Quines famílies deuen alguna cosa?", "families:a", Q,
  '{families: ([.quotes_ampa[] | select(.pagada | not) | .familia] | unique)}')
e("Quin és el rebut més barat?", "familia:s,euros:n", Q,
  '.quotes_ampa | min_by(.euros) | {familia: .familia, euros: .euros}')
e("Quin és el proper pagament que venç?", "concepte:s,data_limit:d", Q,
  '[.quotes_ampa[] | select(.data_limit >= "2026-11-30")] | min_by(.data_limit) | {concepte: .concepte, data_limit: .data_limit}')
e("Quin va ser l'últim pagament que va vèncer?", "concepte:s,data_limit:d", Q,
  '[.quotes_ampa[] | select(.data_limit <= "2026-11-30")] | max_by(.data_limit) | {concepte: .concepte, data_limit: .data_limit}')
e("Quina família ha de pagar més per les samarretes?", "familia:s,euros:n", Q,
  '[.quotes_ampa[] | select(.concepte | ascii_downcase | contains("samarretes"))] | max_by(.euros) | {familia: .familia, euros: .euros}')
e("Qui té un pagament que venç avui?", "families:a", Q,
  '{families: [.quotes_ampa[] | select(.data_limit == "2026-11-30") | .familia]}')
e("Quants rebuts venen aquesta setmana?", "total:i", Q,
  '{total: ([.quotes_ampa[] | select(.data_limit >= "2026-11-30" and .data_limit <= "2026-12-06")] | length)}')
e("Quants diners vencen la setmana que ve?", "euros:n", Q,
  '{euros: (([.quotes_ampa[] | select(.data_limit >= "2026-12-07" and .data_limit <= "2026-12-13") | .euros] | add) // 0)}')
e("Quants diners han vençut aquest mes?", "euros:n", Q,
  '{euros: (([.quotes_ampa[] | select(.data_limit >= "2026-11-01" and .data_limit <= "2026-11-30") | .euros] | add) // 0)}')
e("Quants rebuts falten i quants euros sumen?", "total:i,euros:n", Q,
  '{total: ([.quotes_ampa[] | select(.pagada | not)] | length), euros: (([.quotes_ampa[] | select(.pagada | not) | .euros] | add) // 0)}')
e("Quant han pagat els Puig i quant els queda per pagar?", "pagat:n,pendent:n", Q,
  '{pagat: (([.quotes_ampa[] | select((.familia | ascii_downcase) == "puig" and .pagada) | .euros] | add) // 0), pendent: (([.quotes_ampa[] | select((.familia | ascii_downcase) == "puig" and (.pagada | not)) | .euros] | add) // 0)}')
e("Quant val l'excursió de Nadal i quant val escacs al mes?", "excursio:n,escacs:n", ["quotes_ampa", "extraescolars"],
  '{excursio: (first(.quotes_ampa[] | select(.concepte | ascii_downcase | contains("excursió"))) | .euros), escacs: (first(.extraescolars[] | select((.activitat | ascii_downcase) == "escacs")) | .preu_mensual)}')
e("Quin és l'IBAN de l'AMPA?", "iban:s", [], None)

# ---------------- extraescolars ----------------
S = ["extraescolars"]
e("Qui porta el teatre?", "monitor:s", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "teatre")) | {monitor: .monitor}')
e("Quant val robòtica cada mes?", "euros:n", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "robòtica")) | {euros: .preu_mensual}')
e("Quin dia de la setmana són els escacs?", "dia:s", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "escacs")) | {dia: .dia}')
e("Quan toca el pròxim bàsquet?", "data:d", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "bàsquet")) | {data: .propera_sessio}')
e("Qui s'ha apuntat a cant coral?", "noms:a", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "cant coral")) | {noms: .apuntats}')
e("Quants nens fan dansa?", "nens:i", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "dansa")) | {nens: (.apuntats | length)}')
e("Qui fa de monitor de pintura?", "monitor:s", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "pintura")) | {monitor: .monitor}')
e("Quantes extraescolars hi ha?", "total:i", S, '{total: (.extraescolars | length)}')
e("Quantes activitats porta la Marta?", "total:i", S,
  '{total: ([.extraescolars[] | select((.monitor | ascii_downcase) == "marta")] | length)}')
e("A quantes extraescolars va en Pau?", "total:i", S,
  '{total: ([.extraescolars[] | select(any(.apuntats[]; ascii_downcase == "pau"))] | length)}')
e("Quantes activitats hi ha els dimarts?", "total:i", S,
  '{total: ([.extraescolars[] | select((.dia | ascii_downcase) == "dimarts")] | length)}')
e("Quant paga al mes la Laia en extraescolars?", "euros:n", S,
  '{euros: (([.extraescolars[] | select(any(.apuntats[]; ascii_downcase == "laia")) | .preu_mensual] | add) // 0)}')
e("Quin és el preu mitjà de les activitats?", "euros_mitjans:n", S,
  '{euros_mitjans: ([.extraescolars[] | .preu_mensual] | add / length)}')
e("Quant sumen les activitats d'en Jordi?", "euros:n", S,
  '{euros: (([.extraescolars[] | select((.monitor | ascii_downcase) == "jordi") | .preu_mensual] | add) // 0)}')
e("Quantes inscripcions hi ha entre totes les activitats?", "inscripcions:i", S,
  '{inscripcions: ([.extraescolars[] | (.apuntats | length)] | add)}')
e("A quines activitats va en Biel?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select(any(.apuntats[]; ascii_downcase == "biel")) | .activitat]}')
e("Quines activitats porta en Quim?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select((.monitor | ascii_downcase) == "quim") | .activitat]}')
e("Quines extraescolars costen menys de 25 euros?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select(.preu_mensual < 25) | .activitat]}')
e("Quines activitats hi ha els dijous?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select((.dia | ascii_downcase) == "dijous") | .activitat]}')
e("Quina és l'extraescolar més cara?", "activitat:s,euros:n", S,
  '.extraescolars | max_by(.preu_mensual) | {activitat: .activitat, euros: .preu_mensual}')
e("Quina extraescolar és la més barata?", "activitat:s,euros:n", S,
  '.extraescolars | min_by(.preu_mensual) | {activitat: .activitat, euros: .preu_mensual}')
e("Quina és la propera activitat que toca?", "activitat:s,data:d", S,
  '[.extraescolars[] | select(.propera_sessio >= "2026-11-30")] | min_by(.propera_sessio) | {activitat: .activitat, data: .propera_sessio}')
e("Quines extraescolars hi ha avui?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select(.propera_sessio == "2026-11-30") | .activitat]}')
e("Què hi ha demà després de l'escola?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select(.propera_sessio == "2026-12-01") | .activitat]}')
e("Quantes activitats tenim aquesta setmana?", "total:i", S,
  '{total: ([.extraescolars[] | select(.propera_sessio >= "2026-11-30" and .propera_sessio <= "2026-12-06")] | length)}')
e("Quines activitats toquen la setmana que ve?", "activitats:a", S,
  '{activitats: [.extraescolars[] | select(.propera_sessio >= "2026-12-07" and .propera_sessio <= "2026-12-13") | .activitat]}')
e("Quant val l'anglès i qui el porta?", "euros:n,monitor:s", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "anglès")) | {euros: .preu_mensual, monitor: .monitor}')
e("Quants nens fan teatre i qui el porta?", "nens:i,monitor:s", S,
  'first(.extraescolars[] | select((.activitat | ascii_downcase) == "teatre")) | {nens: (.apuntats | length), monitor: .monitor}')
e("Quin dia és el teatre i quants deures tinc per demà?", "dia:s,deures:i", ["extraescolars", "deures"],
  '{dia: (first(.extraescolars[] | select((.activitat | ascii_downcase) == "teatre")) | .dia), deures: ([.deures[] | select(.data_entrega == "2026-12-01")] | length)}')
e("Quantes places lliures queden a robòtica?", "places:i", [], None)
