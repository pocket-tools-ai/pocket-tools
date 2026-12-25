import json, subprocess
D = "2027-03-23"
def R(keys, rows): return [dict(zip(keys, r)) for r in rows]
data = {
"assajos": ("Assajos", "Assajos de l'obra: de cada un, la data, l'escena que es treballa, els minuts que dura, quanta gent hi està convocada, qui el dirigeix i si està confirmat.",
 R(["data","escena","minuts","convocats","qui_dirigeix","confirmat"],[
 ["2027-02-16","Escena del ball",90,12,"Marta Vilà",True],
 ["2027-02-23","Escena de la tempesta",120,14,"Jordi Pons",True],
 ["2027-03-02","Escena del ball",105,11,"Marta Vilà",True],
 ["2027-03-09","Monòleg final",60,6,"Núria Soler",True],
 ["2027-03-16","Escena de la tempesta",150,15,"Jordi Pons",True],
 ["2027-03-20","Escena del judici",135,13,"Marta Vilà",True],
 ["2027-03-22","Monòleg final",75,7,"Núria Soler",True],
 ["2027-03-24","Escena del judici",120,10,"Jordi Pons",True],
 ["2027-03-27","Assaig general",180,18,"Marta Vilà",False],
 ["2027-04-03","Escena del ball",90,12,"Núria Soler",False],
 ["2027-04-10","Assaig general",210,18,"Marta Vilà",False],
 ["2027-04-17","Escena de la tempesta",120,14,"Jordi Pons",False]])),
"peces": ("Vestuari i atrezzo", "Vestits i atrezzo prestats: de cada cosa, el nom, qui la té, quantes unitats són, la fiança en euros, si ja s'ha tornat i la data límit per tornar-la.",
 R(["peca","qui_ho_te","unitats","fianca","retornat","data_limit"],[
 ["Vestit de reina","Laia Ferrer",1,40,False,"2027-03-20"],
 ["Capes de vellut","Pau Mas",4,60,True,"2027-03-05"],
 ["Corones de cartró","Laia Ferrer",6,12,True,"2027-02-25"],
 ["Espases de fusta","Oriol Camps",5,30,False,"2027-03-26"],
 ["Barrets de feltre","Pau Mas",8,24,False,"2027-03-31"],
 ["Llanterna antiga","Núria Soler",2,20,True,"2027-03-10"],
 ["Botes de pell","Oriol Camps",3,45,False,"2027-04-05"],
 ["Mocadors de seda","Laia Ferrer",10,15,False,"2027-04-12"],
 ["Cadira de roure","Joan Riba",1,25,True,"2027-03-18"],
 ["Màscares venecianes","Núria Soler",7,35,False,"2027-03-23"]])),
"vendes": ("Venda d'entrades", "Compres d'entrades: de cada una, el dia de la compra, qui compra, quantes entrades, els euros, si ja ha pagat i el torn de la funció.",
 R(["data","comprador","entrades","euros","pagat","torn"],[
 ["2027-02-12","Anna Puig",4,32,True,"Dissabte tarda"],
 ["2027-02-19","Ferran Bosch",2,16,True,"Diumenge tarda"],
 ["2027-02-27","Mercè Roca",6,48,True,"Dissabte tarda"],
 ["2027-03-08","Anna Puig",3,24,True,"Divendres nit"],
 ["2027-03-12","Quim Serra",5,40,False,"Dissabte tarda"],
 ["2027-03-16","Mercè Roca",2,16,True,"Diumenge tarda"],
 ["2027-03-19","Ona Garcia",8,64,False,"Divendres nit"],
 ["2027-03-21","Ferran Bosch",4,32,True,"Dissabte tarda"],
 ["2027-03-22","Quim Serra",2,16,False,"Divendres nit"],
 ["2027-03-23","Ona Garcia",10,80,True,"Diumenge tarda"]])),
"disponibilitat": ("Disponibilitat del repartiment", "Actors i actrius del repartiment: de cadascú, el nom, el paper, els dies de la setmana que pot, les hores setmanals que hi dedica, quantes vegades ha faltat i el dia que va respondre l'última vegada.",
 R(["nom","paper","dies","hores","faltes","resposta"],[
 ["Sílvia Costa","Lady Macbeth",["dilluns","dimarts","dijous"],8,0,"2027-03-20"],
 ["Pau Mas","Macbeth",["dimecres","dissabte"],6,2,"2027-03-18"],
 ["Laia Ferrer","Reina",["dilluns","divendres","dissabte"],10,1,"2027-03-22"],
 ["Oriol Camps","Banquo",["dijous","dissabte"],5,3,"2027-03-10"],
 ["Núria Soler","Bruixa",["dimarts","dimecres","dijous"],12,0,"2027-03-23"],
 ["Joan Riba","Duncan",["dissabte","diumenge"],4,4,"2027-02-28"],
 ["Carla Bosch","Bruixa",["dilluns","dimarts"],7,1,"2027-03-15"],
 ["Èric Vidal","Soldat",["divendres","dissabte","diumenge"],9,0,"2027-03-21"]])),
"despeses": ("Despeses", "Despeses de la companyia: de cada una, el dia, el concepte, els euros, les unitats comprades, qui les ha pagat i si ja s'han reemborsat.",
 R(["data","concepte","euros","unitats","qui_ho_ha_pagat","reemborsada"],[
 ["2027-02-13","Tela per a vestits",85,6,"Laia Ferrer",True],
 ["2027-02-20","Pintura per al decorat",62,5,"Jordi Pons",True],
 ["2027-02-26","Lloguer de projector",45,1,"Marta Vilà",True],
 ["2027-03-02","Refrigeri per a l'assaig",24,1,"Marta Vilà",True],
 ["2027-03-04","Fusta per al decorat",120,12,"Oriol Camps",True],
 ["2027-03-10","Impressió de cartells",38,50,"Anna Puig",True],
 ["2027-03-14","Tela per a cortines",96,8,"Laia Ferrer",False],
 ["2027-03-19","Impressió de programes",54,100,"Anna Puig",False],
 ["2027-03-22","Maquillatge",29,4,"Núria Soler",False],
 ["2027-03-23","Bombetes de llum",18,10,"Jordi Pons",False]])),
"reserves": ("Reserves de sales", "Sales reservades: de cada reserva, el lloc, el dia, les hores, el preu en euros, qui la porta i si està confirmada.",
 R(["lloc","data","hores","preu","contacte","confirmada"],[
 ["Ateneu de Sabadell","2027-02-20",3,150,"Rosa Pujol",True],
 ["Casal de Cultura","2027-03-06",4,120,"Pere Anglada",True],
 ["Sala Gran del Foment","2027-03-13",5,300,"Rosa Pujol",True],
 ["Auditori de Manresa","2027-03-20",6,480,"Enric Casals",True],
 ["Casal de Cultura","2027-03-24",3,90,"Pere Anglada",True],
 ["Teatre de Solsona","2027-03-27",8,640,"Mireia Torres",False],
 ["Pavelló de Berga","2027-04-03",4,200,"Enric Casals",False],
 ["Sala Gran del Foment","2027-04-10",6,360,"Rosa Pujol",True],
 ["Auditori de Manresa","2027-04-17",7,560,"Enric Casals",False],
 ["Teatre de Solsona","2027-04-24",6,480,"Mireia Torres",True]])),
}
T = {"s":{"type":"string"},"n":{"type":"number"},"i":{"type":"integer"},"b":{"type":"boolean"},
     "a":{"type":"array","items":{"type":"string"}},"d":{"type":"string","description":"AAAA-MM-DD"}}
