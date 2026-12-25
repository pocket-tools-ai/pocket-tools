const fs = require('fs');
const { spawnSync } = require('child_process');
const DATE = '2027-01-29';

const data = {
  nits_de_joc: [
    {data:'2026-12-22',joc:'Catan',qui_ho_porta:'Marta',lloc:'casa de la Marta',jugadors:['Marta','Pau','Joan','Laia'],guanyador:'Pau'},
    {data:'2026-12-29',joc:'Carcassonne',qui_ho_porta:'Joan',lloc:"local de l'entitat",jugadors:['Joan','Núria','Pau'],guanyador:'Núria'},
    {data:'2027-01-08',joc:'Dixit',qui_ho_porta:'Laia',lloc:'casa de la Laia',jugadors:['Laia','Marta','Jordi','Núria','Pau'],guanyador:'Jordi'},
    {data:'2027-01-15',joc:'Catan',qui_ho_porta:'Pau',lloc:'casa del Pau',jugadors:['Pau','Marta','Joan'],guanyador:'Marta'},
    {data:'2027-01-22',joc:'Ticket to Ride',qui_ho_porta:'Núria',lloc:"local de l'entitat",jugadors:['Núria','Laia','Jordi','Joan'],guanyador:'Laia'},
    {data:'2027-01-26',joc:'Dixit',qui_ho_porta:'Jordi',lloc:'casa del Jordi',jugadors:['Jordi','Marta','Laia','Pau'],guanyador:'Marta'},
    {data:'2027-01-29',joc:'Carcassonne',qui_ho_porta:'Marta',lloc:'casa de la Marta',jugadors:['Marta','Joan','Núria'],guanyador:'pendent'},
    {data:'2027-02-03',joc:'Catan',qui_ho_porta:'Laia',lloc:"local de l'entitat",jugadors:['Laia','Pau','Jordi','Marta'],guanyador:'pendent'},
    {data:'2027-02-12',joc:'Ticket to Ride',qui_ho_porta:'Joan',lloc:'casa del Joan',jugadors:['Joan','Pau','Núria'],guanyador:'pendent'},
  ],
  resultats_torneig: [
    {data:'2027-01-09',jugador:'Arnau',joc:'Mario Kart',punts:12,ha_guanyat:true},
    {data:'2027-01-09',jugador:'Cristina',joc:'Mario Kart',punts:9,ha_guanyat:false},
    {data:'2027-01-16',jugador:'Arnau',joc:'FIFA',punts:3,ha_guanyat:true},
    {data:'2027-01-16',jugador:'Biel',joc:'FIFA',punts:1,ha_guanyat:false},
    {data:'2027-01-23',jugador:'Dani',joc:'Street Fighter',punts:2,ha_guanyat:false},
    {data:'2027-01-23',jugador:'Cristina',joc:'Street Fighter',punts:3,ha_guanyat:true},
    {data:'2027-01-28',jugador:'Biel',joc:'Mario Kart',punts:10,ha_guanyat:false},
    {data:'2027-01-28',jugador:'Dani',joc:'Mario Kart',punts:11,ha_guanyat:true},
    {data:'2027-01-29',jugador:'Cristina',joc:'FIFA',punts:2,ha_guanyat:false},
    {data:'2027-01-29',jugador:'Biel',joc:'FIFA',punts:4,ha_guanyat:true},
  ],
  calendari_torneig: [
    {data:'2027-01-30',hora:'17:00',joc:'Mario Kart',jugadors:['Arnau','Dani'],consola:'Switch'},
    {data:'2027-01-30',hora:'18:30',joc:'FIFA',jugadors:['Biel','Cristina'],consola:'PlayStation'},
    {data:'2027-02-03',hora:'19:00',joc:'Street Fighter',jugadors:['Arnau','Biel'],consola:'PlayStation'},
    {data:'2027-02-06',hora:'17:00',joc:'Mario Kart',jugadors:['Cristina','Dani'],consola:'Switch'},
    {data:'2027-02-06',hora:'18:30',joc:'Street Fighter',jugadors:['Dani','Biel'],consola:'PlayStation'},
    {data:'2027-02-13',hora:'16:00',joc:'FIFA',jugadors:['Arnau','Cristina'],consola:'PlayStation'},
    {data:'2027-02-20',hora:'18:00',joc:'Mario Kart',jugadors:['Arnau','Biel'],consola:'Switch'},
  ],
  classificacio_lliga: [
    {equip:'Els Cracs',entrenador:'Oriol',punts:71,victories:9,jugador_estrella:'Lewandowski'},
    {equip:'Penya Blaugrana',entrenador:'Mireia',punts:68,victories:8,jugador_estrella:'Pedri'},
    {equip:'Racó del Gol',entrenador:'Ferran',punts:64,victories:7,jugador_estrella:'Yamal'},
    {equip:'FC Cervesa',entrenador:'Aleix',punts:59,victories:6,jugador_estrella:'Raphinha'},
    {equip:'Gol de Plaça',entrenador:'Montse',punts:55,victories:6,jugador_estrella:'Gavi'},
    {equip:'Els Remolins',entrenador:'Sílvia',punts:49,victories:4,jugador_estrella:'Oyarzabal'},
    {equip:'Ull de Perdiu',entrenador:'Roger',punts:42,victories:3,jugador_estrella:'Morata'},
    {equip:'Tots Fitxats',entrenador:'Anna',punts:38,victories:3,jugador_estrella:'Ter Stegen'},
  ],
  jornades_lliga: [
    {jornada:17,data:'2027-01-15',local:'Els Cracs',visitant:'Racó del Gol',resultat:'2-1'},
    {jornada:17,data:'2027-01-15',local:'Penya Blaugrana',visitant:'FC Cervesa',resultat:'3-3'},
    {jornada:18,data:'2027-01-22',local:'Els Cracs',visitant:'Penya Blaugrana',resultat:'1-0'},
    {jornada:18,data:'2027-01-22',local:'Gol de Plaça',visitant:'Racó del Gol',resultat:'2-2'},
    {jornada:19,data:'2027-01-28',local:'FC Cervesa',visitant:'Els Remolins',resultat:'0-1'},
    {jornada:19,data:'2027-01-28',local:'Ull de Perdiu',visitant:'Tots Fitxats',resultat:'2-0'},
    {jornada:20,data:'2027-02-05',local:'Racó del Gol',visitant:'Els Cracs',resultat:'pendent'},
    {jornada:20,data:'2027-02-05',local:'Penya Blaugrana',visitant:'Gol de Plaça',resultat:'pendent'},
    {jornada:21,data:'2027-02-12',local:'Els Remolins',visitant:'Els Cracs',resultat:'pendent'},
    {jornada:21,data:'2027-02-12',local:'Tots Fitxats',visitant:'FC Cervesa',resultat:'pendent'},
  ],
  resultats_quiz: [
    {data:'2026-12-22',equip:'Els Cervells',punts:38,lloc:'Bar Central',capita:'Jaume',components:['Jaume','Eli','Pol'],guanyador:false},
    {data:'2026-12-22',equip:'Quizzimodos',punts:41,lloc:'Bar Central',capita:'Rita',components:['Rita','Marc','Aina','Toni'],guanyador:true},
    {data:'2027-01-12',equip:'Els Cervells',punts:45,lloc:'Cafè del Mig',capita:'Jaume',components:['Jaume','Eli','Pol','Sara'],guanyador:true},
    {data:'2027-01-12',equip:'Quizzimodos',punts:43,lloc:'Cafè del Mig',capita:'Rita',components:['Rita','Marc','Aina'],guanyador:false},
    {data:'2027-01-12',equip:'Sabuts i Sabudes',punts:36,lloc:'Cafè del Mig',capita:'Gemma',components:['Gemma','Biel'],guanyador:false},
    {data:'2027-01-26',equip:'Quizzimodos',punts:47,lloc:'Bar Central',capita:'Rita',components:['Rita','Marc','Aina','Toni'],guanyador:true},
    {data:'2027-01-26',equip:'Els Cervells',punts:44,lloc:'Bar Central',capita:'Jaume',components:['Jaume','Eli','Pol'],guanyador:false},
    {data:'2027-01-26',equip:'Sabuts i Sabudes',punts:40,lloc:'Bar Central',capita:'Gemma',components:['Gemma','Biel','Lluc'],guanyador:false},
    {data:'2027-01-28',equip:"Pregunta'm Res",punts:33,lloc:'Bar Central',capita:'Nerea',components:['Nerea','Hug'],guanyador:false},
  ],
  propers_quiz: [
    {data:'2027-01-30',hora:'21:00',lloc:'Bar Central',tema:'Cinema',preu_euros:3},
    {data:'2027-02-02',hora:'21:30',lloc:'Cafè del Mig',tema:'Història de Catalunya',preu_euros:2.5},
    {data:'2027-02-09',hora:'21:00',lloc:'Bar Central',tema:'Música',preu_euros:3},
    {data:'2027-02-16',hora:'21:30',lloc:'Cafè del Mig',tema:'Geografia',preu_euros:2.5},
    {data:'2027-02-23',hora:'21:00',lloc:'Bar Central',tema:'Esports',preu_euros:3},
    {data:'2027-03-02',hora:'21:00',lloc:'La Cooperativa',tema:'Cuina',preu_euros:4},
  ],
  sessions_rol: [
    {data:'2026-12-23',capitol:'El pont trencat',qui_dirigeix:'Marcel',durada_hores:4,assistents:['Júlia','Ivan','Nil','Berta'],hi_ha_pizza:true},
    {data:'2027-01-06',capitol:"Les mines d'Olèrdola",qui_dirigeix:'Marcel',durada_hores:3.5,assistents:['Júlia','Ivan','Nil'],hi_ha_pizza:false},
    {data:'2027-01-13',capitol:'La torre del bruixot',qui_dirigeix:'Marcel',durada_hores:4,assistents:['Júlia','Ivan','Nil','Berta'],hi_ha_pizza:true},
    {data:'2027-01-20',capitol:'El mercat de Vic',qui_dirigeix:'Júlia',durada_hores:3,assistents:['Marcel','Nil','Berta'],hi_ha_pizza:false},
    {data:'2027-01-27',capitol:'La nit dels llops',qui_dirigeix:'Marcel',durada_hores:4.5,assistents:['Júlia','Ivan','Nil','Berta'],hi_ha_pizza:true},
    {data:'2027-01-30',capitol:'El drac del Montseny',qui_dirigeix:'Marcel',durada_hores:4,assistents:['Júlia','Ivan','Berta'],hi_ha_pizza:false},
    {data:'2027-02-06',capitol:'Els pous de Gelida',qui_dirigeix:'Marcel',durada_hores:3,assistents:['Júlia','Ivan','Nil','Berta'],hi_ha_pizza:true},
    {data:'2027-02-13',capitol:'El gegant de Berga',qui_dirigeix:'Júlia',durada_hores:3.5,assistents:['Marcel','Ivan','Nil'],hi_ha_pizza:false},
    {data:'2027-02-20',capitol:'La corona perduda',qui_dirigeix:'Marcel',durada_hores:5,assistents:['Júlia','Ivan','Nil','Berta'],hi_ha_pizza:true},
  ],
  personatges_rol: [
    {nom:'Elric',jugador:'Ivan',classe:'mag',nivell:5,esta_viu:true},
    {nom:'Brunilda',jugador:'Júlia',classe:'guerrera',nivell:5,esta_viu:true},
    {nom:'Tuixa',jugador:'Nil',classe:'lladre',nivell:4,esta_viu:true},
    {nom:'Mossèn Tomàs',jugador:'Berta',classe:'clergue',nivell:5,esta_viu:true},
    {nom:'Gorka',jugador:'Ivan',classe:'bàrbar',nivell:3,esta_viu:false},
    {nom:'Nyx',jugador:'Berta',classe:'bruixa',nivell:2,esta_viu:false},
    {nom:'Aldric',jugador:'Nil',classe:'guerrer',nivell:3,esta_viu:false},
  ],
  puzles_intercanvi: [
    {puzle:'Sagrada Família',peces:1000,qui_el_te:'Carme',estat:'disponible',tema:'monuments'},
    {puzle:'Mapa del món',peces:2000,qui_el_te:'Quim',estat:'prestat',tema:'mapes'},
    {puzle:'Gats de Gràcia',peces:500,qui_el_te:'Pilar',estat:'disponible',tema:'animals'},
    {puzle:'Barcelona de nit',peces:1500,qui_el_te:'Quim',estat:'prestat',tema:'ciutats'},
    {puzle:'Muntanya de Montserrat',peces:1000,qui_el_te:'Pilar',estat:'prestat',tema:'paisatges'},
    {puzle:'Mercat de la Boqueria',peces:750,qui_el_te:'Teresa',estat:'prestat',tema:'ciutats'},
    {puzle:'Ocells del Delta',peces:500,qui_el_te:'Teresa',estat:'prestat',tema:'animals'},
    {puzle:'Casa Batlló',peces:1000,qui_el_te:'Teresa',estat:'disponible',tema:'monuments'},
  ],
  intercanvis_puzles: [
    {data:'2026-12-26',puzle:'Gats de Gràcia',qui_el_deixa:'Pilar',qui_el_rep:'Teresa',retorn_previst:'2027-01-09',retornat:true},
    {data:'2027-01-05',puzle:'Casa Batlló',qui_el_deixa:'Teresa',qui_el_rep:'Carme',retorn_previst:'2027-01-19',retornat:true},
    {data:'2027-01-12',puzle:'Mapa del món',qui_el_deixa:'Carme',qui_el_rep:'Quim',retorn_previst:'2027-01-26',retornat:false},
    {data:'2027-01-14',puzle:'Sagrada Família',qui_el_deixa:'Carme',qui_el_rep:'Pilar',retorn_previst:'2027-01-28',retornat:true},
    {data:'2027-01-19',puzle:'Barcelona de nit',qui_el_deixa:'Pilar',qui_el_rep:'Quim',retorn_previst:'2027-02-02',retornat:false},
    {data:'2027-01-23',puzle:'Ocells del Delta',qui_el_deixa:'Pilar',qui_el_rep:'Teresa',retorn_previst:'2027-02-06',retornat:false},
    {data:'2027-01-28',puzle:'Muntanya de Montserrat',qui_el_deixa:'Carme',qui_el_rep:'Pilar',retorn_previst:'2027-02-11',retornat:false},
    {data:'2027-01-29',puzle:'Mercat de la Boqueria',qui_el_deixa:'Carme',qui_el_rep:'Teresa',retorn_previst:'2027-02-12',retornat:false},
  ],
};

