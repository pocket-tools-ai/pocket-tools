const fs = require('fs');
const DATE = '2026-09-22';
const tools = [];
const examples = [];

const T = { s: {type:'string'}, n: {type:'number'}, i: {type:'integer'}, b: {type:'boolean'}, a: {type:'array', items:{type:'string'}}, d: {type:'string', description:'AAAA-MM-DD'} };
function ex(q, props, queries, filter) {
  if (filter === null) { examples.push({question:q, schema:{type:'object',properties:{[Object.keys(props)[0]]:T[Object.values(props)[0]]},required:[Object.keys(props)[0]]}, queries:[], filter:null}); return; }
  const properties = {}; for (const [k,v] of Object.entries(props)) properties[k] = T[v];
  examples.push({question:q, schema:{type:'object',properties,required:Object.keys(props)}, queries, filter});
}
function tool(name, qname, description, records) {
  tools.push({name, queries:[{name:qname, description, records}]});
}

// ---------- 1 segells
tool('Col·lecció de segells','segells','Torna els segells de la col·lecció, amb el nom, el país, l\'any d\'emissió, el valor en euros, la data en què arriba o va arribar a casa i si està duplicat.',[
 {nom:'Isabel II 12 cuartos',pais:'Espanya',any:1856,euros:45,arribada:'2026-08-20',duplicat:false},
 {nom:'Penny Black',pais:'Regne Unit',any:1840,euros:120,arribada:'2026-09-05',duplicat:false},
 {nom:'Alfons XIII Cadete',pais:'Espanya',any:1922,euros:18,arribada:'2026-09-14',duplicat:true},
 {nom:'República Catalana 5 cts',pais:'Catalunya',any:1936,euros:30,arribada:'2026-09-21',duplicat:false},
 {nom:'Marianne 20 cèntims',pais:'França',any:1945,euros:6,arribada:'2026-09-22',duplicat:true},
 {nom:'Pau Casals',pais:'Andorra',any:1976,euros:9,arribada:'2026-09-25',duplicat:false},
 {nom:'Mercuri',pais:'Alemanya',any:1950,euros:22,arribada:'2026-09-29',duplicat:false},
 {nom:'Jocs Olímpics Barcelona',pais:'Espanya',any:1992,euros:12,arribada:'2026-10-03',duplicat:true},
 {nom:'Zeppelin',pais:'Alemanya',any:1933,euros:75,arribada:'2026-08-30',duplicat:false},
 {nom:'Gaudí centenari',pais:'Espanya',any:2002,euros:4,arribada:'2026-09-10',duplicat:true},
]);
const S = ['segells'];
ex('De quin país és el Penny Black?',{pais:'s'},S,'first(.segells[] | select((.nom | ascii_downcase) == "penny black")) | {pais: .pais}');
ex('Quant val el Zeppelin?',{euros:'n'},S,'first(.segells[] | select((.nom | ascii_downcase) == "zeppelin")) | {euros: .euros}');
ex('El de Pau Casals, de quin any és?',{any:'i'},S,'first(.segells[] | select(.nom | ascii_downcase | contains("pau casals"))) | {any: .any}');
ex('El Mercuri, quan arriba?',{data:'d'},S,'first(.segells[] | select((.nom | ascii_downcase) == "mercuri")) | {data: .arribada}');
ex('El Marianne el tinc repetit?',{repetit:'b'},S,'first(.segells[] | select(.nom | ascii_downcase | contains("marianne"))) | {repetit: .duplicat}');
ex('El de la república, d\'on és?',{pais:'s'},S,'first(.segells[] | select(.nom | ascii_downcase | contains("catalana"))) | {pais: .pais}');
ex('Quants segells tinc en total?',{total:'i'},S,'{total: (.segells | length)}');
ex('Quants en tinc de repetits?',{total:'i'},S,'{total: ([.segells[] | select(.duplicat)] | length)}');
ex('Quants no estan repetits?',{total:'i'},S,'{total: ([.segells[] | select(.duplicat | not)] | length)}');
ex('Quants diners val tota la col·lecció?',{total:'n'},S,'{total: (([.segells[] | .euros] | add) // 0)}');
ex('Quant val tot el que és d\'Espanya?',{total:'n'},S,'{total: (([.segells[] | select((.pais | ascii_downcase) == "espanya") | .euros] | add) // 0)}');
ex('Quants n\'hi ha d\'Espanya?',{total:'i'},S,'{total: ([.segells[] | select((.pais | ascii_downcase) == "espanya")] | length)}');
ex('I els alemanys, quant valen de mitjana?',{euros:'n'},S,'{euros: ([.segells[] | select((.pais | ascii_downcase) == "alemanya") | .euros] | add / length)}');
ex('Quins són anteriors a 1940?',{noms:'a'},S,'{noms: [.segells[] | select(.any < 1940) | .nom]}');
ex('Quins no estan repetits i passen dels 25 euros?',{noms:'a'},S,'{noms: [.segells[] | select((.duplicat | not) and .euros > 25) | .nom]}');
ex('De quins països en tinc?',{paisos:'a'},S,'{paisos: ([.segells[] | .pais] | unique)}');
ex('Digues els que no siguin d\'Espanya',{noms:'a'},S,'{noms: [.segells[] | select((.pais | ascii_downcase) != "espanya") | .nom]}');
ex('Quin és el que val més i de quin any és?',{nom:'s',any:'i'},S,'.segells | max_by(.euros) | {nom: .nom, any: .any}');
ex('Quin és el més recent i de quin país?',{nom:'s',pais:'s'},S,'.segells | max_by(.any) | {nom: .nom, pais: .pais}');
ex('El més barat, quin és i quant val?',{nom:'s',euros:'n'},S,'.segells | min_by(.euros) | {nom: .nom, euros: .euros}');
ex('Quin és l\'últim que ha arribat i quan?',{nom:'s',data:'d'},S,'[.segells[] | select(.arribada <= "2026-09-22")] | max_by(.arribada) | {nom: .nom, data: .arribada}');
ex('Quin és el que arriba més tard?',{nom:'s'},S,'.segells | max_by(.arribada) | {nom: .nom}');
ex('Quants segells arriben aquesta setmana?',{total:'i'},S,'{total: ([.segells[] | select(.arribada >= "2026-09-21" and .arribada <= "2026-09-27")] | length)}');
ex('Quant val tot el que arriba la setmana que ve?',{total:'n'},S,'{total: (([.segells[] | select(.arribada >= "2026-09-28" and .arribada <= "2026-10-04") | .euros] | add) // 0)}');
ex('Quants van arribar el mes passat?',{total:'i'},S,'{total: ([.segells[] | select(.arribada >= "2026-08-01" and .arribada <= "2026-08-31")] | length)}');
ex('Quins han arribat els últims 7 dies?',{noms:'a'},S,'{noms: [.segells[] | select(.arribada >= "2026-09-16" and .arribada <= "2026-09-22") | .nom]}');
ex('Quant valen els que arriben aquest mes?',{total:'n'},S,'{total: (([.segells[] | select(.arribada >= "2026-09-01" and .arribada <= "2026-09-30") | .euros] | add) // 0)}');
ex('Quants en tinc i quant plegat?',{total:'i',euros:'n'},S,'{total: (.segells | length), euros: (([.segells[] | .euros] | add) // 0)}');
ex('Quin és el més car i quin el més barat?',{car:'s',barat:'s'},S,'{car: (.segells | max_by(.euros) | .nom), barat: (.segells | min_by(.euros) | .nom)}');
ex('Quants segells tinc i quantes coses em falten per comprar?',{segells:'i',pendents:'i'},['segells','desitjos'],'{segells: (.segells | length), pendents: ([.desitjos[] | select(.comprat | not)] | length)}');
ex('Quin segell és el més bonic?',{nom:'s'},[],null);
ex('On vaig comprar el Penny Black?',{lloc:'s'},[],null);