EX = []
def ex(q, props, queries, f):
    EX.append({"question": q, "schema": {"type":"object","properties":{k:T[v] for k,v in props.items()},"required":list(props)}, "queries": queries, "filter": f})
def no(q): EX.append({"question": q, "schema": {"type":"object","properties":{"resposta":T["s"]},"required":["resposta"]}, "queries": [], "filter": None})
def rg(f,a,b): return f'select({f} >= "{a}" and {f} <= "{b}")'
W=("2027-03-22","2027-03-28"); NW=("2027-03-29","2027-04-04"); LW=("2027-03-15","2027-03-21"); M=("2027-03-01","2027-03-31"); LM=("2027-02-01","2027-02-28"); L7=("2027-03-16","2027-03-23")
lc = lambda f,v: f'({f} | ascii_downcase | contains("{v}"))'

# ---- assajos
A=".assajos"
ex("Quant dura l'assaig del 10 d'abril?",{"minuts":"n"},["assajos"],f'first({A}[] | select(.data == "2027-04-10")) | {{minuts: .minuts}}')
ex("Qui porta l'assaig de demà?",{"qui":"s"},["assajos"],f'first({A}[] | select(.data == "2027-03-24")) | {{qui: .qui_dirigeix}}')
ex("Ja està confirmat l'assaig del 3 d'abril?",{"confirmat":"b"},["assajos"],f'first({A}[] | select(.data == "2027-04-03")) | {{confirmat: .confirmat}}')
ex("Quan és el proper assaig de la tempesta?",{"data":"d"},["assajos"],f'[{A}[] | select({lc(".escena","tempesta")} and .data >= "{D}")] | min_by(.data) | {{data: .data}}')
ex("Quants assajos hi ha apuntats?",{"total":"i"},["assajos"],f'{{total: ({A} | length)}}')
ex("Quants assajos encara no tenen confirmació?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | select(.confirmat | not)] | length)}}')
ex("Quants n'ha dirigit la Marta?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | select({lc(".qui_dirigeix","marta")})] | length)}}')
ex("Quants assajos de la tempesta hi ha?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | select({lc(".escena","tempesta")})] | length)}}')
ex("Quants minuts hi dedicarem als assajos que falten confirmar?",{"minuts":"n"},["assajos"],f'{{minuts: (([{A}[] | select(.confirmat | not) | .minuts] | add) // 0)}}')
ex("Quants minuts hi ha entre tots els assajos de la Marta?",{"minuts":"n"},["assajos"],f'{{minuts: (([{A}[] | select({lc(".qui_dirigeix","marta")}) | .minuts] | add) // 0)}}')
ex("Quanta gent hem convocat entre tots els assajos del ball?",{"persones":"n"},["assajos"],f'{{persones: (([{A}[] | select({lc(".escena","ball")}) | .convocats] | add) // 0)}}')
ex("Quant dura de mitjana un assaig?",{"minuts":"n"},["assajos"],f'{{minuts: ([{A}[] | .minuts] | add / length)}}')
ex("Quines dates d'assaig no dirigeix la Marta?",{"dates":"a"},["assajos"],f'{{dates: [{A}[] | select({lc(".qui_dirigeix","marta")} | not) | .data]}}')
ex("Quines escenes encara no estan confirmades?",{"escenes":"a"},["assajos"],f'{{escenes: ([{A}[] | select(.confirmat | not) | .escena] | unique)}}')
ex("Quins assajos duren més de dues hores?",{"dates":"a"},["assajos"],f'{{dates: [{A}[] | select(.minuts > 120) | .data]}}')
ex("Quines escenes assaja la Núria?",{"escenes":"a"},["assajos"],f'{{escenes: ([{A}[] | select({lc(".qui_dirigeix","núria")}) | .escena] | unique)}}')
ex("Quin és l'assaig més llarg i quant dura?",{"escena":"s","minuts":"n"},["assajos"],f'{A} | max_by(.minuts) | {{escena: .escena, minuts: .minuts}}')
ex("Quin va ser l'últim assaig que ja hem fet?",{"escena":"s","data":"d"},["assajos"],f'[{A}[] | select(.data <= "{D}")] | max_by(.data) | {{escena: .escena, data: .data}}')
ex("Quin és l'assaig més curt?",{"escena":"s","minuts":"n"},["assajos"],f'{A} | min_by(.minuts) | {{escena: .escena, minuts: .minuts}}')
ex("Quants assajos tenim aquesta setmana?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | {rg(".data",*W)}] | length)}}')
ex("Quants minuts d'assaig tenim aquesta setmana?",{"minuts":"n"},["assajos"],f'{{minuts: (([{A}[] | {rg(".data",*W)} | .minuts] | add) // 0)}}')
ex("Quants minuts vam assajar la setmana passada?",{"minuts":"n"},["assajos"],f'{{minuts: (([{A}[] | {rg(".data",*LW)} | .minuts] | add) // 0)}}')
ex("Quants assajos hi ha la setmana que ve?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | {rg(".data",*NW)}] | length)}}')
ex("Quants assajos vam fer el mes passat?",{"total":"i"},["assajos"],f'{{total: ([{A}[] | {rg(".data",*LM)}] | length)}}')
ex("Hi ha assaig avui?",{"hi_ha":"b"},["assajos"],f'{{hi_ha: any({A}[]; .data == "{D}")}}')
ex("Quants assajos falten confirmar i quants minuts són?",{"total":"i","minuts":"n"},["assajos"],f'{{total: ([{A}[] | select(.confirmat | not)] | length), minuts: (([{A}[] | select(.confirmat | not) | .minuts] | add) // 0)}}')
ex("Quin és l'assaig general més llunyà i quanta gent hi convoquem?",{"data":"d","convocats":"i"},["assajos"],f'[{A}[] | select({lc(".escena","general")})] | max_by(.data) | {{data: .data, convocats: .convocats}}')
ex("Quants minuts d'assaig tenim aquesta setmana i quantes entrades hem venut?",{"minuts":"n","entrades":"n"},["assajos","vendes"],f'{{minuts: (([.assajos[] | {rg(".data",*W)} | .minuts] | add) // 0), entrades: (([.vendes[] | {rg(".data",*W)} | .entrades] | add) // 0)}}')
no("On es fa l'assaig de demà?"); no("Quant cobra el director?")

# ---- peces
P=".peces"
ex("Qui té els barrets?",{"qui":"s"},["peces"],f'first({P}[] | select({lc(".peca","barrets")})) | {{qui: .qui_ho_te}}')
ex("Quants diners de fiança vam deixar per les botes?",{"fianca":"n"},["peces"],f'first({P}[] | select({lc(".peca","botes")})) | {{fianca: .fianca}}')
ex("La Laia ja ha tornat el vestit?",{"tornat":"b"},["peces"],f'first({P}[] | select({lc(".qui_ho_te","laia")} and {lc(".peca","vestit")})) | {{tornat: .retornat}}')
ex("Per quin dia hem de tornar les espases?",{"data":"d"},["peces"],f'first({P}[] | select({lc(".peca","espases")})) | {{data: .data_limit}}')
ex("Quantes coses tenim apuntades?",{"total":"i"},["peces"],f'{{total: ({P} | length)}}')
ex("Quantes coses encara no han tornat?",{"total":"i"},["peces"],f'{{total: ([{P}[] | select(.retornat | not)] | length)}}')
ex("Quantes coses té la Laia?",{"total":"i"},["peces"],f'{{total: ([{P}[] | select({lc(".qui_ho_te","laia")})] | length)}}')
ex("Quantes coses ja han tornat?",{"total":"i"},["peces"],f'{{total: ([{P}[] | select(.retornat)] | length)}}')
ex("Quantes unitats té en total la Laia?",{"unitats":"n"},["peces"],f'{{unitats: (([{P}[] | select({lc(".qui_ho_te","laia")}) | .unitats] | add) // 0)}}')
ex("Quants diners de fiança hi ha encara en joc?",{"euros":"n"},["peces"],f'{{euros: (([{P}[] | select(.retornat | not) | .fianca] | add) // 0)}}')
ex("Quantes unitats ens falta recuperar?",{"unitats":"n"},["peces"],f'{{unitats: (([{P}[] | select(.retornat | not) | .unitats] | add) // 0)}}')
ex("Quina fiança de mitjana tenen les coses del Pau?",{"fianca":"n"},["peces"],f'{{fianca: ([{P}[] | select({lc(".qui_ho_te","pau")}) | .fianca] | add / length)}}')
ex("Qui té alguna cosa pendent de tornar?",{"noms":"a"},["peces"],f'{{noms: ([{P}[] | select(.retornat | not) | .qui_ho_te] | unique)}}')
ex("Quines coses no són de la Laia?",{"coses":"a"},["peces"],f'{{coses: [{P}[] | select({lc(".qui_ho_te","laia")} | not) | .peca]}}')
ex("Quines coses sense tornar tenen més de 30 euros de fiança?",{"coses":"a"},["peces"],f'{{coses: [{P}[] | select((.retornat | not) and .fianca > 30) | .peca]}}')
ex("Què té el Pau?",{"coses":"a"},["peces"],f'{{coses: [{P}[] | select({lc(".qui_ho_te","pau")}) | .peca]}}')
ex("Quina cosa té la fiança més alta i qui la té?",{"cosa":"s","qui":"s"},["peces"],f'{P} | max_by(.fianca) | {{cosa: .peca, qui: .qui_ho_te}}')
ex("Quina és la propera cosa que s'ha de tornar?",{"cosa":"s","data":"d"},["peces"],f'[{P}[] | select((.retornat | not) and .data_limit >= "{D}")] | min_by(.data_limit) | {{cosa: .peca, data: .data_limit}}')
ex("Quina cosa té la fiança més baixa?",{"cosa":"s","fianca":"n"},["peces"],f'{P} | min_by(.fianca) | {{cosa: .peca, fianca: .fianca}}')
ex("Quantes coses s'han de tornar aquesta setmana?",{"total":"i"},["peces"],f'{{total: ([{P}[] | select((.retornat | not) and .data_limit >= "{W[0]}" and .data_limit <= "{W[1]}")] | length)}}')
ex("Quanta fiança recuperarem aquest mes del que falta tornar?",{"euros":"n"},["peces"],f'{{euros: (([{P}[] | select((.retornat | not) and .data_limit >= "{M[0]}" and .data_limit <= "{M[1]}") | .fianca] | add) // 0)}}')
ex("Hi ha res per tornar avui?",{"hi_ha":"b"},["peces"],f'{{hi_ha: any({P}[]; (.retornat | not) and .data_limit == "{D}")}}')
ex("Quantes coses tenien data de devolució el mes passat?",{"total":"i"},["peces"],f'{{total: ([{P}[] | {rg(".data_limit",*LM)}] | length)}}')
ex("Què s'ha de tornar la setmana que ve?",{"coses":"a"},["peces"],f'{{coses: [{P}[] | select((.retornat | not) and .data_limit >= "{NW[0]}" and .data_limit <= "{NW[1]}") | .peca]}}')
ex("Quantes unitats havien de tornar la setmana passada?",{"unitats":"n"},["peces"],f'{{unitats: (([{P}[] | {rg(".data_limit",*LW)} | .unitats] | add) // 0)}}')
ex("Quantes coses té el Pau i quanta fiança hi ha?",{"total":"i","fianca":"n"},["peces"],f'{{total: ([{P}[] | select({lc(".qui_ho_te","pau")})] | length), fianca: (([{P}[] | select({lc(".qui_ho_te","pau")}) | .fianca] | add) // 0)}}')
ex("Quantes coses falten tornar i de quanta fiança?",{"total":"i","fianca":"n"},["peces"],f'{{total: ([{P}[] | select(.retornat | not)] | length), fianca: (([{P}[] | select(.retornat | not) | .fianca] | add) // 0)}}')
ex("Quanta fiança falta recuperar i quants diners hem gastat en despeses?",{"fianca":"n","despeses":"n"},["peces","despeses"],f'{{fianca: (([.peces[] | select(.retornat | not) | .fianca] | add) // 0), despeses: (([.despeses[] | .euros] | add) // 0)}}')
no("De quin color és la capa de vellut?"); no("Qui va fer les espases?")

# ---- vendes
V=".vendes"
ex("Quantes entrades va agafar l'Ona el dia 19?",{"entrades":"i"},["vendes"],f'first({V}[] | select({lc(".comprador","ona")} and .data == "2027-03-19")) | {{entrades: .entrades}}')
ex("Ha pagat ja en Quim de la compra del 12 de març?",{"ha_pagat":"b"},["vendes"],f'first({V}[] | select({lc(".comprador","quim")} and .data == "2027-03-12")) | {{ha_pagat: .pagat}}')
ex("Qui ha comprat avui?",{"qui":"s"},["vendes"],f'first({V}[] | select(.data == "{D}")) | {{qui: .comprador}}')
ex("Quantes compres hi ha?",{"total":"i"},["vendes"],f'{{total: ({V} | length)}}')
ex("Quantes compres estan sense pagar?",{"total":"i"},["vendes"],f'{{total: ([{V}[] | select(.pagat | not)] | length)}}')
ex("Quantes compres són de dissabte?",{"total":"i"},["vendes"],f'{{total: ([{V}[] | select({lc(".torn","dissabte")})] | length)}}')
ex("Quantes vegades ha comprat la Mercè?",{"total":"i"},["vendes"],f'{{total: ([{V}[] | select({lc(".comprador","mercè")})] | length)}}')
ex("Quants diners hem de cobrar encara?",{"euros":"n"},["vendes"],f'{{euros: (([{V}[] | select(.pagat | not) | .euros] | add) // 0)}}')
ex("Quantes entrades tenim venudes per a dissabte?",{"entrades":"n"},["vendes"],f'{{entrades: (([{V}[] | select({lc(".torn","dissabte")}) | .entrades] | add) // 0)}}')
ex("Quants diners han entrat de veritat?",{"euros":"n"},["vendes"],f'{{euros: (([{V}[] | select(.pagat) | .euros] | add) // 0)}}')
ex("Quantes entrades hi ha de mitjana per compra?",{"entrades":"n"},["vendes"],f'{{entrades: ([{V}[] | .entrades] | add / length)}}')
ex("Quantes entrades ha agafat la Mercè en total?",{"entrades":"n"},["vendes"],f'{{entrades: (([{V}[] | select({lc(".comprador","mercè")}) | .entrades] | add) // 0)}}')
ex("Qui no ha pagat encara?",{"noms":"a"},["vendes"],f'{{noms: ([{V}[] | select(.pagat | not) | .comprador] | unique)}}')
ex("Qui ha comprat per a divendres?",{"noms":"a"},["vendes"],f'{{noms: ([{V}[] | select({lc(".torn","divendres")}) | .comprador] | unique)}}')
ex("Qui ha agafat més de quatre entrades d'una tacada?",{"noms":"a"},["vendes"],f'{{noms: ([{V}[] | select(.entrades > 4) | .comprador] | unique)}}')
ex("Qui ha pagat per anar diumenge?",{"noms":"a"},["vendes"],f'{{noms: ([{V}[] | select(.pagat and {lc(".torn","diumenge")}) | .comprador] | unique)}}')
ex("Quina ha estat la compra més gran i de qui?",{"qui":"s","entrades":"i"},["vendes"],f'{V} | max_by(.entrades) | {{qui: .comprador, entrades: .entrades}}')
ex("Quan va comprar per última vegada l'Anna?",{"data":"d"},["vendes"],f'[{V}[] | select({lc(".comprador","anna")})] | max_by(.data) | {{data: .data}}')
ex("Qui deu diners des de fa més temps?",{"qui":"s","data":"d"},["vendes"],f'[{V}[] | select(.pagat | not)] | min_by(.data) | {{qui: .comprador, data: .data}}')
ex("Quantes entrades hem venut aquesta setmana?",{"entrades":"n"},["vendes"],f'{{entrades: (([{V}[] | {rg(".data",*W)} | .entrades] | add) // 0)}}')
ex("Quants euros de vendes vam fer la setmana passada?",{"euros":"n"},["vendes"],f'{{euros: (([{V}[] | {rg(".data",*LW)} | .euros] | add) // 0)}}')
ex("Quantes compres hem tingut els últims 7 dies?",{"total":"i"},["vendes"],f'{{total: ([{V}[] | {rg(".data",*L7)}] | length)}}')
ex("Quantes entrades es van vendre el mes passat?",{"entrades":"n"},["vendes"],f'{{entrades: (([{V}[] | {rg(".data",*LM)} | .entrades] | add) // 0)}}')
ex("Quants euros de vendes portem aquest mes?",{"euros":"n"},["vendes"],f'{{euros: (([{V}[] | {rg(".data",*M)} | .euros] | add) // 0)}}')
ex("Quantes entrades es van comprar ahir?",{"entrades":"n"},["vendes"],f'{{entrades: (([{V}[] | select(.data == "2027-03-22") | .entrades] | add) // 0)}}')
ex("Quantes compres falten pagar i de quants euros?",{"total":"i","euros":"n"},["vendes"],f'{{total: ([{V}[] | select(.pagat | not)] | length), euros: (([{V}[] | select(.pagat | not) | .euros] | add) // 0)}}')
ex("Quina va ser la primera compra i de quantes entrades?",{"data":"d","entrades":"i"},["vendes"],f'{V} | min_by(.data) | {{data: .data, entrades: .entrades}}')
ex("Quants diners hem tret de les entrades pagades i quant hem gastat en despeses?",{"ingressos":"n","despeses":"n"},["vendes","despeses"],f'{{ingressos: (([.vendes[] | select(.pagat) | .euros] | add) // 0), despeses: (([.despeses[] | .euros] | add) // 0)}}')
no("Quantes entrades queden lliures?"); no("Quant val una entrada de nen?")

# ---- disponibilitat
Q=".disponibilitat"
ex("Quin paper fa la Laia?",{"paper":"s"},["disponibilitat"],f'first({Q}[] | select({lc(".nom","laia")})) | {{paper: .paper}}')
ex("Quantes hores a la setmana pot dedicar-hi l'Èric?",{"hores":"n"},["disponibilitat"],f'first({Q}[] | select({lc(".nom","ric")})) | {{hores: .hores}}')
ex("Quins dies pot venir en Joan?",{"dies":"a"},["disponibilitat"],f'first({Q}[] | select({lc(".nom","joan")})) | {{dies: .dies}}')
ex("Qui fa de Banquo?",{"nom":"s"},["disponibilitat"],f'first({Q}[] | select({lc(".paper","banquo")})) | {{nom: .nom}}')
ex("Quantes bruixes tenim?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | select({lc(".paper","bruixa")})] | length)}}')
ex("Quanta gent no ha faltat mai a cap assaig?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | select(.faltes == 0)] | length)}}')
ex("Quants actors poden venir dissabte?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | select(any(.dies[]; ascii_downcase == "dissabte"))] | length)}}')
ex("Quanta gent no pot els dilluns?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | select(any(.dies[]; ascii_downcase == "dilluns") | not)] | length)}}')
ex("Quantes hores setmanals ens donen entre tots?",{"hores":"n"},["disponibilitat"],f'{{hores: (([{Q}[] | .hores] | add) // 0)}}')
ex("Quantes vegades han faltat entre tots?",{"faltes":"n"},["disponibilitat"],f'{{faltes: (([{Q}[] | .faltes] | add) // 0)}}')
ex("Quantes hores hi dediquen les bruixes?",{"hores":"n"},["disponibilitat"],f'{{hores: (([{Q}[] | select({lc(".paper","bruixa")}) | .hores] | add) // 0)}}')
ex("Quantes hores fa de mitjana cadascú?",{"hores":"n"},["disponibilitat"],f'{{hores: ([{Q}[] | .hores] | add / length)}}')
ex("Qui pot els dimarts?",{"noms":"a"},["disponibilitat"],f'{{noms: [{Q}[] | select(any(.dies[]; ascii_downcase == "dimarts")) | .nom]}}')
ex("Qui no ha faltat mai?",{"noms":"a"},["disponibilitat"],f'{{noms: [{Q}[] | select(.faltes == 0) | .nom]}}')
ex("Quins papers fan els que tenen més de vuit hores?",{"papers":"a"},["disponibilitat"],f'{{papers: [{Q}[] | select(.hores > 8) | .paper]}}')
ex("Qui no ha contestat encara aquesta setmana?",{"noms":"a"},["disponibilitat"],f'{{noms: [{Q}[] | select(.resposta < "{W[0]}") | .nom]}}')
ex("Qui és el que més ha faltat i quantes vegades?",{"nom":"s","faltes":"i"},["disponibilitat"],f'{Q} | max_by(.faltes) | {{nom: .nom, faltes: .faltes}}')
ex("Qui fa més que no ens diu res?",{"nom":"s","data":"d"},["disponibilitat"],f'{Q} | min_by(.resposta) | {{nom: .nom, data: .resposta}}')
ex("Qui té menys hores disponibles?",{"nom":"s","hores":"n"},["disponibilitat"],f'{Q} | min_by(.hores) | {{nom: .nom, hores: .hores}}')
ex("Qui ha contestat més recentment?",{"nom":"s"},["disponibilitat"],f'{Q} | max_by(.resposta) | {{nom: .nom}}')
ex("Quanta gent ha contestat aquesta setmana?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | {rg(".resposta",*W)}] | length)}}')
ex("Quanta gent va contestar la setmana passada?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | {rg(".resposta",*LW)}] | length)}}')
ex("Quanta gent va contestar el mes passat?",{"total":"i"},["disponibilitat"],f'{{total: ([{Q}[] | {rg(".resposta",*LM)}] | length)}}')
ex("Qui ha contestat avui?",{"nom":"s"},["disponibilitat"],f'first({Q}[] | select(.resposta == "{D}")) | {{nom: .nom}}')
ex("Quantes faltes porten els que han contestat aquests últims 7 dies?",{"faltes":"n"},["disponibilitat"],f'{{faltes: (([{Q}[] | {rg(".resposta",*L7)} | .faltes] | add) // 0)}}')
ex("Qui té més hores lliures i quin paper fa?",{"nom":"s","paper":"s"},["disponibilitat"],f'{Q} | max_by(.hores) | {{nom: .nom, paper: .paper}}')
ex("Quantes persones hi ha i quantes hores tenim en total?",{"total":"i","hores":"n"},["disponibilitat"],f'{{total: ({Q} | length), hores: (([{Q}[] | .hores] | add) // 0)}}')
ex("Quanta gent pot diumenge i quin lloc tenim reservat el 10 d'abril?",{"actors":"i","lloc":"s"},["disponibilitat","reserves"],f'{{actors: ([.disponibilitat[] | select(any(.dies[]; ascii_downcase == "diumenge"))] | length), lloc: (first(.reserves[] | select(.data == "2027-04-10")) | .lloc)}}')
no("Quin telèfon té la Carla?"); no("Qui sap cantar?")

# ---- despeses
X=".despeses"
ex("Qui va pagar la fusta?",{"qui":"s"},["despeses"],f'first({X}[] | select({lc(".concepte","fusta")})) | {{qui: .qui_ho_ha_pagat}}')
ex("Quant va costar el maquillatge?",{"euros":"n"},["despeses"],f'first({X}[] | select({lc(".concepte","maquillatge")})) | {{euros: .euros}}')
ex("Ja han tornat els diners a la Laia de la tela de les cortines?",{"tornats":"b"},["despeses"],f'first({X}[] | select({lc(".concepte","cortines")})) | {{tornats: .reemborsada}}')
ex("Quin dia vam llogar el projector?",{"data":"d"},["despeses"],f'first({X}[] | select({lc(".concepte","projector")})) | {{data: .data}}')
ex("Quantes despeses hi ha apuntades?",{"total":"i"},["despeses"],f'{{total: ({X} | length)}}')
ex("Quantes encara no s'han reemborsat?",{"total":"i"},["despeses"],f'{{total: ([{X}[] | select(.reemborsada | not)] | length)}}')
ex("Quantes n'ha pagat la Laia?",{"total":"i"},["despeses"],f'{{total: ([{X}[] | select({lc(".qui_ho_ha_pagat","laia")})] | length)}}')
ex("Quantes despeses són de tela?",{"total":"i"},["despeses"],f'{{total: ([{X}[] | select({lc(".concepte","tela")})] | length)}}')
ex("Quants diners devem encara a la gent?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | select(.reemborsada | not) | .euros] | add) // 0)}}')
ex("Quant ha posat la Laia de la seva butxaca?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | select({lc(".qui_ho_ha_pagat","laia")}) | .euros] | add) // 0)}}')
ex("Quant hem gastat en decorat?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | select({lc(".concepte","decorat")}) | .euros] | add) // 0)}}')
ex("Quant costa de mitjana una despesa?",{"euros":"n"},["despeses"],f'{{euros: ([{X}[] | .euros] | add / length)}}')
ex("Quants cartells i programes hem imprès?",{"unitats":"n"},["despeses"],f'{{unitats: (([{X}[] | select({lc(".concepte","impressió")}) | .unitats] | add) // 0)}}')
ex("A qui li devem diners?",{"noms":"a"},["despeses"],f'{{noms: ([{X}[] | select(.reemborsada | not) | .qui_ho_ha_pagat] | unique)}}')
ex("Què ha costat més de 50 euros?",{"coses":"a"},["despeses"],f'{{coses: [{X}[] | select(.euros > 50) | .concepte]}}')
ex("Què no s'ha reemborsat encara?",{"coses":"a"},["despeses"],f'{{coses: [{X}[] | select(.reemborsada | not) | .concepte]}}')
ex("Què ha comprat l'Anna?",{"coses":"a"},["despeses"],f'{{coses: [{X}[] | select({lc(".qui_ho_ha_pagat","anna")}) | .concepte]}}')
ex("Quina és la despesa més barata?",{"concepte":"s","euros":"n"},["despeses"],f'{X} | min_by(.euros) | {{concepte: .concepte, euros: .euros}}')
ex("Quina va ser l'última compra que hem fet?",{"concepte":"s","data":"d"},["despeses"],f'[{X}[] | select(.data <= "{D}")] | max_by(.data) | {{concepte: .concepte, data: .data}}')
ex("Quina és la despesa més antiga que encara no s'ha tornat?",{"concepte":"s","data":"d"},["despeses"],f'[{X}[] | select(.reemborsada | not)] | min_by(.data) | {{concepte: .concepte, data: .data}}')
ex("Quant hem gastat aquesta setmana?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | {rg(".data",*W)} | .euros] | add) // 0)}}')
ex("Quant vam gastar la setmana passada?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | {rg(".data",*LW)} | .euros] | add) // 0)}}')
ex("Quant hem gastat aquest mes?",{"euros":"n"},["despeses"],f'{{euros: (([{X}[] | {rg(".data",*M)} | .euros] | add) // 0)}}')
ex("Quantes despeses vam fer el mes passat?",{"total":"i"},["despeses"],f'{{total: ([{X}[] | {rg(".data",*LM)}] | length)}}')
ex("Què vam comprar ahir?",{"concepte":"s"},["despeses"],f'first({X}[] | select(.data == "2027-03-22")) | {{concepte: .concepte}}')
ex("Quina és la despesa més gran i quant va costar?",{"concepte":"s","euros":"n"},["despeses"],f'{X} | max_by(.euros) | {{concepte: .concepte, euros: .euros}}')
ex("Quantes despeses falten reemborsar i de quants euros?",{"total":"i","euros":"n"},["despeses"],f'{{total: ([{X}[] | select(.reemborsada | not)] | length), euros: (([{X}[] | select(.reemborsada | not) | .euros] | add) // 0)}}')
ex("Quants diners hem gastat aquest mes i quants n'hem venut en entrades?",{"despeses":"n","vendes":"n"},["despeses","vendes"],f'{{despeses: (([.despeses[] | {rg(".data",*M)} | .euros] | add) // 0), vendes: (([.vendes[] | {rg(".data",*M)} | .euros] | add) // 0)}}')
no("Qui ha de pagar el lloguer del mes que ve?"); no("Quin IVA hem pagat?")

# ---- reserves
S=".reserves"
ex("Quin dia tenim el pavelló de Berga?",{"data":"d"},["reserves"],f'first({S}[] | select({lc(".lloc","berga")})) | {{data: .data}}')
ex("Quant costa la sala del 17 d'abril?",{"preu":"n"},["reserves"],f'first({S}[] | select(.data == "2027-04-17")) | {{preu: .preu}}')
ex("Qui s'encarrega de la reserva del 27 de març?",{"qui":"s"},["reserves"],f'first({S}[] | select(.data == "2027-03-27")) | {{qui: .contacte}}')
ex("Està confirmat el teatre del dia 27?",{"confirmat":"b"},["reserves"],f'first({S}[] | select(.data == "2027-03-27")) | {{confirmat: .confirmada}}')
ex("Quantes reserves tenim?",{"total":"i"},["reserves"],f'{{total: ({S} | length)}}')
ex("Quantes reserves no estan confirmades?",{"total":"i"},["reserves"],f'{{total: ([{S}[] | select(.confirmada | not)] | length)}}')
ex("Quantes vegades hem agafat el Casal de Cultura?",{"total":"i"},["reserves"],f'{{total: ([{S}[] | select({lc(".lloc","casal")})] | length)}}')
ex("Quantes reserves porta l'Enric?",{"total":"i"},["reserves"],f'{{total: ([{S}[] | select({lc(".contacte","enric")})] | length)}}')
ex("Quants diners ens costaran les reserves sense confirmar?",{"euros":"n"},["reserves"],f'{{euros: (([{S}[] | select(.confirmada | not) | .preu] | add) // 0)}}')
ex("Quantes hores de sala tenim ja confirmades?",{"hores":"n"},["reserves"],f'{{hores: (([{S}[] | select(.confirmada) | .hores] | add) // 0)}}')
ex("Quants diners hem de pagar de les reserves de l'Enric?",{"euros":"n"},["reserves"],f'{{euros: (([{S}[] | select({lc(".contacte","enric")}) | .preu] | add) // 0)}}')
ex("Quant costa de mitjana una reserva?",{"euros":"n"},["reserves"],f'{{euros: ([{S}[] | .preu] | add / length)}}')
ex("Quantes hores tenim al teatre de Solsona?",{"hores":"n"},["reserves"],f'{{hores: (([{S}[] | select({lc(".lloc","solsona")}) | .hores] | add) // 0)}}')
ex("Quines sales no tenim confirmades?",{"sales":"a"},["reserves"],f'{{sales: ([{S}[] | select(.confirmada | not) | .lloc] | unique)}}')
ex("Qui porta reserves que no siguin de la Rosa?",{"noms":"a"},["reserves"],f'{{noms: ([{S}[] | select({lc(".contacte","rosa")} | not) | .contacte] | unique)}}')
ex("Quins dies passem més de cinc hores a la sala?",{"dates":"a"},["reserves"],f'{{dates: [{S}[] | select(.hores > 5) | .data]}}')
ex("Quines sales de més de 300 euros no estan confirmades?",{"sales":"a"},["reserves"],f'{{sales: [{S}[] | select((.confirmada | not) and .preu > 300) | .lloc]}}')
ex("Quina és la reserva més cara i quant val?",{"lloc":"s","preu":"n"},["reserves"],f'{S} | max_by(.preu) | {{lloc: .lloc, preu: .preu}}')
ex("Quina és la reserva més barata?",{"lloc":"s","preu":"n"},["reserves"],f'{S} | min_by(.preu) | {{lloc: .lloc, preu: .preu}}')
ex("Quina és la propera reserva sense confirmar?",{"lloc":"s","data":"d"},["reserves"],f'[{S}[] | select((.confirmada | not) and .data >= "{D}")] | min_by(.data) | {{lloc: .lloc, data: .data}}')
ex("Quines sales tenim aquest mes?",{"sales":"a"},["reserves"],f'{{sales: ([{S}[] | {rg(".data",*M)} | .lloc] | unique)}}')
ex("Quantes reserves hi ha aquesta setmana?",{"total":"i"},["reserves"],f'{{total: ([{S}[] | {rg(".data",*W)}] | length)}}')
ex("Quant ens costen les reserves d'aquesta setmana?",{"euros":"n"},["reserves"],f'{{euros: (([{S}[] | {rg(".data",*W)} | .preu] | add) // 0)}}')
ex("Quantes hores tenim reservades la setmana que ve?",{"hores":"n"},["reserves"],f'{{hores: (([{S}[] | {rg(".data",*NW)} | .hores] | add) // 0)}}')
ex("Quant vam pagar de sala el mes passat?",{"euros":"n"},["reserves"],f'{{euros: (([{S}[] | {rg(".data",*LM)} | .preu] | add) // 0)}}')
ex("Quantes reserves no estan confirmades i quant costen?",{"total":"i","euros":"n"},["reserves"],f'{{total: ([{S}[] | select(.confirmada | not)] | length), euros: (([{S}[] | select(.confirmada | not) | .preu] | add) // 0)}}')
ex("Qui porta la reserva més cara i quin dia és?",{"qui":"s","data":"d"},["reserves"],f'{S} | max_by(.preu) | {{qui: .contacte, data: .data}}')
ex("Quantes entrades hem venut en total i quantes hores de sala tenim reservades?",{"entrades":"n","hores":"n"},["vendes","reserves"],f'{{entrades: (([.vendes[] | .entrades] | add) // 0), hores: (([.reserves[] | .hores] | add) // 0)}}')
no("Quants seients té l'Auditori de Manresa?"); no("Hi ha pàrquing a la sala de Berga?")

out = {"date": D, "tools": [{"name": v[0], "queries": [{"name": k, "description": v[1], "records": v[2]}]} for k,v in data.items()], "examples": EX}
base = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t52"
kept=[]; dropped=0
for e in EX:
    if e["filter"] is None: kept.append(e); continue
    inp = {q: data[q][2] for q in e["queries"]}
    r = subprocess.run(["jq","-c",e["filter"]], input=json.dumps(inp), capture_output=True, text=True)
    ok = r.returncode==0
    if ok:
        try:
            o = json.loads(r.stdout)
            ok = isinstance(o,dict) and list(o)==list(e["schema"]["properties"]) and all(v is not None for v in o.values())
        except Exception: ok=False
    print(("OK  " if ok else "BAD ")+e["question"]+"  ->  "+(r.stdout.strip() or r.stderr.strip()))
    if ok: kept.append(e)
    else: dropped+=1
out["examples"]=kept
json.dump(out, open(base+".json","w"), ensure_ascii=False, indent=1)
print("done", len(kept), "dropped", dropped)