const descriptions = {
  nits_de_joc: 'Torna les nits de jocs de taula: la data, el joc, qui el porta, el lloc, la llista de jugadors i el guanyador (o "pendent").',
  resultats_torneig: 'Torna les puntuacions del torneig de videojocs ja jugades: la data, el jugador, el joc, els punts i si ha guanyat la partida.',
  calendari_torneig: 'Torna les partides del torneig que queden per jugar: la data, l\'hora, el joc, la llista dels dos jugadors i la consola.',
  classificacio_lliga: 'Torna la classificació de la lliga de fantasia: l\'equip, qui l\'entrena, els punts, les victòries i el jugador estrella.',
  jornades_lliga: 'Torna els partits de la lliga per jornades: el número de jornada, la data, l\'equip local, el visitant i el resultat (o "pendent").',
  resultats_quiz: 'Torna els resultats de les nits de quiz: la data, l\'equip, els punts, el local, el capità, els components i si l\'equip va guanyar.',
  propers_quiz: 'Torna els propers quizzes programats: la data, l\'hora, el local, el tema i el preu d\'entrada en euros.',
  sessions_rol: 'Torna les sessions de la campanya de rol: la data, el títol del capítol, qui dirigeix, les hores que dura, els assistents i si hi ha pizza.',
  personatges_rol: 'Torna els personatges de la campanya: el nom, el jugador, la classe, el nivell i si encara és viu.',
  puzles_intercanvi: 'Torna els puzles de l\'intercanvi: el nom, el nombre de peces, qui el té ara, si està disponible o prestat i el tema.',
  intercanvis_puzles: 'Torna els préstecs de puzles: la data, el puzle, qui el deixa, qui el rep, la data prevista de retorn i si ja s\'ha retornat.',
};
const tools = [
  ['Nits de jocs de taula',['nits_de_joc']],
  ['Torneig de videojocs',['resultats_torneig','calendari_torneig']],
  ['Lliga de futbol de fantasia',['classificacio_lliga','jornades_lliga']],
  ['Nit de quiz',['resultats_quiz','propers_quiz']],
  ['Campanya de rol',['sessions_rol','personatges_rol']],
  ['Intercanvi de puzles',['puzles_intercanvi','intercanvis_puzles']],
];