// ---------- 2 intercanvis
tool('Intercanvis amb col·leccionistes','intercanvis','Torna els intercanvis amb altres col·leccionistes, amb la persona, la data, el que ofereixo, el que rebo, quants segells hi ha en joc i si ja han tornat la seva part.',[
 {amb:'Montserrat Vila',data:'2026-08-18',ofereixo:'Alfons XIII',rebo:'Marianne',unitats:3,tornat:true},
 {amb:'Jordi Puig',data:'2026-08-29',ofereixo:'Mercuri',rebo:'Zeppelin',unitats:2,tornat:true},
 {amb:'Núria Camps',data:'2026-09-08',ofereixo:'Pau Casals',rebo:'Penny Black',unitats:1,tornat:false},
 {amb:'Jordi Puig',data:'2026-09-15',ofereixo:'Gaudí',rebo:'Isabel II',unitats:4,tornat:true},
 {amb:'Àngels Roca',data:'2026-09-20',ofereixo:'Marianne',rebo:'Mercuri',unitats:5,tornat:false},
 {amb:'Montserrat Vila',data:'2026-09-22',ofereixo:'Zeppelin',rebo:'Cadete',unitats:2,tornat:false},
 {amb:'Pere Sala',data:'2026-09-24',ofereixo:'Jocs Olímpics',rebo:'Gaudí',unitats:6,tornat:false},
 {amb:'Núria Camps',data:'2026-09-30',ofereixo:'Penny Black',rebo:'Pau Casals',unitats:1,tornat:false},
 {amb:'Èlia Ferrer',data:'2026-10-05',ofereixo:'Mercuri',rebo:'Marianne',unitats:3,tornat:false},
]);
const I = ['intercanvis'];
ex('Què li vaig oferir a en Pere Sala?',{segell:'s'},I,'first(.intercanvis[] | select((.amb | ascii_downcase) == "pere sala")) | {segell: .ofereixo}');
ex('Què rebré de l\'Èlia?',{segell:'s'},I,'first(.intercanvis[] | select(.amb | ascii_downcase | contains("ferrer"))) | {segell: .rebo}');
ex('Quan quedo amb l\'Àngels?',{data:'d'},I,'first(.intercanvis[] | select(.amb | ascii_downcase | contains("roca"))) | {data: .data}');
ex('Quants segells hi ha en joc amb en Pere?',{quantitat:'i'},I,'first(.intercanvis[] | select((.amb | ascii_downcase) == "pere sala")) | {quantitat: .unitats}');
ex('L\'Àngels ja m\'ha tornat la seva part?',{tornat:'b'},I,'first(.intercanvis[] | select(.amb | ascii_downcase | contains("roca"))) | {tornat: .tornat}');
ex('Què em donarà l\'Àngels?',{segell:'s'},I,'first(.intercanvis[] | select(.amb | ascii_downcase | contains("roca"))) | {segell: .rebo}');
ex('Quants intercanvis tinc apuntats?',{total:'i'},I,'{total: (.intercanvis | length)}');
ex('Quants encara no han tornat?',{total:'i'},I,'{total: ([.intercanvis[] | select(.tornat | not)] | length)}');
ex('Quants ja han complert?',{total:'i'},I,'{total: ([.intercanvis[] | select(.tornat)] | length)}');
ex('Quants en tinc amb en Jordi?',{total:'i'},I,'{total: ([.intercanvis[] | select((.amb | ascii_downcase) == "jordi puig")] | length)}');
ex('Quants segells he mogut en total?',{total:'i'},I,'{total: (([.intercanvis[] | .unitats] | add) // 0)}');
ex('Quants segells em deuen encara?',{total:'i'},I,'{total: (([.intercanvis[] | select(.tornat | not) | .unitats] | add) // 0)}');
ex('Quants segells hem canviat amb la Montserrat?',{total:'i'},I,'{total: (([.intercanvis[] | select((.amb | ascii_downcase) == "montserrat vila") | .unitats] | add) // 0)}');
ex('Quants segells entren a cada intercanvi de mitjana?',{mitjana:'n'},I,'{mitjana: ([.intercanvis[] | .unitats] | add / length)}');
ex('Amb qui no han tornat res encara?',{noms:'a'},I,'{noms: ([.intercanvis[] | select(.tornat | not) | .amb] | unique)}');
ex('Què he donat a gent que ja ha complert?',{segells:'a'},I,'{segells: [.intercanvis[] | select(.tornat) | .ofereixo]}');
ex('Amb qui tinc intercanvis que no siguin la Núria?',{noms:'a'},I,'{noms: ([.intercanvis[] | select((.amb | ascii_downcase) != "núria camps") | .amb] | unique)}');
ex('Quin és el més gran i amb qui?',{amb:'s',quantitat:'i'},I,'.intercanvis | max_by(.unitats) | {amb: .amb, quantitat: .unitats}');
ex('Quin és el següent i amb qui?',{amb:'s',data:'d'},I,'[.intercanvis[] | select(.data >= "2026-09-22")] | min_by(.data) | {amb: .amb, data: .data}');
ex('Quin és el que queda més lluny i què hi rebo?',{amb:'s',segell:'s'},I,'.intercanvis | max_by(.data) | {amb: .amb, segell: .rebo}');
ex('Amb qui va ser el primer de tots?',{amb:'s'},I,'.intercanvis | min_by(.data) | {amb: .amb}');
ex('Quants intercanvis tinc aquesta setmana?',{total:'i'},I,'{total: ([.intercanvis[] | select(.data >= "2026-09-21" and .data <= "2026-09-27")] | length)}');
ex('Quants segells es mouen la setmana que ve?',{total:'i'},I,'{total: (([.intercanvis[] | select(.data >= "2026-09-28" and .data <= "2026-10-04") | .unitats] | add) // 0)}');
ex('Quants en vaig fer el mes passat?',{total:'i'},I,'{total: ([.intercanvis[] | select(.data >= "2026-08-01" and .data <= "2026-08-31")] | length)}');
ex('Amb qui he quedat els últims 7 dies?',{noms:'a'},I,'{noms: [.intercanvis[] | select(.data >= "2026-09-16" and .data <= "2026-09-22") | .amb]}');
ex('Quants segells canviem aquest mes?',{total:'i'},I,'{total: (([.intercanvis[] | select(.data >= "2026-09-01" and .data <= "2026-09-30") | .unitats] | add) // 0)}');
ex('Qui és el pròxim i què rebré?',{amb:'s',segell:'s'},I,'[.intercanvis[] | select(.data >= "2026-09-22")] | min_by(.data) | {amb: .amb, segell: .rebo}');
ex('Quants intercanvis hi ha i quants segells sumen?',{total:'i',segells:'i'},I,'{total: (.intercanvis | length), segells: (([.intercanvis[] | .unitats] | add) // 0)}');
ex('Quants intercanvis estan pendents i quants segells tinc repetits?',{pendents:'i',repetits:'i'},['intercanvis','segells'],'{pendents: ([.intercanvis[] | select(.tornat | not)] | length), repetits: ([.segells[] | select(.duplicat)] | length)}');
ex('On quedem amb en Pere?',{lloc:'s'},[],null);
ex('Quin dels col·leccionistes és més de fiar?',{nom:'s'},[],null);

