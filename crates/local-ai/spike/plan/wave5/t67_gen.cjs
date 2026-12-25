const fs=require('fs'),cp=require('child_process');
const rng=(a,b)=>`.data >= "${a}" and .data <= "${b}"`;
const eq=(f,v)=>`(.${f} | ascii_downcase) == "${v}"`;
const sel=(q,c)=>c?`.${q}[] | select(${c})`:`.${q}[]`;
const F={
 cnt:(q,k,c)=>c?`{${k}: ([${sel(q,c)}] | length)}`:`{${k}: (.${q} | length)}`,
 sum:(q,k,f,c)=>`{${k}: (([${sel(q,c)} | .${f}] | add) // 0)}`,
 avg:(q,k,f,c)=>`{${k}: ([${sel(q,c)} | .${f}] | add / length)}`,
 lst:(q,k,f,c)=>`{${k}: [${sel(q,c)} | .${f}]}`,
 ext:(q,k,f,g,c,fn)=>c?`[${sel(q,c)}] | ${fn}(.${g}) | {${k}: .${f}}`:`.${q} | ${fn}(.${g}) | {${k}: .${f}}`,
 yn:(q,k,c)=>`{${k}: (([${sel(q,c)}] | length) > 0)}`,
};
const T={integer:{type:'integer'},number:{type:'number'},string:{type:'string'},date:{type:'string',description:'AAAA-MM-DD'},boolean:{type:'boolean'},array:{type:'array',items:{type:'string'}}};
const queries={}, ex=[];
const add=(q,set,kind,question,k,typ,filter)=>ex.push({q,set,kind,question,k,typ,filter});
const R=(keys,rows)=>rows.map(r=>Object.fromEntries(keys.map((k,i)=>[k,r[i]])));

// 1 bar
let q='torns_barra';
queries[q]={tool:'Barra de la festa major',description:'Torns de barra de la festa major: voluntari, data, hores treballades, begudes servides, propines en euros i si era nit de concert.',
 records:R(['voluntari','data','hores','begudes_servides','propines','concert'],[
 ['Marta','2026-07-24',4,120,18.5,true],['Pau','2026-07-24',5,150,22,true],['Marta','2026-07-31',3,80,9.5,false],['Jordi','2026-08-01',6,210,35,true],['Pau','2026-08-02',4,95,12,false],['Laia','2026-08-07',5,180,27.5,true],['Marta','2026-08-08',6,230,41,true],['Jordi','2026-08-09',3,70,8,false],['Laia','2026-08-10',4,110,15,false],['Pau','2026-08-11',5,165,24.5,true],['Laia','2026-08-11',3,60,6,false]])};