const TYPES = {s:{type:'string'},n:{type:'number'},i:{type:'integer'},b:{type:'boolean'},a:{type:'array',items:{type:'string'}},d:{type:'string',description:'AAAA-MM-DD'}};
const examples = [];
function ex(question, props, queries, filter, expect) {
  const properties = {};
  for (const [k,t] of props) properties[k] = TYPES[t];
  const schema = {type:'object', properties, required: props.map(p=>p[0])};
  examples.push({question, schema, queries, filter, expect, _t: Object.fromEntries(props)});
}
const NJ='nits_de_joc', RT='resultats_torneig', CT='calendari_torneig', CL='classificacio_lliga', JL='jornades_lliga',
 RQ='resultats_quiz', PQ='propers_quiz', SR='sessions_rol', PR='personatges_rol', PI='puzles_intercanvi', IP='intercanvis_puzles';

// ---------- Tool 1
ex('Qui porta el joc el 15 de gener?',[['qui_porta','s']],[NJ],
 `first(.nits_de_joc[] | select(.data == "2027-01-15")) | {qui_porta: .qui_ho_porta}`,{qui_porta:'Pau'});
ex('On juguem al Ticket to Ride que porta la Núria?',[['lloc','s']],[NJ],
 `first(.nits_de_joc[] | select((.joc | ascii_downcase) == "ticket to ride" and (.qui_ho_porta | ascii_downcase) == "núria")) | {lloc: .lloc}`,{lloc:"local de l'entitat"});
ex('Qui va guanyar el Catan a casa del Pau?',[['guanyador','s']],[NJ],
 `first(.nits_de_joc[] | select((.joc | ascii_downcase) == "catan" and (.lloc | ascii_downcase | contains("pau")))) | {guanyador: .guanyador}`,{guanyador:'Marta'});
ex('Quanta gent va jugar al Dixit de la Laia?',[['persones','i']],[NJ],
 `first(.nits_de_joc[] | select((.joc | ascii_downcase) == "dixit" and (.qui_ho_porta | ascii_downcase) == "laia")) | {persones: (.jugadors | length)}`,{persones:5});
ex('A què juguem el 3 de febrer?',[['joc','s']],[NJ],
 `first(.nits_de_joc[] | select(.data == "2027-02-03")) | {joc: .joc}`,{joc:'Catan'});
ex('Qui va jugar al Carcassonne que va portar el Joan?',[['jugadors','a']],[NJ],
 `first(.nits_de_joc[] | select((.joc | ascii_downcase) == "carcassonne" and (.qui_ho_porta | ascii_downcase) == "joan")) | {jugadors: .jugadors}`,{jugadors:['Joan','Núria','Pau']});
ex('On serà la nit del 12 de febrer?',[['lloc','s']],[NJ],
 `first(.nits_de_joc[] | select(.data == "2027-02-12")) | {lloc: .lloc}`,{lloc:'casa del Joan'});
ex('Quantes nits de joc hi ha apuntades?',[['total','i']],[NJ],`{total: (.nits_de_joc | length)}`,{total:9});
ex('Quantes nits de Catan tenim?',[['total','i']],[NJ],
 `{total: ([.nits_de_joc[] | select((.joc | ascii_downcase) == "catan")] | length)}`,{total:3});
ex('Quantes vegades ha guanyat la Marta?',[['victories','i']],[NJ],
 `{victories: ([.nits_de_joc[] | select((.guanyador | ascii_downcase) == "marta")] | length)}`,{victories:2});
ex('Quantes nits fem al local?',[['total','i']],[NJ],
 `{total: ([.nits_de_joc[] | select(.lloc | ascii_downcase | contains("local"))] | length)}`,{total:3});
ex('Quanta gent hi havia de mitjana al Dixit?',[['mitjana','n']],[NJ],
 `{mitjana: ([.nits_de_joc[] | select((.joc | ascii_downcase) == "dixit") | (.jugadors | length)] | add / length)}`,{mitjana:4.5});
ex('Quantes places hi ha apuntades entre totes les nits de Catan?',[['places','i']],[NJ],
 `{places: (([.nits_de_joc[] | select((.joc | ascii_downcase) == "catan") | (.jugadors | length)] | add) // 0)}`,{places:11});
ex('Quanta gent ve de mitjana a cada nit?',[['mitjana','n']],[NJ],
 `{mitjana: ([.nits_de_joc[] | (.jugadors | length)] | add / length)}`,{mitjana:33/9});
ex('Quants jugadors hi ha apuntats en total a les nits de febrer?',[['jugadors','i']],[NJ],
 `{jugadors: (([.nits_de_joc[] | select(.data >= "2027-02-01" and .data <= "2027-02-28") | (.jugadors | length)] | add) // 0)}`,{jugadors:7});
ex('Quins jocs porta la Marta?',[['jocs','a']],[NJ],
 `{jocs: [.nits_de_joc[] | select((.qui_ho_porta | ascii_downcase) == "marta") | .joc]}`,{jocs:['Catan','Carcassonne']});
ex("Quins dies juguem al local de l'entitat?",[['dies','a']],[NJ],
 `{dies: [.nits_de_joc[] | select(.lloc | ascii_downcase | contains("local")) | .data]}`,{dies:['2026-12-29','2027-01-22','2027-02-03']});
ex('Qui ha guanyat al Dixit?',[['guanyadors','a']],[NJ],
 `{guanyadors: [.nits_de_joc[] | select((.joc | ascii_downcase) == "dixit") | .guanyador]}`,{guanyadors:['Jordi','Marta']});
ex('Quins jocs hi ha a partir de febrer?',[['jocs','a']],[NJ],
 `{jocs: [.nits_de_joc[] | select(.data >= "2027-02-01") | .joc]}`,{jocs:['Catan','Ticket to Ride']});
ex('Quina nit va reunir més gent?',[['joc','s'],['data','d']],[NJ],
 `.nits_de_joc | max_by(.jugadors | length) | {joc: .joc, data: .data}`,{joc:'Dixit',data:'2027-01-08'});
ex("Quan va guanyar l'última vegada la Marta?",[['data','d']],[NJ],
 `[.nits_de_joc[] | select((.guanyador | ascii_downcase) == "marta")] | max_by(.data) | {data: .data}`,{data:'2027-01-26'});
ex('Quan és el proper Catan?',[['data','d']],[NJ],
 `[.nits_de_joc[] | select((.joc | ascii_downcase) == "catan" and .data >= "2027-01-29")] | min_by(.data) | {data: .data}`,{data:'2027-02-03'});
ex('Què juguem avui i on?',[['joc','s'],['lloc','s']],[NJ],
 `first(.nits_de_joc[] | select(.data == "2027-01-29")) | {joc: .joc, lloc: .lloc}`,{joc:'Carcassonne',lloc:'casa de la Marta'});
ex('Quantes nits de joc hi ha aquesta setmana?',[['total','i']],[NJ],
 `{total: ([.nits_de_joc[] | select(.data >= "2027-01-25" and .data <= "2027-01-31")] | length)}`,{total:2});
ex('Quins jocs toquen la setmana que ve?',[['jocs','a']],[NJ],
 `{jocs: [.nits_de_joc[] | select(.data >= "2027-02-01" and .data <= "2027-02-07") | .joc]}`,{jocs:['Catan']});
ex('Qui va guanyar la setmana passada?',[['guanyadors','a']],[NJ],
 `{guanyadors: [.nits_de_joc[] | select(.data >= "2027-01-18" and .data <= "2027-01-24") | .guanyador]}`,{guanyadors:['Laia']});
ex('A què es juga el 3 de febrer i quanta gent hi va?',[['joc','s'],['persones','i']],[NJ],
 `first(.nits_de_joc[] | select(.data == "2027-02-03")) | {joc: .joc, persones: (.jugadors | length)}`,{joc:'Catan',persones:4});
ex('Quantes nits tenim en total i quantes en porta la Marta?',[['total','i'],['de_la_marta','i']],[NJ],
 `{total: (.nits_de_joc | length), de_la_marta: ([.nits_de_joc[] | select((.qui_ho_porta | ascii_downcase) == "marta")] | length)}`,{total:9,de_la_marta:2});
