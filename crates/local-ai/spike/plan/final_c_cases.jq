def s(n): {(n):{type:"string"}};
def num(n): {(n):{type:"number"}};
def int(n): {(n):{type:"integer"}};
def arr(n): {(n):{type:"array",items:{type:"string"}}};
def dat(n): {(n):{type:"string",description:"AAAA-MM-DD"}};
def sch(p): {type:"object",properties:p,required:(p|keys_unsorted),additionalProperties:false};
def r2: (.*100|round)/100;
. as $R | [
 ["Quant val anar a Cardona?",["sortides"],sch(num("preu_euros")),{preu_euros:($R.sortides[]|select(.lloc=="Cardona").preu_euros)}],
 ["Quanta gent s'ha apuntat a Prades?",["sortides"],sch(int("apuntats")),{apuntats:($R.sortides[]|select(.lloc=="Prades").apuntats)}],
 ["On vam anar diumenge passat?",["sortides"],sch(s("lloc")),{lloc:($R.sortides[]|select(.data=="2027-05-16").lloc)}],
 ["On deixem els fogons?",["material"],sch(s("ubicacio")),{ubicacio:($R.material[]|select(.article=="Fogons de gas").ubicacio)}],
 ["Quants litres vam fer de la Mel i romer?",["tandes"],sch(num("litres")),{litres:($R.tandes[]|select(.nom=="Mel i romer").litres)}],
 ["Quin estil és la Trapense?",["tandes"],sch(s("estil")),{estil:($R.tandes[]|select(.nom=="Trapense").estil)}],
 ["On vaig veure l'òliba?",["observacions"],sch(s("lloc")),{lloc:($R.observacions[]|select(.especie=="Òliba").lloc)}],
 ["Quants flamencs vaig comptar al final?",["observacions"],sch(int("quantitat")),{quantitat:($R.observacions[]|select(.especie=="Flamenc").quantitat)}],
 ["I ahir, quant va carregar el Pau al bus?",["recarregues"],sch(num("import_euros")),{import_euros:($R.recarregues[]|select(.persona=="Pau" and .data=="2027-05-20").import_euros)}],
 ["Quin dia caduca l'abonament de la Laia?",["abonaments"],sch(dat("data_caducitat")),{data_caducitat:($R.abonaments[]|select(.persona=="Laia").caduca)}],
 ["Qui s'ha endut el violoncel?",["prestecs"],sch(s("estudiant")),{estudiant:($R.prestecs[]|select(.instrument=="Violoncel").estudiant)}],
 ["A quin taller anirà la viola?",["revisions"],sch(s("taller")),{taller:($R.revisions[]|select(.instrument=="Viola").taller)}],
 ["Quantes sortides valen més de 15 euros?",["sortides"],sch(int("quantes")),{quantes:([$R.sortides[]|select(.preu_euros>15)]|length)}],
 ["Quantes tandes de cervesa tinc anotades?",["tandes"],sch(int("total")),{total:($R.tandes|length)}],
 ["Quantes espècies diferents he apuntat aquesta setmana?",["observacions"],sch(int("especies")),{especies:([$R.observacions[]|select(.data>="2027-05-17" and .data<="2027-05-23").especie]|unique|length)}],
 ["Quantes vegades ha recarregat la Marta?",["recarregues"],sch(int("recarregues")),{recarregues:([$R.recarregues[]|select(.persona=="Marta")]|length)}],
 ["Quants instruments no han tornat encara?",["prestecs"],sch(int("pendents")),{pendents:([$R.prestecs[]|select(.retornat==false)]|length)}],
 ["Quants abonaments caduquen aquest mes?",["abonaments"],sch(int("abonaments")),{abonaments:([$R.abonaments[]|select(.caduca>="2027-05-01" and .caduca<="2027-05-31")]|length)}],
 ["Quant s'ha gastat el Pau en recàrregues?",["recarregues"],sch(num("total_euros")),{total_euros:([$R.recarregues[]|select(.persona=="Pau").import_euros]|add|r2)}],
 ["Quants euros s'han carregat aquesta setmana?",["recarregues"],sch(num("total_euros")),{total_euros:([$R.recarregues[]|select(.data>="2027-05-17" and .data<="2027-05-23").import_euros]|add|r2)}],
 ["Quanta gent sumen les sortides de juny?",["sortides"],sch(int("total_apuntats")),{total_apuntats:([$R.sortides[]|select(.data>="2027-06-01" and .data<="2027-06-30").apuntats]|add)}],
 ["Quin és el preu mitjà de les sortides?",["sortides"],sch(num("preu_mitja")),{preu_mitja:([$R.sortides[].preu_euros]|add/length|r2)}],
 ["Quin grau de mitjana tenen les cerveses que ja estan llestes?",["tandes"],sch(num("graus_mitjans")),{graus_mitjans:([$R.tandes[]|select(.llesta).graus_alcohol]|add/length|r2)}],
 ["Quant ens costen les revisions d'aquest mes?",["revisions"],sch(num("total_euros")),{total_euros:([$R.revisions[]|select(.data_revisio>="2027-05-01" and .data_revisio<="2027-05-31").cost_euros]|add|r2)}],
 ["A quins llocs hem de portar tenda?",["sortides"],sch(arr("llocs")),{llocs:[$R.sortides[]|select(.cal_tenda).lloc]}],
 ["Quins ocells he aconseguit fotografiar?",["observacions"],sch(arr("especies")),{especies:[$R.observacions[]|select(.fotografiat).especie]}],
 ["Quins instruments s'han de tornar la setmana que ve?",["prestecs"],sch(arr("instruments")),{instruments:[$R.prestecs[]|select(.retornat==false and .data_retorn>="2027-05-24" and .data_retorn<="2027-05-30").instrument]}],
 ["Quines cerveses passen dels 6 graus?",["tandes"],sch(arr("noms")),{noms:[$R.tandes[]|select(.graus_alcohol>6).nom]}],
 ["Quins dies s'ha recarregat des de l'app?",["recarregues"],sch(arr("dates")),{dates:[$R.recarregues[]|select(.punt_recarrega=="App").data]}],
 ["Quina sortida és la més cara?",["sortides"],sch(s("lloc")),{lloc:($R.sortides|max_by(.preu_euros).lloc)}],
 ["De quin ocell en vaig veure més exemplars?",["observacions"],sch(s("especie")),{especie:($R.observacions|max_by(.quantitat).especie)}],
 ["Quina és la propera sortida?",["sortides"],sch(s("lloc")),{lloc:([$R.sortides[]|select(.data>"2027-05-21")]|min_by(.data).lloc)}],
 ["Quin abonament està més buit?",["abonaments"],sch(s("persona")),{persona:($R.abonaments|min_by(.saldo_euros).persona)}],
 ["Quin va ser l'últim ocell que vaig veure?",["observacions"],sch(s("especie")),{especie:($R.observacions|max_by(.data).especie)}],
 ["On hi ha més gent apuntada i quants són?",["sortides"],sch(s("lloc")+int("apuntats")),($R.sortides|max_by(.apuntats)|{lloc,apuntats})],
 ["Quin instrument té la fiança més cara i quant és?",["prestecs"],sch(s("instrument")+num("fianca_euros")),($R.prestecs|max_by(.fianca_euros)|{instrument,fianca_euros})],
 ["Quina és la tanda més gran i quants litres té?",["tandes"],sch(s("nom")+num("litres")),($R.tandes|max_by(.litres)|{nom,litres})],
 ["Quin és el telèfon de la Clara?",[],sch(s("telefon")),null],
 ["Quant val un bitllet senzill?",[],sch(num("preu_euros")),null],
 ["Quin temps farà dissabte a Prades?",[],sch(s("previsio")),null]
] | map({instruction:.[0],reads:.[1],schema:.[2],expected:.[3]})