// ---------- 3 desitjos
tool('Llista de desitjos','desitjos','Torna les coses que vull comprar, amb el nom de la peça, el preu en euros, la prioritat, la botiga, el termini per comprar-la i si ja l\'he comprada.',[
 {peca:'Penny Twopence Blue',preu:210,prioritat:'alta',botiga:'Filatèlia Sants',limit:'2026-09-30',comprat:false},
 {peca:'Àlbum Leuchtturm',preu:85,prioritat:'mitjana',botiga:'Papereria Gràcia',limit:'2026-09-10',comprat:true},
 {peca:'Pinces de punta fina',preu:9,prioritat:'baixa',botiga:'Amazon',limit:'2026-09-18',comprat:true},
 {peca:'Lupa amb llum',preu:35,prioritat:'mitjana',botiga:'Fira de Sant Antoni',limit:'2026-09-26',comprat:false},
 {peca:'Segell Dalí 1984',preu:28,prioritat:'alta',botiga:'Correus Girona',limit:'2026-09-22',comprat:false},
 {peca:'Catàleg Edifil 2026',preu:42,prioritat:'alta',botiga:'Filatèlia Sants',limit:'2026-10-12',comprat:false},
 {peca:'Fundes transparents',preu:14,prioritat:'baixa',botiga:'Papereria Gràcia',limit:'2026-08-25',comprat:true},
 {peca:'Targeta Barça 1999',preu:55,prioritat:'mitjana',botiga:'Fira de Sant Antoni',limit:'2026-10-01',comprat:false},
 {peca:'Dentat de mesura',preu:12,prioritat:'baixa',botiga:'Amazon',limit:'2026-09-29',comprat:false},
]);
const D = ['desitjos'];
ex('Quant val la lupa?',{preu:'n'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("lupa"))) | {preu: .preu}');
ex('On puc agafar el catàleg?',{botiga:'s'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("catàleg"))) | {botiga: .botiga}');
ex('Els del Dalí, quanta pressa corren?',{prioritat:'s'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("dalí"))) | {prioritat: .prioritat}');
ex('Fins quan tinc per les fundes?',{data:'d'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("fundes"))) | {data: .limit}');
ex('L\'àlbum ja el tinc?',{comprat:'b'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("leuchtturm"))) | {comprat: .comprat}');
ex('Quant em costarà el dentat?',{preu:'n'},D,'first(.desitjos[] | select(.peca | ascii_downcase | contains("dentat"))) | {preu: .preu}');
ex('Quantes coses hi ha a la llista?',{total:'i'},D,'{total: (.desitjos | length)}');
ex('Què em queda per fer, quantes coses?',{total:'i'},D,'{total: ([.desitjos[] | select(.comprat | not)] | length)}');
ex('Quants n\'hi ha d\'urgents?',{total:'i'},D,'{total: ([.desitjos[] | select((.prioritat | ascii_downcase) == "alta")] | length)}');
ex('Quantes ja les tinc?',{total:'i'},D,'{total: ([.desitjos[] | select(.comprat)] | length)}');
ex('Quants diners necessito per comprar tot el que falta?',{total:'n'},D,'{total: (([.desitjos[] | select(.comprat | not) | .preu] | add) // 0)}');
ex('Quant sumen els urgents?',{total:'n'},D,'{total: (([.desitjos[] | select((.prioritat | ascii_downcase) == "alta") | .preu] | add) // 0)}');
ex('Quant m\'he gastat ja?',{total:'n'},D,'{total: (([.desitjos[] | select(.comprat) | .preu] | add) // 0)}');
ex('Quant val tot el de Filatèlia Sants?',{total:'n'},D,'{total: (([.desitjos[] | select(.botiga | ascii_downcase | contains("sants")) | .preu] | add) // 0)}');
ex('Quin preu mitjà tenen les coses de la llista?',{preu:'n'},D,'{preu: ([.desitjos[] | .preu] | add / length)}');
ex('Què em falta?',{peces:'a'},D,'{peces: [.desitjos[] | select(.comprat | not) | .peca]}');
ex('Què hi ha d\'Amazon que no he agafat?',{peces:'a'},D,'{peces: [.desitjos[] | select((.botiga | ascii_downcase) == "amazon" and (.comprat | not)) | .peca]}');
ex('Què passa dels 30 euros i encara no tinc?',{peces:'a'},D,'{peces: [.desitjos[] | select(.preu > 30 and (.comprat | not)) | .peca]}');
ex('Quines botigues tinc apuntades?',{botigues:'a'},D,'{botigues: ([.desitjos[] | .botiga] | unique)}');
ex('Quina és la peça pendent més cara i quant val?',{peca:'s',preu:'n'},D,'[.desitjos[] | select(.comprat | not)] | max_by(.preu) | {peca: .peca, preu: .preu}');
ex('La més barata de totes, quina és i on la trobo?',{peca:'s',botiga:'s'},D,'.desitjos | min_by(.preu) | {peca: .peca, botiga: .botiga}');
ex('Quin és el proper termini que no he complert?',{peca:'s',data:'d'},D,'[.desitjos[] | select((.comprat | not) and .limit >= "2026-09-22")] | min_by(.limit) | {peca: .peca, data: .limit}');
ex('Quin termini és el que queda més lluny?',{peca:'s'},D,'.desitjos | max_by(.limit) | {peca: .peca}');
ex('Quantes coses caduquen aquesta setmana?',{total:'i'},D,'{total: ([.desitjos[] | select(.limit >= "2026-09-21" and .limit <= "2026-09-27")] | length)}');
ex('Quant s\'ha de pagar la setmana que ve?',{total:'n'},D,'{total: (([.desitjos[] | select((.comprat | not) and .limit >= "2026-09-28" and .limit <= "2026-10-04") | .preu] | add) // 0)}');
ex('Quantes vencien el mes passat?',{total:'i'},D,'{total: ([.desitjos[] | select(.limit >= "2026-08-01" and .limit <= "2026-08-31")] | length)}');
ex('Què s\'acaba avui?',{peces:'a'},D,'{peces: [.desitjos[] | select(.limit == "2026-09-22") | .peca]}');
ex('Quant em queda per comprar d\'aquest mes?',{total:'n'},D,'{total: (([.desitjos[] | select((.comprat | not) and .limit >= "2026-09-01" and .limit <= "2026-09-30") | .preu] | add) // 0)}');
ex('Quant em falta i quantes peces són?',{euros:'n',total:'i'},D,'{euros: (([.desitjos[] | select(.comprat | not) | .preu] | add) // 0), total: ([.desitjos[] | select(.comprat | not)] | length)}');
ex('Quina és la més cara i quina la més barata?',{cara:'s',barata:'s'},D,'{cara: (.desitjos | max_by(.preu) | .peca), barata: (.desitjos | min_by(.preu) | .peca)}');
ex('Quants euros val la col·lecció i quants en necessito per la llista?',{coleccio:'n',llista:'n'},['segells','desitjos'],'{coleccio: (([.segells[] | .euros] | add) // 0), llista: (([.desitjos[] | select(.comprat | not) | .preu] | add) // 0)}');
ex('Quant val el transport de la comanda?',{euros:'n'},[],null);