ex('Quantes nits de jocs i quantes partides de torneig hi ha la setmana que ve?',[['nits','i'],['partides','i']],[NJ,CT],
 `{nits: ([.nits_de_joc[] | select(.data >= "2027-02-01" and .data <= "2027-02-07")] | length), partides: ([.calendari_torneig[] | select(.data >= "2027-02-01" and .data <= "2027-02-07")] | length)}`,{nits:1,partides:3});
ex('Quant costa el Catan?',[['preu','n']],[],null,null);

// ---------- Tool 2
ex('Quants punts va fer la Cristina el 23 de gener?',[['punts','i']],[RT],
 `first(.resultats_torneig[] | select((.jugador | ascii_downcase) == "cristina" and .data == "2027-01-23")) | {punts: .punts}`,{punts:3});
ex('Va guanyar el Dani el dia 28?',[['ha_guanyat','b']],[RT],
 `first(.resultats_torneig[] | select((.jugador | ascii_downcase) == "dani" and .data == "2027-01-28")) | {ha_guanyat: .ha_guanyat}`,{ha_guanyat:true});
ex('A quina hora juguen la Cristina i el Dani?',[['hora','s']],[CT],
 `first(.calendari_torneig[] | select(any(.jugadors[]; ascii_downcase == "cristina") and any(.jugadors[]; ascii_downcase == "dani"))) | {hora: .hora}`,{hora:'17:00'});
ex('Amb quina consola es juga el 20 de febrer?',[['consola','s']],[CT],
 `first(.calendari_torneig[] | select(.data == "2027-02-20")) | {consola: .consola}`,{consola:'Switch'});
ex('A quin joc va jugar el Biel el 16 de gener?',[['joc','s']],[RT],
 `first(.resultats_torneig[] | select((.jugador | ascii_downcase) == "biel" and .data == "2027-01-16")) | {joc: .joc}`,{joc:'FIFA'});
ex("Qui s'enfronta el 13 de febrer?",[['jugadors','a']],[CT],
 `first(.calendari_torneig[] | select(.data == "2027-02-13")) | {jugadors: .jugadors}`,{jugadors:['Arnau','Cristina']});
ex('Quants punts va fer el Biel al Mario Kart?',[['punts','i']],[RT],
 `first(.resultats_torneig[] | select((.jugador | ascii_downcase) == "biel" and (.joc | ascii_downcase) == "mario kart")) | {punts: .punts}`,{punts:10});
ex('Quantes partides queden per jugar?',[['total','i']],[CT],`{total: (.calendari_torneig | length)}`,{total:7});
ex('Quantes victòries hi ha en total?',[['total','i']],[RT],
 `{total: ([.resultats_torneig[] | select(.ha_guanyat == true)] | length)}`,{total:5});
ex('Quantes partides de FIFA queden?',[['total','i']],[CT],
 `{total: ([.calendari_torneig[] | select((.joc | ascii_downcase) == "fifa")] | length)}`,{total:2});
ex("Quantes partides ha jugat l'Arnau?",[['total','i']],[RT],
 `{total: ([.resultats_torneig[] | select((.jugador | ascii_downcase) == "arnau")] | length)}`,{total:2});
ex('Quants punts ha fet el Dani en total?',[['punts','i']],[RT],
 `{punts: (([.resultats_torneig[] | select((.jugador | ascii_downcase) == "dani") | .punts] | add) // 0)}`,{punts:13});
ex('Quants punts fa de mitjana la Cristina?',[['mitjana','n']],[RT],
 `{mitjana: ([.resultats_torneig[] | select((.jugador | ascii_downcase) == "cristina") | .punts] | add / length)}`,{mitjana:14/3});
ex('Quants punts s\'han fet al Mario Kart?',[['punts','i']],[RT],
 `{punts: (([.resultats_torneig[] | select((.joc | ascii_downcase) == "mario kart") | .punts] | add) // 0)}`,{punts:42});
ex('Quants punts sumen només les partides guanyades?',[['punts','i']],[RT],
 `{punts: (([.resultats_torneig[] | select(.ha_guanyat == true) | .punts] | add) // 0)}`,{punts:33});
ex('Qui ha guanyat alguna partida?',[['guanyadors','a']],[RT],
 `{guanyadors: ([.resultats_torneig[] | select(.ha_guanyat == true) | .jugador] | unique)}`,{guanyadors:['Arnau','Biel','Cristina','Dani']});
ex('Quins jocs es juguen el 6 de febrer?',[['jocs','a']],[CT],
 `{jocs: [.calendari_torneig[] | select(.data == "2027-02-06") | .joc]}`,{jocs:['Mario Kart','Street Fighter']});
ex('Quins dies juga el Dani?',[['dies','a']],[CT],
 `{dies: ([.calendari_torneig[] | select(any(.jugadors[]; ascii_downcase == "dani")) | .data] | unique)}`,{dies:['2027-01-30','2027-02-06']});
ex('Qui ha perdut al Mario Kart?',[['perdedors','a']],[RT],
 `{perdedors: [.resultats_torneig[] | select((.joc | ascii_downcase) == "mario kart" and .ha_guanyat == false) | .jugador]}`,{perdedors:['Cristina','Biel']});
ex('Qui ha fet més punts en una partida?',[['jugador','s'],['punts','i']],[RT],
 `.resultats_torneig | max_by(.punts) | {jugador: .jugador, punts: .punts}`,{jugador:'Arnau',punts:12});
ex("Quina va ser l'última partida que va guanyar l'Arnau?",[['joc','s'],['data','d']],[RT],
 `[.resultats_torneig[] | select((.jugador | ascii_downcase) == "arnau" and .ha_guanyat == true and .data <= "2027-01-29")] | max_by(.data) | {joc: .joc, data: .data}`,{joc:'FIFA',data:'2027-01-16'});
ex('Quan és el proper Street Fighter?',[['data','d']],[CT],
 `[.calendari_torneig[] | select((.joc | ascii_downcase) == "street fighter" and .data >= "2027-01-29")] | min_by(.data) | {data: .data}`,{data:'2027-02-03'});
ex('Què es juga demà?',[['jocs','a']],[CT],
 `{jocs: [.calendari_torneig[] | select(.data == "2027-01-30") | .joc]}`,{jocs:['Mario Kart','FIFA']});
ex('Qui ha guanyat avui?',[['guanyadors','a']],[RT],
 `{guanyadors: [.resultats_torneig[] | select(.data == "2027-01-29" and .ha_guanyat == true) | .jugador]}`,{guanyadors:['Biel']});
ex('Quants punts es van fer ahir?',[['punts','i']],[RT],
 `{punts: (([.resultats_torneig[] | select(.data == "2027-01-28") | .punts] | add) // 0)}`,{punts:21});
ex('Quantes partides hi ha la setmana que ve?',[['total','i']],[CT],
 `{total: ([.calendari_torneig[] | select(.data >= "2027-02-01" and .data <= "2027-02-07")] | length)}`,{total:3});
ex('Quantes victòries i quants punts té la Cristina?',[['victories','i'],['punts','i']],[RT],
 `{victories: ([.resultats_torneig[] | select((.jugador | ascii_downcase) == "cristina" and .ha_guanyat == true)] | length), punts: (([.resultats_torneig[] | select((.jugador | ascii_downcase) == "cristina") | .punts] | add) // 0)}`,{victories:1,punts:14});
ex("Quan i a quina hora és la propera partida de l'Arnau?",[['data','d'],['hora','s']],[CT],
 `[.calendari_torneig[] | select(any(.jugadors[]; ascii_downcase == "arnau") and .data >= "2027-01-29")] | min_by(.data) | {data: .data, hora: .hora}`,{data:'2027-01-30',hora:'17:00'});
ex('Quan és el proper partit dels Cracs i la propera partida del Dani?',[['partit_cracs','d'],['partida_dani','d']],[JL,CT],
 `{partit_cracs: ([.jornades_lliga[] | select(.data >= "2027-01-29" and ((.local | ascii_downcase | contains("cracs")) or (.visitant | ascii_downcase | contains("cracs"))))] | min_by(.data) | .data), partida_dani: ([.calendari_torneig[] | select(.data >= "2027-01-29" and any(.jugadors[]; ascii_downcase == "dani"))] | min_by(.data) | .data)}`,{partit_cracs:'2027-02-05',partida_dani:'2027-01-30'});