let A='all',B='marta',C='concert',D='setmana',E='passada',G='sense';
add(q,A,'count','Quants torns de barra hem fet en total aquesta festa?','torns','integer',F.cnt(q,'torns'));
add(q,A,'sum','Quantes hores hem fet a la barra entre tots?','hores_totals','number',F.sum(q,'hores_totals','hores'));
add(q,A,'sum','quantes begudes hem servit en total??','begudes_totals','number',F.sum(q,'begudes_totals','begudes_servides'));
add(q,A,'sum','Quants euros de propina hem recollit?','propines_totals','number',F.sum(q,'propines_totals','propines'));
add(q,A,'avg','De mitjana, quantes begudes serveix cada torn?','begudes_per_torn','number',F.avg(q,'begudes_per_torn','begudes_servides'));
add(q,A,'max','Qui va servir més begudes en un sol torn?','voluntari','string',F.ext(q,'voluntari','voluntari','begudes_servides',null,'max_by'));
add(q,B,'count','Quantes vegades ha estat la Marta a la barra?','torns','integer',F.cnt(q,'torns',eq('voluntari','marta')));
add(q,B,'sum','Quantes hores ha treballat la Marta a la barra?','hores','number',F.sum(q,'hores','hores',eq('voluntari','marta')));
add(q,B,'sum','Quants euros de propina ha aconseguit la Marta?','propines','number',F.sum(q,'propines','propines',eq('voluntari','marta')));
add(q,B,'avg','Per terme mitjà, quantes hores dura un torn de la Marta?','hores_per_torn','number',F.avg(q,'hores_per_torn','hores',eq('voluntari','marta')));
add(q,B,'list','Quins dies ha fet torn la Marta?','dies','array',F.lst(q,'dies','data',eq('voluntari','marta')));
add(q,C,'count','Quants torns hi ha hagut les nits de concert?','torns','integer',F.cnt(q,'torns','.concert'));
add(q,C,'sum','Quantes copes vam servir les nits de concert?','begudes','number',F.sum(q,'begudes','begudes_servides','.concert'));
add(q,C,'sum','Quant vam treure de propina en nits de concert?','propines','number',F.sum(q,'propines','propines','.concert'));
add(q,C,'yesno','Hi ha hagut algun torn de concert de menys de 5 hores?','hi_ha','boolean',F.yn(q,'hi_ha','.concert and .hores < 5'));
add(q,D,'count','Quants torns tenim aquesta setmana?','torns','integer',F.cnt(q,'torns',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quantes hores de barra portem aquesta setmana?','hores','number',F.sum(q,'hores','hores',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','quanta propina hem fet aquesta setmana','propines','number',F.sum(q,'propines','propines',rng('2026-08-10','2026-08-16')));
add(q,E,'count','Quants torns vam fer la setmana passada?','torns','integer',F.cnt(q,'torns',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quantes begudes vam servir la setmana passada?','begudes','number',F.sum(q,'begudes','begudes_servides',rng('2026-08-03','2026-08-09')));
add(q,G,'count','Quants torns sense concert hem fet?','torns','integer',F.cnt(q,'torns','(.concert | not)'));
add(q,G,'sum','Quantes begudes hem servit els dies sense concert?','begudes','number',F.sum(q,'begudes','begudes_servides','(.concert | not)'));

// 2 vela
q='sortides_vela';
queries[q]={tool:'Club de vela',description:'Sortides en veler del club: patró, data, milles nàutiques navegades, nombre de tripulants, hores de navegació i si hi havia vent fort.',
 records:R(['patro','data','milles_nautiques','tripulants','hores','vent_fort'],[
 ['Anna','2026-07-18',12,4,3.5,false],['Anna','2026-07-25',20,5,5,true],['Biel','2026-07-26',8,3,2.5,false],['Biel','2026-08-01',25,6,6,true],['Carme','2026-08-02',15,4,4,false],['Anna','2026-08-05',10,3,3,false],['Carme','2026-08-08',30,5,7.5,true],['Biel','2026-08-09',14,4,3.5,false],['Anna','2026-08-11',18,4,5,true],['Carme','2026-08-11',6,2,1.5,false]])};
add(q,A,'count','Quantes sortides hem fet amb el club?','sortides','integer',F.cnt(q,'sortides'));
add(q,A,'sum','Quantes milles nàutiques portem navegades?','milles','number',F.sum(q,'milles','milles_nautiques'));
add(q,A,'sum','Quantes hores hem passat navegant?','hores','number',F.sum(q,'hores','hores'));
add(q,A,'avg','Quanta gent puja de mitjana a cada sortida?','tripulants_per_sortida','number',F.avg(q,'tripulants_per_sortida','tripulants'));
add(q,A,'max','Qui era el patró de la sortida més llarga en milles?','patro','string',F.ext(q,'patro','patro','milles_nautiques',null,'max_by'));
add(q,B,'count','Quantes sortides ha fet l\'Anna de patrona?','sortides','integer',F.cnt(q,'sortides',eq('patro','anna')));
add(q,B,'sum','Quantes milles ha navegat l\'Anna?','milles','number',F.sum(q,'milles','milles_nautiques',eq('patro','anna')));
add(q,B,'sum','quantes hores ha navegat l anna','hores','number',F.sum(q,'hores','hores',eq('patro','anna')));
add(q,B,'list','Quins dies ha sortit l\'Anna?','dies','array',F.lst(q,'dies','data',eq('patro','anna')));
add(q,C,'count','Quants cops hem sortit amb vent fort?','vegades','integer',F.cnt(q,'vegades','.vent_fort'));
add(q,C,'sum','Quantes milles hem fet amb vent fort?','milles','number',F.sum(q,'milles','milles_nautiques','.vent_fort'));
add(q,C,'avg','Quant duren de mitjana les sortides amb vent fort?','hores_per_sortida','number',F.avg(q,'hores_per_sortida','hores','.vent_fort'));
add(q,C,'yesno','Hem sortit mai amb vent fort amb més de 5 tripulants?','hi_ha','boolean',F.yn(q,'hi_ha','.vent_fort and .tripulants > 5'));
add(q,D,'count','Quantes sortides hi ha hagut aquesta setmana?','sortides','integer',F.cnt(q,'sortides',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quantes milles hem fet aquesta setmana?','milles','number',F.sum(q,'milles','milles_nautiques',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quantes hores portem navegades aquesta setmana?','hores','number',F.sum(q,'hores','hores',rng('2026-08-10','2026-08-16')));
add(q,E,'count','Quantes sortides vam fer al juliol?','sortides','integer',F.cnt(q,'sortides',rng('2026-07-01','2026-07-31')));
add(q,E,'sum','Quantes milles vam navegar al juliol?','milles','number',F.sum(q,'milles','milles_nautiques',rng('2026-07-01','2026-07-31')));
add(q,E,'sum','Quantes hores vam navegar al juliol?','hores','number',F.sum(q,'hores','hores',rng('2026-07-01','2026-07-31')));
add(q,G,'count','Quantes sortides ha liderat la Carme?','sortides','integer',F.cnt(q,'sortides',eq('patro','carme')));
add(q,G,'sum','Quantes milles ha fet la Carme com a patrona?','milles','number',F.sum(q,'milles','milles_nautiques',eq('patro','carme')));
add(q,G,'max','Quin dia va fer la Carme la sortida més llarga en hores?','dia','date',F.ext(q,'dia','data','hores',eq('patro','carme'),'max_by'));

// 3 melmelada
q='lots_melmelada';
queries[q]={tool:'Dietari de melmelades',description:'Lots de melmelada cuits: fruita, data, pots omplerts, quilos de fruita, quilos de sucre i si el lot s\'ha regalat.',
 records:R(['fruita','data','pots','quilos_fruita','quilos_sucre','regalat'],[
 ['maduixa','2026-07-05',14,6,3,false],['albercoc','2026-07-12',10,5,2.5,true],['maduixa','2026-07-19',8,4,2,false],['préssec','2026-07-26',12,6,3.5,false],['figa','2026-08-01',9,4.5,2,true],['albercoc','2026-08-03',16,8,4,false],['figa','2026-08-07',7,3,1.5,false],['préssec','2026-08-09',11,5.5,3,true],['figa','2026-08-11',13,6.5,3.5,false],['albercoc','2026-08-12',6,3,1.5,false]])};
add(q,A,'count','Quants lots de melmelada hem fet?','lots','integer',F.cnt(q,'lots'));
add(q,A,'sum','Quants pots hem omplert en total?','pots','number',F.sum(q,'pots','pots'));
add(q,A,'sum','Quants quilos de fruita hem cuit?','quilos_fruita','number',F.sum(q,'quilos_fruita','quilos_fruita'));
add(q,A,'sum','Quant sucre hem gastat en total?','quilos_sucre','number',F.sum(q,'quilos_sucre','quilos_sucre'));
add(q,A,'avg','Quants pots surten de mitjana per lot?','pots_per_lot','number',F.avg(q,'pots_per_lot','pots'));
add(q,B,'count','Quantes vegades hem fet melmelada de figa?','vegades','integer',F.cnt(q,'vegades',eq('fruita','figa')));
add(q,B,'sum','Quants pots de figa tenim?','pots','number',F.sum(q,'pots','pots',eq('fruita','figa')));
add(q,B,'sum','quants quilos de figues hem cuit','quilos_fruita','number',F.sum(q,'quilos_fruita','quilos_fruita',eq('fruita','figa')));
add(q,B,'sum','Quant sucre hem posat a les melmelades de figa?','quilos_sucre','number',F.sum(q,'quilos_sucre','quilos_sucre',eq('fruita','figa')));
add(q,B,'list','Quins dies hem fet la de figa?','dies','array',F.lst(q,'dies','data',eq('fruita','figa')));
add(q,C,'count','Quants lots hem regalat?','lots','integer',F.cnt(q,'lots','.regalat'));
add(q,C,'sum','Quants pots hem regalat?','pots','number',F.sum(q,'pots','pots','.regalat'));
add(q,C,'yesno','Hem regalat algun lot de més de 10 pots?','hi_ha','boolean',F.yn(q,'hi_ha','.regalat and .pots > 10'));
add(q,D,'count','Quants lots hem fet aquesta setmana?','lots','integer',F.cnt(q,'lots',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quants pots hem fet aquesta setmana?','pots','number',F.sum(q,'pots','pots',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quant sucre hem gastat aquesta setmana?','quilos_sucre','number',F.sum(q,'quilos_sucre','quilos_sucre',rng('2026-08-10','2026-08-16')));
add(q,E,'count','Quants lots vam cuinar la setmana passada?','lots','integer',F.cnt(q,'lots',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants pots vam omplir la setmana passada?','pots','number',F.sum(q,'pots','pots',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants quilos de fruita vam fer servir la setmana passada?','quilos_fruita','number',F.sum(q,'quilos_fruita','quilos_fruita',rng('2026-08-03','2026-08-09')));
add(q,G,'count','Quantes tandes d\'albercoc hem fet?','tandes','integer',F.cnt(q,'tandes',eq('fruita','albercoc')));
add(q,G,'sum','Quants pots d\'albercoc hem fet?','pots','number',F.sum(q,'pots','pots',eq('fruita','albercoc')));
add(q,G,'sum','Quants quilos d\'albercocs hem cuit?','quilos_fruita','number',F.sum(q,'quilos_fruita','quilos_fruita',eq('fruita','albercoc')));
add(q,G,'max','Quin dia l\'albercoc va donar més pots?','dia','date',F.ext(q,'dia','data','pots',eq('fruita','albercoc'),'max_by'));

// 4 medicines
q='compres_medicines';
queries[q]={tool:'Medicines de l\'àvia',description:'Compres de medicines de l\'àvia: medicament, farmàcia, data, caixes comprades, euros pagats i si portava recepta.',
 records:R(['medicament','farmacia','data','caixes','euros','recepta'],[
 ['omeprazol','Farmacia Mar','2026-07-08',2,4.4,true],['paracetamol','Farmacia Pla','2026-07-15',1,2.1,false],['enalapril','Farmacia Mar','2026-07-15',3,6.3,true],['omeprazol','Farmacia Pla','2026-07-29',2,4.4,true],['ibuprofe','Farmacia Mar','2026-08-02',1,3.2,false],['enalapril','Farmacia Pla','2026-08-05',2,4.2,true],['paracetamol','Farmacia Mar','2026-08-07',2,4.2,false],['omeprazol','Farmacia Mar','2026-08-10',3,6.6,true],['vitamina d','Farmacia Pla','2026-08-11',1,7.9,false],['ibuprofe','Farmacia Pla','2026-08-12',2,6.4,false]])};
add(q,A,'count','Quantes compres de medicines ha fet l\'àvia?','compres','integer',F.cnt(q,'compres'));
add(q,A,'sum','Quants diners s\'ha gastat l\'àvia en medicines?','euros','number',F.sum(q,'euros','euros'));
add(q,A,'sum','Quantes caixes de medicines ha comprat en total?','caixes','number',F.sum(q,'caixes','caixes'));
add(q,A,'avg','Quant val de mitjana cada compra?','euros_per_compra','number',F.avg(q,'euros_per_compra','euros'));
add(q,A,'max','De quin medicament va ser la compra més cara?','medicament','string',F.ext(q,'medicament','medicament','euros',null,'max_by'));
add(q,B,'count','Quantes vegades ha comprat omeprazol?','vegades','integer',F.cnt(q,'vegades',eq('medicament','omeprazol')));
add(q,B,'sum','Quantes caixes d\'omeprazol ha comprat?','caixes','number',F.sum(q,'caixes','caixes',eq('medicament','omeprazol')));
add(q,B,'sum','Quant ha pagat per l\'omeprazol?','euros','number',F.sum(q,'euros','euros',eq('medicament','omeprazol')));
add(q,B,'list','Quins dies va comprar omeprazol?','dies','array',F.lst(q,'dies','data',eq('medicament','omeprazol')));
add(q,C,'count','Quantes compres eren amb recepta?','compres','integer',F.cnt(q,'compres','.recepta'));
add(q,C,'sum','Quant ha pagat en medicines amb recepta?','euros','number',F.sum(q,'euros','euros','.recepta'));
add(q,C,'sum','quantes caixes amb recepta ha agafat','caixes','number',F.sum(q,'caixes','caixes','.recepta'));
add(q,C,'yesno','Ha comprat mai res sense recepta de més de 7 euros?','hi_ha','boolean',F.yn(q,'hi_ha','(.recepta | not) and .euros > 7'));
add(q,D,'count','Quantes compres ha fet aquesta setmana?','compres','integer',F.cnt(q,'compres',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quant ha gastat aquesta setmana en medicines?','euros','number',F.sum(q,'euros','euros',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quantes caixes ha comprat aquesta setmana?','caixes','number',F.sum(q,'caixes','caixes',rng('2026-08-10','2026-08-16')));
add(q,E,'count','Quantes vegades va anar a la farmàcia la setmana passada?','vegades','integer',F.cnt(q,'vegades',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants euros va deixar a la farmàcia la setmana passada?','euros','number',F.sum(q,'euros','euros',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quantes caixes va comprar la setmana passada?','caixes','number',F.sum(q,'caixes','caixes',rng('2026-08-03','2026-08-09')));
add(q,G,'count','Quantes compres hi ha a la Farmacia Mar?','compres','integer',F.cnt(q,'compres',eq('farmacia','farmacia mar')));
add(q,G,'sum','Quant s\'ha gastat a la Farmacia Mar?','euros','number',F.sum(q,'euros','euros',eq('farmacia','farmacia mar')));
add(q,G,'sum','Quantes caixes ha comprat a la Farmacia Mar?','caixes','number',F.sum(q,'caixes','caixes',eq('farmacia','farmacia mar')));
add(q,G,'max','Quin va ser l\'últim dia que va comprar a la Farmacia Mar?','dia','date',F.ext(q,'dia','data','data',eq('farmacia','farmacia mar'),'max_by'));

// 5 futbol
q='entrenaments';
queries[q]={tool:'Escola de futbol',description:'Entrenaments de l\'escola de futbol: grup, entrenador, data, nens que han vingut, minuts d\'entrenament i si plovia.',
 records:R(['grup','entrenador','data','nens','minuts','plou'],[
 ['benjamins','Raul','2026-07-21',14,60,false],['alevins','Sonia','2026-07-21',11,75,false],['benjamins','Raul','2026-07-28',12,60,true],['alevins','Sonia','2026-07-28',13,75,false],['benjamins','Raul','2026-08-04',15,60,false],['alevins','Sonia','2026-08-04',9,90,true],['prebenjamins','Raul','2026-08-06',8,45,false],['benjamins','Raul','2026-08-11',16,70,false],['alevins','Sonia','2026-08-11',12,75,false],['prebenjamins','Sonia','2026-08-11',10,45,true]])};
add(q,A,'count','Quants entrenaments hem fet?','entrenaments','integer',F.cnt(q,'entrenaments'));
add(q,A,'sum','Quants nens han vingut en total sumant tots els entrenaments?','assistencies','number',F.sum(q,'assistencies','nens'));
add(q,A,'sum','Quants minuts hem entrenat en total?','minuts','number',F.sum(q,'minuts','minuts'));
add(q,A,'avg','Quants nens vénen de mitjana a cada entrenament?','nens_per_entrenament','number',F.avg(q,'nens_per_entrenament','nens'));
add(q,A,'max','Quin dia va venir més nens a entrenar?','dia','date',F.ext(q,'dia','data','nens',null,'max_by'));
add(q,B,'count','Quants entrenaments han fet els benjamins?','entrenaments','integer',F.cnt(q,'entrenaments',eq('grup','benjamins')));
add(q,B,'sum','Quants minuts han entrenat els benjamins?','minuts','number',F.sum(q,'minuts','minuts',eq('grup','benjamins')));
add(q,B,'sum','quants nens han vingut als benjamins en total','assistencies','number',F.sum(q,'assistencies','nens',eq('grup','benjamins')));
add(q,B,'avg','Quant dura de mitjana un entrenament dels benjamins?','minuts_per_entrenament','number',F.avg(q,'minuts_per_entrenament','minuts',eq('grup','benjamins')));
add(q,C,'count','Quants cops hem entrenat plovent?','entrenaments','integer',F.cnt(q,'entrenaments','.plou'));
add(q,C,'sum','Quants minuts hem entrenat sota la pluja?','minuts','number',F.sum(q,'minuts','minuts','.plou'));
add(q,C,'sum','Quants nens han vingut els dies de pluja?','assistencies','number',F.sum(q,'assistencies','nens','.plou'));
add(q,C,'yesno','Hem entrenat plovent amb més de 12 nens?','hi_ha','boolean',F.yn(q,'hi_ha','.plou and .nens > 12'));
add(q,D,'count','Quants entrenaments hi ha aquesta setmana?','entrenaments','integer',F.cnt(q,'entrenaments',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quants minuts hem entrenat aquesta setmana?','minuts','number',F.sum(q,'minuts','minuts',rng('2026-08-10','2026-08-16')));
add(q,D,'sum','Quants nens han vingut aquesta setmana?','assistencies','number',F.sum(q,'assistencies','nens',rng('2026-08-10','2026-08-16')));
add(q,E,'count','Quants entrenaments vam fer la setmana passada?','entrenaments','integer',F.cnt(q,'entrenaments',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants minuts vam entrenar la setmana passada?','minuts','number',F.sum(q,'minuts','minuts',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants nens van venir la setmana passada?','assistencies','number',F.sum(q,'assistencies','nens',rng('2026-08-03','2026-08-09')));
add(q,G,'count','Quantes sessions ha dirigit la Sonia?','entrenaments','integer',F.cnt(q,'entrenaments',eq('entrenador','sonia')));
add(q,G,'sum','Quants minuts ha entrenat la Sonia?','minuts','number',F.sum(q,'minuts','minuts',eq('entrenador','sonia')));
add(q,G,'sum','Quants nens han passat pels entrenaments de la Sonia?','assistencies','number',F.sum(q,'assistencies','nens',eq('entrenador','sonia')));
add(q,G,'max','Quin va ser l\'últim dia que va entrenar la Sonia?','dia','date',F.ext(q,'dia','data','data',eq('entrenador','sonia'),'max_by'));

// 6 viatge
q='parades_combustible';
queries[q]={tool:'Viatge en cotxe',description:'Parades per posar combustible durant el viatge: conductor, lloc, data, litres, euros pagats i quilòmetres fets des de la parada anterior.',
 records:R(['conductor','lloc','data','litres','euros','quilometres'],[
 ['Joan','Girona','2026-07-20',38,62.7,410],['Elena','Lió','2026-07-22',42,74.5,520],['Elena','Torí','2026-07-25',35,63.2,390],['Joan','Florència','2026-07-27',40,71,440],['Joan','Roma','2026-07-29',33,59.8,275],['Elena','Siena','2026-08-01',28,52.1,230],['Joan','Gènova','2026-08-03',41,75.3,510],['Elena','Niça','2026-08-05',36,66.4,400],['Joan','Barcelona','2026-08-08',39,70.9,450],['Elena','Girona','2026-08-09',25,46,180]])};
add(q,A,'count','Quantes vegades hem parat a posar benzina?','parades','integer',F.cnt(q,'parades'));
add(q,A,'sum','Quants litres de combustible hem posat en total?','litres','number',F.sum(q,'litres','litres'));
add(q,A,'sum','Quants diners ens hem gastat en benzina?','euros','number',F.sum(q,'euros','euros'));
add(q,A,'sum','Quants quilòmetres portem de viatge?','quilometres','number',F.sum(q,'quilometres','quilometres'));
add(q,A,'avg','Quants litres posem de mitjana a cada parada?','litres_per_parada','number',F.avg(q,'litres_per_parada','litres'));
add(q,A,'max','On vam pagar més per un dipòsit?','lloc','string',F.ext(q,'lloc','lloc','euros',null,'max_by'));
add(q,B,'count','Quantes parades ha fet el Joan?','parades','integer',F.cnt(q,'parades',eq('conductor','joan')));
add(q,B,'sum','Quants quilòmetres ha conduït el Joan?','quilometres','number',F.sum(q,'quilometres','quilometres',eq('conductor','joan')));
add(q,B,'sum','quants litres ha posat el joan','litres','number',F.sum(q,'litres','litres',eq('conductor','joan')));
add(q,B,'sum','Quants euros ha pagat el Joan de benzina?','euros','number',F.sum(q,'euros','euros',eq('conductor','joan')));
add(q,C,'count','Quants cops ha repostat l\'Elena?','parades','integer',F.cnt(q,'parades',eq('conductor','elena')));
add(q,C,'sum','Quants quilòmetres ha fet l\'Elena al volant?','quilometres','number',F.sum(q,'quilometres','quilometres',eq('conductor','elena')));
add(q,C,'sum','Quants euros ha gastat l\'Elena en combustible?','euros','number',F.sum(q,'euros','euros',eq('conductor','elena')));
add(q,C,'avg','Quant paga l\'Elena de mitjana a cada parada?','euros_per_parada','number',F.avg(q,'euros_per_parada','euros',eq('conductor','elena')));
add(q,D,'count','Quantes parades vam fer al juliol?','parades','integer',F.cnt(q,'parades',rng('2026-07-01','2026-07-31')));
add(q,D,'sum','Quants litres vam posar al juliol?','litres','number',F.sum(q,'litres','litres',rng('2026-07-01','2026-07-31')));
add(q,D,'sum','Quants quilòmetres vam fer al juliol?','quilometres','number',F.sum(q,'quilometres','quilometres',rng('2026-07-01','2026-07-31')));
add(q,E,'count','Quantes parades vam fer la setmana passada?','parades','integer',F.cnt(q,'parades',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants euros vam gastar en combustible la setmana passada?','euros','number',F.sum(q,'euros','euros',rng('2026-08-03','2026-08-09')));
add(q,E,'sum','Quants quilòmetres vam fer la setmana passada?','quilometres','number',F.sum(q,'quilometres','quilometres',rng('2026-08-03','2026-08-09')));
add(q,E,'list','On vam parar la setmana passada?','llocs','array',F.lst(q,'llocs','lloc',rng('2026-08-03','2026-08-09')));
add(q,G,'count','Quantes vegades hem parat a Girona?','parades','integer',F.cnt(q,'parades',eq('lloc','girona')));
add(q,G,'sum','Quants litres hem posat a Girona?','litres','number',F.sum(q,'litres','litres',eq('lloc','girona')));
add(q,G,'sum','Quants euros hem gastat a Girona?','euros','number',F.sum(q,'euros','euros',eq('lloc','girona')));

const none=[['Quin temps farà demà a la platja?','temps','string'],['Quant val un bitllet de tren a Madrid?','preu','number'],['Quants gols ha marcat cada nen?','gols','integer'],['Quantes ampolles de cava queden al magatzem?','ampolles','integer'],['Quin és el telèfon del metge de l\'àvia?','telefon','string'],['Quants peixos hem pescat en les sortides?','peixos','integer'],['Quants dies de vacances ens queden?','dies','integer'],['Quantes calories té la melmelada de figa?','calories','number']];
const tools={};
for(const [n,v] of Object.entries(queries)){(tools[v.tool]??=[]).push({name:n,description:v.description,records:v.records});}
const toolsOut=Object.entries(tools).map(([name,queries])=>({name,queries}));
const examples=[];let bad=0;
const stats={};
const vals={};
for(const e of ex){
 const input=JSON.stringify({[e.q]:queries[e.q].records});
 const r=cp.spawnSync('jq',['-c',e.filter],{input});
 let out=null;try{out=JSON.parse(r.stdout.toString())}catch{}
 const ty=out&&out[e.k];
 const ok=out&&typeof out==='object'&&Object.keys(out).length===1&&ty!==undefined&&ty!==null&&
  ({integer:Number.isInteger(ty),number:typeof ty==='number',string:typeof ty==='string',date:typeof ty==='string'&&/^\d{4}-\d\d-\d\d$/.test(ty),boolean:typeof ty==='boolean',array:Array.isArray(ty)&&ty.length>0})[e.typ];
 if(!ok){bad++;console.log('BAD',e.question,e.filter,r.stdout.toString(),r.stderr.toString());}
 (vals[e.q+e.set]??={})[e.kind]??=[];vals[e.q+e.set][e.kind].push(ty);
 stats[e.kind]=(stats[e.kind]||0)+1;
 examples.push({question:e.question,schema:{type:'object',properties:{[e.k]:T[e.typ]},required:[e.k]},queries:[e.q],filter:e.filter});
}
for(const [s,v] of Object.entries(vals)){const c=v.count[0];for(const x of v.sum||[]) if(x===c) {bad++;console.log('SAME',s,c,x)}
 const sums=v.sum||[];if(new Set(sums).size!==sums.length)console.log('note equal sums',s,sums);}
for(const [qq,t,ty] of none) examples.push({question:qq,schema:{type:'object',properties:{[t]:T[ty]},required:[t]},queries:[],filter:null});
fs.writeFileSync(__dirname+'/t67.json',JSON.stringify({tools:toolsOut,examples},null,1));
console.log('n',examples.length,stats,'bad',bad);