// ---------- 4 fires
tool('Fires i trobades','fires','Torna les fires i trobades de col·leccionisme, amb el nom, la ciutat, la data, el preu de l\'entrada en euros, les hores que hi dediquem i qui hi va.',[
 {nom:'Fira Filatèlica de Sants',ciutat:'Barcelona',data:'2026-08-16',entrada:3,hores:4,amb:['Jordi Puig']},
 {nom:'Mercat de Sant Antoni',ciutat:'Barcelona',data:'2026-08-30',entrada:0,hores:3,amb:['Montserrat Vila','Pere Sala']},
 {nom:'Fira de Girona',ciutat:'Girona',data:'2026-09-06',entrada:5,hores:6,amb:['Núria Camps']},
 {nom:'Trobada de Vic',ciutat:'Vic',data:'2026-09-13',entrada:4,hores:5,amb:['Jordi Puig','Àngels Roca']},
 {nom:'Expo Segells Tarragona',ciutat:'Tarragona',data:'2026-09-20',entrada:6,hores:4,amb:['Pere Sala']},
 {nom:'Fira de Lleida',ciutat:'Lleida',data:'2026-09-27',entrada:5,hores:7,amb:['Èlia Ferrer','Núria Camps']},
 {nom:'Mercat de Sant Antoni',ciutat:'Barcelona',data:'2026-10-04',entrada:0,hores:3,amb:['Montserrat Vila']},
 {nom:'Fira de Reus',ciutat:'Reus',data:'2026-10-18',entrada:8,hores:5,amb:['Pere Sala','Jordi Puig']},
]);
const F = ['fires'];
ex('On és l\'Expo?',{ciutat:'s'},F,'first(.fires[] | select(.nom | ascii_downcase | contains("expo"))) | {ciutat: .ciutat}');
ex('Quant val entrar a Reus?',{preu:'n'},F,'first(.fires[] | select((.ciutat | ascii_downcase) == "reus")) | {preu: .entrada}');
ex('Quantes hores vam estar a Girona?',{hores:'n'},F,'first(.fires[] | select((.ciutat | ascii_downcase) == "girona")) | {hores: .hores}');
ex('Qui va venir a Vic?',{persones:'a'},F,'first(.fires[] | select((.ciutat | ascii_downcase) == "vic")) | {persones: .amb}');
ex('Quan és la de Lleida?',{data:'d'},F,'first(.fires[] | select((.ciutat | ascii_downcase) == "lleida")) | {data: .data}');
ex('A Lleida hi anirà la Núria?',{anira:'b'},F,'first(.fires[] | select((.ciutat | ascii_downcase) == "lleida")) | {anira: any(.amb[]; ascii_downcase == "núria camps")}');
ex('Quantes fires tenim apuntades?',{total:'i'},F,'{total: (.fires | length)}');
ex('A quantes hi hem anat ja?',{total:'i'},F,'{total: ([.fires[] | select(.data <= "2026-09-22")] | length)}');
ex('Quantes són de franc?',{total:'i'},F,'{total: ([.fires[] | select(.entrada == 0)] | length)}');
ex('Quantes no són a Barcelona?',{total:'i'},F,'{total: ([.fires[] | select((.ciutat | ascii_downcase) != "barcelona")] | length)}');
ex('Quants diners hem deixat en entrades fins ara?',{total:'n'},F,'{total: (([.fires[] | select(.data <= "2026-09-22") | .entrada] | add) // 0)}');
ex('Quantes hores hi hem dedicat plegat?',{total:'n'},F,'{total: (([.fires[] | .hores] | add) // 0)}');
ex('Quant costarà entrar a les que queden?',{total:'n'},F,'{total: (([.fires[] | select(.data > "2026-09-22") | .entrada] | add) // 0)}');
ex('Quantes hores portem a Barcelona?',{total:'n'},F,'{total: (([.fires[] | select((.ciutat | ascii_downcase) == "barcelona" and .data <= "2026-09-22") | .hores] | add) // 0)}');
ex('Quantes hores dura una fira de mitjana?',{hores:'n'},F,'{hores: ([.fires[] | .hores] | add / length)}');
ex('Quines no són a Barcelona?',{noms:'a'},F,'{noms: [.fires[] | select((.ciutat | ascii_downcase) != "barcelona") | .nom]}');
ex('A quines va en Jordi?',{noms:'a'},F,'{noms: [.fires[] | select(any(.amb[]; ascii_downcase == "jordi puig")) | .nom]}');
ex('Quines ciutats hem trepitjat ja?',{ciutats:'a'},F,'{ciutats: ([.fires[] | select(.data <= "2026-09-22") | .ciutat] | unique)}');
ex('Quina és la més llarga i on és?',{nom:'s',ciutat:'s'},F,'.fires | max_by(.hores) | {nom: .nom, ciutat: .ciutat}');
ex('Quina és la més cara d\'entrar i quant val?',{nom:'s',preu:'n'},F,'.fires | max_by(.entrada) | {nom: .nom, preu: .entrada}');
ex('Quina és la següent?',{nom:'s',data:'d'},F,'[.fires[] | select(.data >= "2026-09-22")] | min_by(.data) | {nom: .nom, data: .data}');
ex('Quina va ser l\'última on vam anar?',{nom:'s',data:'d'},F,'[.fires[] | select(.data <= "2026-09-22")] | max_by(.data) | {nom: .nom, data: .data}');
ex('Quantes fires tinc aquesta setmana?',{total:'i'},F,'{total: ([.fires[] | select(.data >= "2026-09-21" and .data <= "2026-09-27")] | length)}');
ex('Quantes hores hi passaré la setmana que ve?',{total:'n'},F,'{total: (([.fires[] | select(.data >= "2026-09-28" and .data <= "2026-10-04") | .hores] | add) // 0)}');
ex('Quants diners vam gastar en entrades el mes passat?',{total:'n'},F,'{total: (([.fires[] | select(.data >= "2026-08-01" and .data <= "2026-08-31") | .entrada] | add) // 0)}');
ex('Quines vam fer els últims 7 dies?',{noms:'a'},F,'{noms: [.fires[] | select(.data >= "2026-09-16" and .data <= "2026-09-22") | .nom]}');
ex('Quantes en tenim aquest mes?',{total:'i'},F,'{total: ([.fires[] | select(.data >= "2026-09-01" and .data <= "2026-09-30")] | length)}');
ex('Quina és la propera i quant val entrar?',{nom:'s',preu:'n'},F,'[.fires[] | select(.data >= "2026-09-22")] | min_by(.data) | {nom: .nom, preu: .entrada}');
ex('Quantes fires hi ha i quantes hores sumen?',{total:'i',hores:'n'},F,'{total: (.fires | length), hores: (([.fires[] | .hores] | add) // 0)}');
ex('A quantes fires va en Pere i quants intercanvis tinc amb ell?',{fires:'i',intercanvis:'i'},['fires','intercanvis'],'{fires: ([.fires[] | select(any(.amb[]; ascii_downcase == "pere sala"))] | length), intercanvis: ([.intercanvis[] | select((.amb | ascii_downcase) == "pere sala")] | length)}');
ex('Quin dia plourà a la fira de Lleida?',{dia:'s'},[],null);
ex('Quanta gent hi va anar a Vic?',{total:'i'},[],null);