ex('Quin premi té el campió?',[['premi','s']],[],null,null);

// ---------- Tool 3
ex('Quants punts té la Penya Blaugrana?',[['punts','i']],[CL],
 `first(.classificacio_lliga[] | select((.equip | ascii_downcase) == "penya blaugrana")) | {punts: .punts}`,{punts:68});
ex('Qui porta el Racó del Gol?',[['entrenador','s']],[CL],
 `first(.classificacio_lliga[] | select((.equip | ascii_downcase) == "racó del gol")) | {entrenador: .entrenador}`,{entrenador:'Ferran'});
ex("Qui és l'estrella de l'equip de la Mireia?",[['estrella','s']],[CL],
 `first(.classificacio_lliga[] | select((.entrenador | ascii_downcase) == "mireia")) | {estrella: .jugador_estrella}`,{estrella:'Pedri'});
ex('Com va acabar el Cracs contra el Racó del Gol?',[['resultat','s']],[JL],
 `first(.jornades_lliga[] | select((.local | ascii_downcase | contains("cracs")) and (.visitant | ascii_downcase | contains("racó")))) | {resultat: .resultat}`,{resultat:'2-1'});
ex("Quantes victòries té l'Aleix?",[['victories','i']],[CL],
 `first(.classificacio_lliga[] | select((.entrenador | ascii_downcase) == "aleix")) | {victories: .victories}`,{victories:6});
ex('Quin dia juguen els Remolins contra els Cracs?',[['dia','d']],[JL],
 `first(.jornades_lliga[] | select((.local | ascii_downcase | contains("remolins")) and (.visitant | ascii_downcase | contains("cracs")))) | {dia: .data}`,{dia:'2027-02-12'});
ex('A quina jornada va jugar el Gol de Plaça contra el Racó?',[['jornada','i']],[JL],
 `first(.jornades_lliga[] | select((.local | ascii_downcase | contains("gol de plaça")) and (.visitant | ascii_downcase | contains("racó")))) | {jornada: .jornada}`,{jornada:18});
ex('Quants equips hi ha a la lliga?',[['total','i']],[CL],`{total: (.classificacio_lliga | length)}`,{total:8});
ex('Quants partits queden per jugar?',[['total','i']],[JL],
 `{total: ([.jornades_lliga[] | select(.resultat == "pendent")] | length)}`,{total:4});
ex('Quants equips tenen més de 60 punts?',[['total','i']],[CL],
 `{total: ([.classificacio_lliga[] | select(.punts > 60)] | length)}`,{total:3});
ex('Quants partits han jugat els Cracs?',[['total','i']],[JL],
 `{total: ([.jornades_lliga[] | select(.resultat != "pendent" and ((.local | ascii_downcase | contains("cracs")) or (.visitant | ascii_downcase | contains("cracs"))))] | length)}`,{total:2});
ex('Quants punts sumen tots els equips?',[['punts','i']],[CL],
 `{punts: (([.classificacio_lliga[] | .punts] | add) // 0)}`,{punts:446});
ex('Quants punts té de mitjana un equip?',[['mitjana','n']],[CL],
 `{mitjana: ([.classificacio_lliga[] | .punts] | add / length)}`,{mitjana:55.75});
ex("Quantes victòries sumen l'Oriol i la Mireia junts?",[['victories','i']],[CL],
 `{victories: (([.classificacio_lliga[] | select((.entrenador | ascii_downcase) == "oriol" or (.entrenador | ascii_downcase) == "mireia") | .victories] | add) // 0)}`,{victories:17});
ex('Quants punts sumen els equips que tenen menys de 5 victòries?',[['punts','i']],[CL],
 `{punts: (([.classificacio_lliga[] | select(.victories < 5) | .punts] | add) // 0)}`,{punts:129});
ex('Quins equips passen dels 60 punts?',[['equips','a']],[CL],
 `{equips: [.classificacio_lliga[] | select(.punts > 60) | .equip]}`,{equips:['Els Cracs','Penya Blaugrana','Racó del Gol']});
ex('Quins equips juguen a casa la jornada 20?',[['equips','a']],[JL],
 `{equips: [.jornades_lliga[] | select(.jornada == 20) | .local]}`,{equips:['Racó del Gol','Penya Blaugrana']});
ex('Quins entrenadors tenen menys de 5 victòries?',[['entrenadors','a']],[CL],
 `{entrenadors: [.classificacio_lliga[] | select(.victories < 5) | .entrenador]}`,{entrenadors:['Sílvia','Roger','Anna']});
ex('Quines estrelles tenen els equips amb 7 victòries o més?',[['estrelles','a']],[CL],
 `{estrelles: [.classificacio_lliga[] | select(.victories >= 7) | .jugador_estrella]}`,{estrelles:['Lewandowski','Pedri','Yamal']});
ex('Qui va primer?',[['equip','s'],['entrenador','s']],[CL],
 `.classificacio_lliga | max_by(.punts) | {equip: .equip, entrenador: .entrenador}`,{equip:'Els Cracs',entrenador:'Oriol'});
ex("Qui va l'últim a la lliga?",[['equip','s'],['entrenador','s']],[CL],
 `.classificacio_lliga | min_by(.punts) | {equip: .equip, entrenador: .entrenador}`,{equip:'Tots Fitxats',entrenador:'Anna'});
ex('Quan és el proper partit dels Cracs?',[['data','d']],[JL],
 `[.jornades_lliga[] | select(.data >= "2027-01-29" and ((.local | ascii_downcase | contains("cracs")) or (.visitant | ascii_downcase | contains("cracs"))))] | min_by(.data) | {data: .data}`,{data:'2027-02-05'});
ex('Quins resultats van sortir ahir?',[['resultats','a']],[JL],
 `{resultats: [.jornades_lliga[] | select(.data == "2027-01-28") | .resultat]}`,{resultats:['0-1','2-0']});
ex('Quants partits hi ha aquesta setmana?',[['total','i']],[JL],
 `{total: ([.jornades_lliga[] | select(.data >= "2027-01-25" and .data <= "2027-01-31")] | length)}`,{total:2});
ex('Quins equips juguen la setmana que ve?',[['equips','a']],[JL],
 `{equips: ([.jornades_lliga[] | select(.data >= "2027-02-01" and .data <= "2027-02-07") | [.local, .visitant]] | add)}`,{equips:['Racó del Gol','Els Cracs','Penya Blaugrana','Gol de Plaça']});
ex('Quants partits es van jugar la setmana passada?',[['total','i']],[JL],
 `{total: ([.jornades_lliga[] | select(.data >= "2027-01-18" and .data <= "2027-01-24")] | length)}`,{total:2});
ex("Quants punts i quantes victòries té l'Oriol?",[['punts','i'],['victories','i']],[CL],
 `first(.classificacio_lliga[] | select((.entrenador | ascii_downcase) == "oriol")) | {punts: .punts, victories: .victories}`,{punts:71,victories:9});
ex('Quin equip porta la Montse i quants punts té?',[['equip','s'],['punts','i']],[CL],
 `first(.classificacio_lliga[] | select((.entrenador | ascii_downcase) == "montse")) | {equip: .equip, punts: .punts}`,{equip:'Gol de Plaça',punts:55});
ex("Quin equip va primer a la lliga i qui va guanyar l'últim quiz?",[['primer','s'],['guanyador_quiz','s']],[CL,RQ],
 `{primer: (.classificacio_lliga | max_by(.punts) | .equip), guanyador_quiz: ([.resultats_quiz[] | select(.guanyador == true)] | max_by(.data) | .equip)}`,{primer:'Els Cracs',guanyador_quiz:'Quizzimodos'});
ex('Qui guanyarà la lliga?',[['equip','s']],[],null,null);

// ---------- Tool 4
ex('Quants punts va fer Quizzimodos el 26 de gener?',[['punts','i']],[RQ],
 `first(.resultats_quiz[] | select((.equip | ascii_downcase) == "quizzimodos" and .data == "2027-01-26")) | {punts: .punts}`,{punts:47});
ex('Qui és el capità dels Sabuts i Sabudes?',[['capita','s']],[RQ],
 `first(.resultats_quiz[] | select((.equip | ascii_downcase) == "sabuts i sabudes")) | {capita: .capita}`,{capita:'Gemma'});