// ---------- 5 albums
tool('Àlbums i carpetes','albums','Torna els àlbums i carpetes on guardo els segells, amb el nom, el tema, les pàgines, quants segells hi ha guardats, la data de revisió (feta o prevista) i si està ple.',[
 {nom:'Àlbum Espanya clàssic',tema:'Espanya',pagines:40,segells:310,revisio:'2026-08-15',ple:true},
 {nom:'Àlbum Europa',tema:'Europa',pagines:60,segells:420,revisio:'2026-08-28',ple:false},
 {nom:'Carpeta Catalunya',tema:'Catalunya',pagines:24,segells:150,revisio:'2026-09-03',ple:false},
 {nom:'Àlbum Esports',tema:'Esports',pagines:30,segells:260,revisio:'2026-09-12',ple:true},
 {nom:'Caixa de duplicats',tema:'Duplicats',pagines:20,segells:95,revisio:'2026-09-19',ple:false},
 {nom:'Àlbum Art i pintors',tema:'Art',pagines:32,segells:190,revisio:'2026-09-22',ple:false},
 {nom:'Àlbum Món',tema:'Món',pagines:80,segells:640,revisio:'2026-09-30',ple:false},
 {nom:'Àlbum Trens',tema:'Transport',pagines:28,segells:120,revisio:'2026-10-10',ple:false},
]);
const A = ['albums'];
ex('Quantes pàgines té el d\'esports?',{pagines:'i'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("esports"))) | {pagines: .pagines}');
ex('Quants n\'hi ha a la carpeta de Catalunya?',{total:'i'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("catalunya"))) | {total: .segells}');
ex('Quan toca mirar el de trens?',{data:'d'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("trens"))) | {data: .revisio}');
ex('Al d\'Europa ja no hi cap res més?',{ple:'b'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("europa"))) | {ple: .ple}');
ex('De què va el de trens?',{tema:'s'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("trens"))) | {tema: .tema}');
ex('Quants segells porta el del món?',{total:'i'},A,'first(.albums[] | select(.nom | ascii_downcase | contains("món"))) | {total: .segells}');
ex('Quants àlbums tinc?',{total:'i'},A,'{total: (.albums | length)}');
ex('Quants no tenen més lloc?',{total:'i'},A,'{total: ([.albums[] | select(.ple)] | length)}');
ex('Quants encara admeten segells?',{total:'i'},A,'{total: ([.albums[] | select(.ple | not)] | length)}');
ex('Quants passen de les 30 pàgines?',{total:'i'},A,'{total: ([.albums[] | select(.pagines > 30)] | length)}');
ex('Quants segells tinc guardats entre tots?',{total:'i'},A,'{total: (([.albums[] | .segells] | add) // 0)}');
ex('Quantes pàgines hi ha plegat?',{total:'i'},A,'{total: (([.albums[] | .pagines] | add) // 0)}');
ex('Quants segells hi ha als que no estan plens?',{total:'i'},A,'{total: (([.albums[] | select(.ple | not) | .segells] | add) // 0)}');
ex('Quants segells hi ha de mitjana per àlbum?',{mitjana:'n'},A,'{mitjana: ([.albums[] | .segells] | add / length)}');
ex('Quins àlbums encara tenen lloc?',{noms:'a'},A,'{noms: [.albums[] | select(.ple | not) | .nom]}');
ex('Quins tenen menys de 200 segells?',{noms:'a'},A,'{noms: [.albums[] | select(.segells < 200) | .nom]}');
ex('Quins temes tinc?',{temes:'a'},A,'{temes: [.albums[] | .tema]}');
ex('Quin és el més gran i quants segells hi ha?',{nom:'s',total:'i'},A,'.albums | max_by(.segells) | {nom: .nom, total: .segells}');
ex('Quin és el que menys en té i quants?',{nom:'s',total:'i'},A,'.albums | min_by(.segells) | {nom: .nom, total: .segells}');
ex('Quin és el pròxim que he de repassar?',{nom:'s',data:'d'},A,'[.albums[] | select(.revisio >= "2026-09-22")] | min_by(.revisio) | {nom: .nom, data: .revisio}');
ex('Quin fa més temps que no toco i quan va ser?',{nom:'s',data:'d'},A,'[.albums[] | select(.revisio <= "2026-09-22")] | min_by(.revisio) | {nom: .nom, data: .revisio}');
ex('Quin repassaré més tard?',{nom:'s'},A,'.albums | max_by(.revisio) | {nom: .nom}');
ex('Quants repasso aquesta setmana?',{total:'i'},A,'{total: ([.albums[] | select(.revisio >= "2026-09-21" and .revisio <= "2026-09-27")] | length)}');
ex('Quants segells hi ha als que repasso la setmana que ve?',{total:'i'},A,'{total: (([.albums[] | select(.revisio >= "2026-09-28" and .revisio <= "2026-10-04") | .segells] | add) // 0)}');
ex('Quants vaig repassar el mes passat?',{total:'i'},A,'{total: ([.albums[] | select(.revisio >= "2026-08-01" and .revisio <= "2026-08-31")] | length)}');
ex('Quants segells tenien els que vaig repassar l\'agost?',{total:'i'},A,'{total: (([.albums[] | select(.revisio >= "2026-08-01" and .revisio <= "2026-08-31") | .segells] | add) // 0)}');
ex('Quins he repassat els últims 7 dies?',{noms:'a'},A,'{noms: [.albums[] | select(.revisio >= "2026-09-16" and .revisio <= "2026-09-22") | .nom]}');
ex('Quants en toco aquest mes?',{total:'i'},A,'{total: ([.albums[] | select(.revisio >= "2026-09-01" and .revisio <= "2026-09-30")] | length)}');
ex('Quin és el més gran i quantes pàgines té?',{nom:'s',pagines:'i'},A,'.albums | max_by(.segells) | {nom: .nom, pagines: .pagines}');
ex('Quants àlbums hi ha i quants segells sumen?',{total:'i',segells:'i'},A,'{total: (.albums | length), segells: (([.albums[] | .segells] | add) // 0)}');
ex('Quants segells hi ha als àlbums i quants en tinc catalogats?',{albums:'i',catalogats:'i'},['albums','segells'],'{albums: (([.albums[] | .segells] | add) // 0), catalogats: (.segells | length)}');
ex('Quin àlbum és el més bonic?',{nom:'s'},[],null);
ex('Quant em va costar l\'àlbum del món?',{euros:'n'},[],null);