ex('Qui va guanyar el quiz del 12 de gener?',[['equip','s']],[RQ],
 `first(.resultats_quiz[] | select(.data == "2027-01-12" and .guanyador == true)) | {equip: .equip}`,{equip:'Els Cervells'});
ex('On és el quiz de cinema?',[['lloc','s']],[PQ],
 `first(.propers_quiz[] | select(.tema | ascii_downcase | contains("cinema"))) | {lloc: .lloc}`,{lloc:'Bar Central'});
ex('Quant costa entrar al quiz de música?',[['preu','n']],[PQ],
 `first(.propers_quiz[] | select(.tema | ascii_downcase | contains("música"))) | {preu: .preu_euros}`,{preu:3});
ex('Qui jugava amb els Cervells el 12 de gener?',[['components','a']],[RQ],
 `first(.resultats_quiz[] | select((.equip | ascii_downcase) == "els cervells" and .data == "2027-01-12")) | {components: .components}`,{components:['Jaume','Eli','Pol','Sara']});
ex('A quina hora és el quiz del 16 de febrer?',[['hora','s']],[PQ],
 `first(.propers_quiz[] | select(.data == "2027-02-16")) | {hora: .hora}`,{hora:'21:30'});
ex('Quants quizzes tenim programats?',[['total','i']],[PQ],`{total: (.propers_quiz | length)}`,{total:6});
ex('Quantes vegades ha guanyat Quizzimodos?',[['victories','i']],[RQ],
 `{victories: ([.resultats_quiz[] | select((.equip | ascii_downcase) == "quizzimodos" and .guanyador == true)] | length)}`,{victories:2});
ex('Quants equips van jugar el 26 de gener?',[['total','i']],[RQ],
 `{total: ([.resultats_quiz[] | select(.data == "2027-01-26")] | length)}`,{total:3});
ex('Quants quizzes hi ha al Bar Central?',[['total','i']],[PQ],
 `{total: ([.propers_quiz[] | select((.lloc | ascii_downcase) == "bar central")] | length)}`,{total:3});
ex('Quants punts ha fet en total Els Cervells?',[['punts','i']],[RQ],
 `{punts: (([.resultats_quiz[] | select((.equip | ascii_downcase) == "els cervells") | .punts] | add) // 0)}`,{punts:127});
ex('Quants punts fan de mitjana els Sabuts i Sabudes?',[['mitjana','n']],[RQ],
 `{mitjana: ([.resultats_quiz[] | select((.equip | ascii_downcase) == "sabuts i sabudes") | .punts] | add / length)}`,{mitjana:38});
ex('Quant costaria anar a tots els quizzes de febrer?',[['euros','n']],[PQ],
 `{euros: (([.propers_quiz[] | select(.data >= "2027-02-01" and .data <= "2027-02-28") | .preu_euros] | add) // 0)}`,{euros:11});
ex('Quants punts de mitjana es van fer el 12 de gener?',[['mitjana','n']],[RQ],
 `{mitjana: ([.resultats_quiz[] | select(.data == "2027-01-12") | .punts] | add / length)}`,{mitjana:124/3});
ex('Quins quizzes costen 3 euros?',[['temes','a']],[PQ],
 `{temes: [.propers_quiz[] | select(.preu_euros == 3) | .tema]}`,{temes:['Cinema','Música','Esports']});
ex('Quins temes hi ha al Cafè del Mig?',[['temes','a']],[PQ],
 `{temes: [.propers_quiz[] | select(.lloc | ascii_downcase | contains("cafè del mig")) | .tema]}`,{temes:['Història de Catalunya','Geografia']});
ex('Quins equips han passat dels 42 punts?',[['equips','a']],[RQ],
 `{equips: ([.resultats_quiz[] | select(.punts > 42) | .equip] | unique)}`,{equips:['Els Cervells','Quizzimodos']});
ex('Quins capitans han guanyat alguna nit?',[['capitans','a']],[RQ],
 `{capitans: ([.resultats_quiz[] | select(.guanyador == true) | .capita] | unique)}`,{capitans:['Jaume','Rita']});
ex('Qui ha fet la millor puntuació?',[['equip','s'],['punts','i']],[RQ],
 `.resultats_quiz | max_by(.punts) | {equip: .equip, punts: .punts}`,{equip:'Quizzimodos',punts:47});
ex('Quin és el proper quiz?',[['tema','s'],['data','d']],[PQ],
 `[.propers_quiz[] | select(.data >= "2027-01-29")] | min_by(.data) | {tema: .tema, data: .data}`,{tema:'Cinema',data:'2027-01-30'});
ex('Quan van guanyar per última vegada Els Cervells?',[['data','d']],[RQ],
 `[.resultats_quiz[] | select((.equip | ascii_downcase) == "els cervells" and .guanyador == true)] | max_by(.data) | {data: .data}`,{data:'2027-01-12'});
ex('Què toca demà?',[['tema','s'],['hora','s']],[PQ],
 `first(.propers_quiz[] | select(.data == "2027-01-30")) | {tema: .tema, hora: .hora}`,{tema:'Cinema',hora:'21:00'});
ex('Quants equips van jugar ahir?',[['total','i']],[RQ],
 `{total: ([.resultats_quiz[] | select(.data == "2027-01-28")] | length)}`,{total:1});
ex('Quin tema hi ha la setmana que ve?',[['temes','a']],[PQ],
 `{temes: [.propers_quiz[] | select(.data >= "2027-02-01" and .data <= "2027-02-07") | .tema]}`,{temes:['Història de Catalunya']});
ex("Quants punts s'han fet aquesta setmana?",[['punts','i']],[RQ],
 `{punts: (([.resultats_quiz[] | select(.data >= "2027-01-25" and .data <= "2027-01-31") | .punts] | add) // 0)}`,{punts:164});
ex('Quin tema hi ha el 9 de febrer i quant costa?',[['tema','s'],['preu','n']],[PQ],
 `first(.propers_quiz[] | select(.data == "2027-02-09")) | {tema: .tema, preu: .preu_euros}`,{tema:'Música',preu:3});
ex('Qui és el capità de Quizzimodos i quants punts han fet en total?',[['capita','s'],['punts','i']],[RQ],
 `{capita: (first(.resultats_quiz[] | select((.equip | ascii_downcase) == "quizzimodos")) | .capita), punts: (([.resultats_quiz[] | select((.equip | ascii_downcase) == "quizzimodos") | .punts] | add) // 0)}`,{capita:'Rita',punts:131});
ex('Quin tema té el quiz de demà i quin capítol toca a rol?',[['tema','s'],['capitol','s']],[PQ,SR],
 `{tema: (first(.propers_quiz[] | select(.data == "2027-01-30")) | .tema), capitol: (first(.sessions_rol[] | select(.data == "2027-01-30")) | .capitol)}`,{tema:'Cinema',capitol:'El drac del Montseny'});
ex('Quantes preguntes va fallar la Rita?',[['preguntes_fallades','i']],[],null,null);

// ---------- Tool 5
ex('Com es diu la sessió del 13 de gener?',[['capitol','s']],[SR],
 `first(.sessions_rol[] | select(.data == "2027-01-13")) | {capitol: .capitol}`,{capitol:'La torre del bruixot'});
ex('Quantes hores dura la sessió del drac?',[['hores','n']],[SR],
 `first(.sessions_rol[] | select(.capitol | ascii_downcase | contains("drac"))) | {hores: .durada_hores}`,{hores:4});
ex('Qui fa de màster el 20 de gener?',[['master','s']],[SR],
 `first(.sessions_rol[] | select(.data == "2027-01-20")) | {master: .qui_dirigeix}`,{master:'Júlia'});
ex("Quin nivell té l'Elric?",[['nivell','i']],[PR],
 `first(.personatges_rol[] | select((.nom | ascii_downcase) == "elric")) | {nivell: .nivell}`,{nivell:5});
ex('Quina classe és la Tuixa?',[['classe','s']],[PR],
 `first(.personatges_rol[] | select((.nom | ascii_downcase) == "tuixa")) | {classe: .classe}`,{classe:'lladre'});
ex('Qui vindrà a la sessió del 6 de febrer?',[['assistents','a']],[SR],
 `first(.sessions_rol[] | select(.data == "2027-02-06")) | {assistents: .assistents}`,{assistents:['Júlia','Ivan','Nil','Berta']});
ex('De qui és el personatge Nyx?',[['jugador','s']],[PR],
 `first(.personatges_rol[] | select((.nom | ascii_downcase) == "nyx")) | {jugador: .jugador}`,{jugador:'Berta'});
ex('Quantes sessions hi ha programades?',[['total','i']],[SR],`{total: (.sessions_rol | length)}`,{total:9});
ex('Quantes sessions ha dirigit la Júlia?',[['total','i']],[SR],
 `{total: ([.sessions_rol[] | select((.qui_dirigeix | ascii_downcase) == "júlia")] | length)}`,{total:2});
ex('Quants personatges estan vius?',[['total','i']],[PR],
 `{total: ([.personatges_rol[] | select(.esta_viu == true)] | length)}`,{total:4});
ex('Quantes sessions tenen pizza?',[['total','i']],[SR],
 `{total: ([.sessions_rol[] | select(.hi_ha_pizza == true)] | length)}`,{total:5});
ex('Quantes hores hem jugat fins ara?',[['hores','n']],[SR],
 `{hores: (([.sessions_rol[] | select(.data <= "2027-01-29") | .durada_hores] | add) // 0)}`,{hores:19});
ex('Quantes hores dura de mitjana una sessió?',[['mitjana','n']],[SR],
 `{mitjana: ([.sessions_rol[] | .durada_hores] | add / length)}`,{mitjana:34.5/9});
ex("Quants nivells sumen els personatges de l'Ivan?",[['nivells','i']],[PR],
 `{nivells: (([.personatges_rol[] | select((.jugador | ascii_downcase) == "ivan") | .nivell] | add) // 0)}`,{nivells:8});
ex('Quin nivell mitjà tenen els personatges vius?',[['mitjana','n']],[PR],
 `{mitjana: ([.personatges_rol[] | select(.esta_viu == true) | .nivell] | add / length)}`,{mitjana:4.75});
ex('Quines sessions tenen pizza?',[['capitols','a']],[SR],
 `{capitols: [.sessions_rol[] | select(.hi_ha_pizza == true) | .capitol]}`,{capitols:['El pont trencat','La torre del bruixot','La nit dels llops','Els pous de Gelida','La corona perduda']});
ex('Quins personatges han mort?',[['personatges','a']],[PR],
 `{personatges: [.personatges_rol[] | select(.esta_viu == false) | .nom]}`,{personatges:['Gorka','Nyx','Aldric']});
ex('Quins personatges porta la Berta?',[['personatges','a']],[PR],
 `{personatges: [.personatges_rol[] | select((.jugador | ascii_downcase) == "berta") | .nom]}`,{personatges:['Mossèn Tomàs','Nyx']});
ex('Quins dies dirigeix la Júlia?',[['dies','a']],[SR],
 `{dies: [.sessions_rol[] | select((.qui_dirigeix | ascii_downcase) == "júlia") | .data]}`,{dies:['2027-01-20','2027-02-13']});
ex('Quina és la sessió més llarga?',[['capitol','s'],['hores','n']],[SR],
 `.sessions_rol | max_by(.durada_hores) | {capitol: .capitol, hores: .durada_hores}`,{capitol:'La corona perduda',hores:5});
ex('Quina és la propera sessió?',[['capitol','s'],['data','d']],[SR],
 `[.sessions_rol[] | select(.data >= "2027-01-29")] | min_by(.data) | {capitol: .capitol, data: .data}`,{capitol:'El drac del Montseny',data:'2027-01-30'});
ex("Quina va ser l'última sessió que va dirigir la Júlia?",[['capitol','s'],['data','d']],[SR],
 `[.sessions_rol[] | select((.qui_dirigeix | ascii_downcase) == "júlia" and .data <= "2027-01-29")] | max_by(.data) | {capitol: .capitol, data: .data}`,{capitol:'El mercat de Vic',data:'2027-01-20'});
ex('Hi ha sessió demà?',[['hi_ha_sessio','b']],[SR],
 `{hi_ha_sessio: ([.sessions_rol[] | select(.data == "2027-01-30")] | length > 0)}`,{hi_ha_sessio:true});
ex('Quantes hores vam jugar la setmana passada?',[['hores','n']],[SR],
 `{hores: (([.sessions_rol[] | select(.data >= "2027-01-18" and .data <= "2027-01-24") | .durada_hores] | add) // 0)}`,{hores:3});
ex('Quina sessió hi ha la setmana que ve?',[['capitols','a']],[SR],
 `{capitols: [.sessions_rol[] | select(.data >= "2027-02-01" and .data <= "2027-02-07") | .capitol]}`,{capitols:['Els pous de Gelida']});
ex('Quines sessions hi ha aquest mes?',[['capitols','a']],[SR],
 `{capitols: [.sessions_rol[] | select(.data >= "2027-01-01" and .data <= "2027-01-31") | .capitol]}`,{capitols:["Les mines d'Olèrdola",'La torre del bruixot','El mercat de Vic','La nit dels llops','El drac del Montseny']});
ex('Quina classe i quin nivell té la Brunilda?',[['classe','s'],['nivell','i']],[PR],
 `first(.personatges_rol[] | select((.nom | ascii_downcase) == "brunilda")) | {classe: .classe, nivell: .nivell}`,{classe:'guerrera',nivell:5});
ex('Quantes sessions tenen pizza i quantes hores sumen?',[['sessions','i'],['hores','n']],[SR],
 `{sessions: ([.sessions_rol[] | select(.hi_ha_pizza == true)] | length), hores: (([.sessions_rol[] | select(.hi_ha_pizza == true) | .durada_hores] | add) // 0)}`,{sessions:5,hores:20.5});
ex("Quantes hores de rol hem fet aquest mes i quants puzles s'han deixat?",[['hores_rol','n'],['puzles_deixats','i']],[SR,IP],
 `{hores_rol: (([.sessions_rol[] | select(.data >= "2027-01-01" and .data <= "2027-01-29") | .durada_hores] | add) // 0), puzles_deixats: ([.intercanvis_puzles[] | select(.data >= "2027-01-01" and .data <= "2027-01-29")] | length)}`,{hores_rol:15,puzles_deixats:7});
ex('Quanta experiència té la Brunilda?',[['experiencia','i']],[],null,null);

// ---------- Tool 6
ex('Quantes peces té el puzle de la Boqueria?',[['peces','i']],[PI],
 `first(.puzles_intercanvi[] | select(.puzle | ascii_downcase | contains("boqueria"))) | {peces: .peces}`,{peces:750});
ex('Qui té ara el mapa del món?',[['qui','s']],[PI],
 `first(.puzles_intercanvi[] | select(.puzle | ascii_downcase | contains("mapa"))) | {qui: .qui_el_te}`,{qui:'Quim'});
ex('Quan s\'ha de tornar el puzle dels ocells?',[['data','d']],[IP],
 `first(.intercanvis_puzles[] | select(.puzle | ascii_downcase | contains("ocells"))) | {data: .retorn_previst}`,{data:'2027-02-06'});
ex('De quin tema és la Casa Batlló?',[['tema','s']],[PI],
 `first(.puzles_intercanvi[] | select(.puzle | ascii_downcase | contains("batlló"))) | {tema: .tema}`,{tema:'monuments'});
ex('A qui va deixar la Carme el puzle de Montserrat?',[['qui','s']],[IP],
 `first(.intercanvis_puzles[] | select(.puzle | ascii_downcase | contains("montserrat"))) | {qui: .qui_el_rep}`,{qui:'Pilar'});
ex('Està disponible el de Barcelona de nit?',[['disponible','b']],[PI],
 `first(.puzles_intercanvi[] | select(.puzle | ascii_downcase | contains("barcelona de nit"))) | {disponible: (.estat == "disponible")}`,{disponible:false});
ex('Quan va deixar la Pilar el puzle dels gats?',[['data','d']],[IP],
 `first(.intercanvis_puzles[] | select(.puzle | ascii_downcase | contains("gats"))) | {data: .data}`,{data:'2026-12-26'});
ex("Quants puzles hi ha a l'intercanvi?",[['total','i']],[PI],`{total: (.puzles_intercanvi | length)}`,{total:8});
ex('Quants puzles estan prestats?',[['total','i']],[PI],
 `{total: ([.puzles_intercanvi[] | select(.estat == "prestat")] | length)}`,{total:5});
ex('Quants puzles té ara la Teresa?',[['total','i']],[PI],
 `{total: ([.puzles_intercanvi[] | select((.qui_el_te | ascii_downcase) == "teresa")] | length)}`,{total:3});