// ---------- 6 taxacions
tool('Taxacions i valoracions','taxacions','Torna les peces que fem taxar, amb el nom de la peça, qui la taxa, la data de la taxació, el valor estimat en euros, el cost de la taxació en euros i si ja està pagada.',[
 {peca:'Penny Black',taxador:'Joan Bosch',data:'2026-08-14',valor:120,cost:15,pagada:true},
 {peca:'Zeppelin 1933',taxador:'Maria Àngels Font',data:'2026-08-27',valor:75,cost:10,pagada:true},
 {peca:'Isabel II 12 cuartos',taxador:'Joan Bosch',data:'2026-09-07',valor:45,cost:10,pagada:true},
 {peca:'Sèrie Mundial 82',taxador:'Clàudia Ribas',data:'2026-09-15',valor:60,cost:12,pagada:false},
 {peca:'Carta circulada 1898',taxador:'Joan Bosch',data:'2026-09-22',valor:300,cost:25,pagada:false},
 {peca:'Aèria Barcelona-Madrid',taxador:'Clàudia Ribas',data:'2026-09-24',valor:150,cost:20,pagada:false},
 {peca:'Bloc Jocs Olímpics',taxador:'Maria Àngels Font',data:'2026-10-02',valor:90,cost:15,pagada:false},
 {peca:'Sobre primer dia 1975',taxador:'Marc Soler',data:'2026-10-15',valor:40,cost:8,pagada:false},
]);
const V = ['taxacions'];
ex('Qui taxa la carta?',{taxador:'s'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("carta"))) | {taxador: .taxador}');
ex('Quant val la de 1898?',{euros:'n'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("1898"))) | {euros: .valor}');
ex('Quan ho miren del bloc olímpic?',{data:'d'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("bloc"))) | {data: .data}');
ex('Quant em cobren per mirar el Zeppelin?',{euros:'n'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("zeppelin"))) | {euros: .cost}');
ex('L\'aèria ja la tinc pagada?',{pagada:'b'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("aèria"))) | {pagada: .pagada}');
ex('Qui em fa el sobre?',{taxador:'s'},V,'first(.taxacions[] | select(.peca | ascii_downcase | contains("sobre"))) | {taxador: .taxador}');
ex('Quantes taxacions hi ha?',{total:'i'},V,'{total: (.taxacions | length)}');
ex('Quantes no he pagat?',{total:'i'},V,'{total: ([.taxacions[] | select(.pagada | not)] | length)}');
ex('Quantes n\'ha fet en Joan Bosch?',{total:'i'},V,'{total: ([.taxacions[] | select((.taxador | ascii_downcase) == "joan bosch")] | length)}');
ex('Quantes ja estan liquidades?',{total:'i'},V,'{total: ([.taxacions[] | select(.pagada)] | length)}');
ex('Quant val tot plegat?',{total:'n'},V,'{total: (([.taxacions[] | .valor] | add) // 0)}');
ex('Quant em queda per pagar de taxacions?',{total:'n'},V,'{total: (([.taxacions[] | select(.pagada | not) | .cost] | add) // 0)}');
ex('Quant m\'han costat les taxacions en total?',{total:'n'},V,'{total: (([.taxacions[] | .cost] | add) // 0)}');
ex('Quant valen les peces de la Clàudia?',{total:'n'},V,'{total: (([.taxacions[] | select((.taxador | ascii_downcase) == "clàudia ribas") | .valor] | add) // 0)}');
ex('Quant val una peça de mitjana?',{euros:'n'},V,'{euros: ([.taxacions[] | .valor] | add / length)}');
ex('Quines peces encara no he pagat?',{peces:'a'},V,'{peces: [.taxacions[] | select(.pagada | not) | .peca]}');
ex('Què ha mirat en Joan Bosch?',{peces:'a'},V,'{peces: [.taxacions[] | select((.taxador | ascii_downcase) == "joan bosch") | .peca]}');
ex('Quines valen més de 100 euros?',{peces:'a'},V,'{peces: [.taxacions[] | select(.valor > 100) | .peca]}');
ex('Quina val més i qui la taxa?',{peca:'s',taxador:'s'},V,'.taxacions | max_by(.valor) | {peca: .peca, taxador: .taxador}');
ex('Quina val menys i quant?',{peca:'s',euros:'n'},V,'.taxacions | min_by(.valor) | {peca: .peca, euros: .valor}');
ex('Quina ha costat més de taxar i quant?',{peca:'s',euros:'n'},V,'.taxacions | max_by(.cost) | {peca: .peca, euros: .cost}');
ex('Quina és la propera taxació?',{peca:'s',data:'d'},V,'[.taxacions[] | select(.data >= "2026-09-22")] | min_by(.data) | {peca: .peca, data: .data}');
ex('Quina taxació queda més lluny?',{peca:'s',data:'d'},V,'.taxacions | max_by(.data) | {peca: .peca, data: .data}');
ex('Quantes taxacions tinc aquesta setmana?',{total:'i'},V,'{total: ([.taxacions[] | select(.data >= "2026-09-21" and .data <= "2026-09-27")] | length)}');
ex('Quant valen les peces que mirem la setmana que ve?',{total:'n'},V,'{total: (([.taxacions[] | select(.data >= "2026-09-28" and .data <= "2026-10-04") | .valor] | add) // 0)}');
ex('Quantes en vam fer l\'agost?',{total:'i'},V,'{total: ([.taxacions[] | select(.data >= "2026-08-01" and .data <= "2026-08-31")] | length)}');
ex('Quant m\'han cobrat els últims 7 dies?',{total:'n'},V,'{total: (([.taxacions[] | select(.data >= "2026-09-16" and .data <= "2026-09-22") | .cost] | add) // 0)}');
ex('Quantes en toquen aquest mes?',{total:'i'},V,'{total: ([.taxacions[] | select(.data >= "2026-09-01" and .data <= "2026-09-30")] | length)}');
ex('Quant valen les d\'aquest mes?',{total:'n'},V,'{total: (([.taxacions[] | select(.data >= "2026-09-01" and .data <= "2026-09-30") | .valor] | add) // 0)}');
ex('Quina és la més cara i quant costa taxar-la?',{peca:'s',euros:'n'},V,'.taxacions | max_by(.valor) | {peca: .peca, euros: .cost}');
ex('Quantes en queden per pagar i quant sumen?',{total:'i',euros:'n'},V,'{total: ([.taxacions[] | select(.pagada | not)] | length), euros: (([.taxacions[] | select(.pagada | not) | .cost] | add) // 0)}');
ex('Quant val la col·lecció segons mi i quant segons els taxadors?',{meu:'n',taxadors:'n'},['segells','taxacions'],'{meu: (([.segells[] | .euros] | add) // 0), taxadors: (([.taxacions[] | .valor] | add) // 0)}');
ex('Qui és el millor taxador?',{nom:'s'},[],null);
ex('On tinc els certificats?',{lloc:'s'},[],null);

fs.writeFileSync(__dirname + '/t47.json', JSON.stringify({date:DATE, tools, examples}, null, 1));
console.log(examples.length);