ex('Quants puzles de 1000 peces hi ha?',[['total','i']],[PI],
 `{total: ([.puzles_intercanvi[] | select(.peces == 1000)] | length)}`,{total:3});
ex('Quantes peces hi ha entre tots els puzles?',[['peces','i']],[PI],
 `{peces: (([.puzles_intercanvi[] | .peces] | add) // 0)}`,{peces:8250});
ex('Quantes peces té de mitjana un puzle?',[['mitjana','n']],[PI],
 `{mitjana: ([.puzles_intercanvi[] | .peces] | add / length)}`,{mitjana:1031.25});
ex('Quantes peces sumen els puzles que té la Teresa?',[['peces','i']],[PI],
 `{peces: (([.puzles_intercanvi[] | select((.qui_el_te | ascii_downcase) == "teresa") | .peces] | add) // 0)}`,{peces:2250});
ex('Quantes peces de mitjana tenen els puzles disponibles?',[['mitjana','n']],[PI],
 `{mitjana: ([.puzles_intercanvi[] | select(.estat == "disponible") | .peces] | add / length)}`,{mitjana:2500/3});
ex("Quins puzles són d'animals?",[['puzles','a']],[PI],
 `{puzles: [.puzles_intercanvi[] | select((.tema | ascii_downcase) == "animals") | .puzle]}`,{puzles:['Gats de Gràcia','Ocells del Delta']});
ex('Quins puzles estan disponibles?',[['puzles','a']],[PI],
 `{puzles: [.puzles_intercanvi[] | select(.estat == "disponible") | .puzle]}`,{puzles:['Sagrada Família','Gats de Gràcia','Casa Batlló']});
ex('Què té en préstec el Quim?',[['puzles','a']],[PI],
 `{puzles: [.puzles_intercanvi[] | select((.qui_el_te | ascii_downcase) == "quim" and .estat == "prestat") | .puzle]}`,{puzles:['Mapa del món','Barcelona de nit']});
ex('Quins puzles ha rebut la Teresa?',[['puzles','a']],[IP],
 `{puzles: [.intercanvis_puzles[] | select((.qui_el_rep | ascii_downcase) == "teresa") | .puzle]}`,{puzles:['Gats de Gràcia','Ocells del Delta','Mercat de la Boqueria']});
ex('Quin és el puzle amb més peces?',[['puzle','s'],['peces','i']],[PI],
 `.puzles_intercanvi | max_by(.peces) | {puzle: .puzle, peces: .peces}`,{puzle:'Mapa del món',peces:2000});
ex("Quin va ser l'últim puzle que es va deixar?",[['puzle','s'],['qui_el_rep','s']],[IP],
 `[.intercanvis_puzles[] | select(.data <= "2027-01-29")] | max_by(.data) | {puzle: .puzle, qui_el_rep: .qui_el_rep}`,{puzle:'Mercat de la Boqueria',qui_el_rep:'Teresa'});
ex("Quin és el proper puzle que s'ha de tornar?",[['puzle','s'],['data','d']],[IP],
 `[.intercanvis_puzles[] | select(.retornat == false and .retorn_previst >= "2027-01-29")] | min_by(.retorn_previst) | {puzle: .puzle, data: .retorn_previst}`,{puzle:'Barcelona de nit',data:'2027-02-02'});
ex("Quin puzle s'ha deixat avui?",[['puzle','s']],[IP],
 `first(.intercanvis_puzles[] | select(.data == "2027-01-29")) | {puzle: .puzle}`,{puzle:'Mercat de la Boqueria'});
ex("Quins puzles s'han de tornar la setmana que ve?",[['puzles','a']],[IP],
 `{puzles: [.intercanvis_puzles[] | select(.retornat == false and .retorn_previst >= "2027-02-01" and .retorn_previst <= "2027-02-07") | .puzle]}`,{puzles:['Barcelona de nit','Ocells del Delta']});
ex('Quants puzles es van deixar la setmana passada?',[['total','i']],[IP],
 `{total: ([.intercanvis_puzles[] | select(.data >= "2027-01-18" and .data <= "2027-01-24")] | length)}`,{total:2});
ex('Quants préstecs hi ha hagut aquest mes?',[['total','i']],[IP],
 `{total: ([.intercanvis_puzles[] | select(.data >= "2027-01-01" and .data <= "2027-01-31")] | length)}`,{total:7});
ex('Quants puzles tenim i quantes peces sumen?',[['total','i'],['peces','i']],[PI],
 `{total: (.puzles_intercanvi | length), peces: (([.puzles_intercanvi[] | .peces] | add) // 0)}`,{total:8,peces:8250});
ex("Qui té el puzle del Delta i quan l'ha de tornar?",[['qui','s'],['data','d']],[IP],
 `first(.intercanvis_puzles[] | select(.puzle | ascii_downcase | contains("delta"))) | {qui: .qui_el_rep, data: .retorn_previst}`,{qui:'Teresa',data:'2027-02-06'});
ex("Quin joc toca avui i quin puzle s'ha deixat avui?",[['joc','s'],['puzle','s']],[NJ,IP],
 `{joc: (first(.nits_de_joc[] | select(.data == "2027-01-29")) | .joc), puzle: (first(.intercanvis_puzles[] | select(.data == "2027-01-29")) | .puzle)}`,{joc:'Carcassonne',puzle:'Mercat de la Boqueria'});
ex('Quant val el puzle de la Sagrada Família?',[['euros','n']],[],null,null);

// ---------- verify
function sameJSON(a,b){
  if (typeof a==='number'&&typeof b==='number') return Math.abs(a-b)<1e-9;
  if (Array.isArray(a)&&Array.isArray(b)) return a.length===b.length && a.every((x,i)=>sameJSON(x,b[i]));
  if (a&&b&&typeof a==='object'&&typeof b==='object'){const ka=Object.keys(a),kb=Object.keys(b);return ka.length===kb.length&&ka.every(k=>sameJSON(a[k],b[k]));}
  return a===b;
}
function typeOk(v,t){
  switch(t){case 's':case 'd':return typeof v==='string';case 'n':return typeof v==='number';case 'i':return Number.isInteger(v);
    case 'b':return typeof v==='boolean';case 'a':return Array.isArray(v)&&v.every(x=>typeof x==='string');}
}
const kept=[]; let dropped=0;
for (const e of examples){
  let ok=true, why='';
  if (e.filter===null){ if(e.queries.length) {ok=false;why='unanswerable with queries';} }
  else {
    const input={}; for (const q of e.queries) input[q]=data[q];
    const r=spawnSync('jq',['-c',e.filter],{input:JSON.stringify(input),encoding:'utf8'});
    if (r.status!==0){ok=false;why='jq error '+r.stderr;}
    else {
      let out; try{out=JSON.parse(r.stdout);}catch(x){ok=false;why='bad output '+r.stdout;}
      if (ok){
        const keys=Object.keys(e._t);
        if (!out||typeof out!=='object'||Array.isArray(out)||Object.keys(out).sort().join()!==keys.slice().sort().join()) {ok=false;why='keys '+r.stdout;}
        else for (const k of keys){ if(out[k]===null||!typeOk(out[k],e._t[k])){ok=false;why='type '+k+' '+r.stdout;} }
        if (ok && e.expect!==null && !sameJSON(out,e.expect)){ok=false;why='MISMATCH '+r.stdout+' expected '+JSON.stringify(e.expect);}
        if (ok) e._out=r.stdout.trim();
      }
    }
  }
  if (ok) kept.push(e); else {dropped++; console.log('DROP',e.question,why);}
}
// bounds on filter constructs
const banned=/\b(reduce|def|now|test|match|sub|gsub|todate|fromdate|tostring|keys|to_entries|group_by|limit|if|as)\b|\$/;
for (const e of kept) if (e.filter && banned.test(e.filter.replace(/"[^"]*"/g,'""'))) console.log('BANNED?',e.question);

const out={date:DATE,
 tools: tools.map(([name,qs])=>({name,queries:qs.map(q=>({name:q,description:descriptions[q],records:data[q]}))})),
 examples: kept.map(e=>({question:e.question,schema:e.schema,queries:e.queries,filter:e.filter}))};
fs.writeFileSync(__dirname+'/t12.json',JSON.stringify(out,null,1));
console.log('kept',kept.length,'dropped',dropped);
