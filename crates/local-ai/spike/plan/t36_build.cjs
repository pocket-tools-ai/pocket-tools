const fs=require('fs');const {spawnSync}=require('child_process');
const DATE="2027-05-05";
const eq=(f,v)=>`(.${f} | ascii_downcase) == "${v}"`;
const has=(f,v)=>`.${f} | ascii_downcase | contains("${v}")`;
const anyp=(f,v)=>`any(.${f}[]; ascii_downcase == "${v}")`;
const TY={s:{type:"string"},n:{type:"number"},i:{type:"integer"},b:{type:"boolean"},l:{type:"array",items:{type:"string"}},d:{type:"string",description:"AAAA-MM-DD"}};
const ex=[];
function E(q,props,queries,f){const p={};for(const k in props)p[k]=TY[props[k]];
 ex.push({question:q,schema:{type:"object",properties:p,required:Object.keys(props)},queries,filter:f});}
const sel=(q,c)=>`.${q}[] | select(${c})`;
const first=(q,c)=>`first(${sel(q,c)})`;
const cnt=(q,c)=>`[${sel(q,c)}] | length`;
const sum=(q,c,f)=>`([${sel(q,c)} | .${f}] | add) // 0`;
const lst=(q,c,f)=>`[${sel(q,c)} | .${f}]`;

const tools=[];
// ---------- 1 viatge
const reserves=[
{concepte:"Hotel Bellavista",ciutat:"Sevilla",data:"2027-05-14",euros:240,pagada:true,qui:"Èlia"},
{concepte:"Vols Barcelona-Sevilla",ciutat:"Barcelona",data:"2027-05-14",euros:186,pagada:true,qui:"Pau"},
{concepte:"Lloguer de cotxe",ciutat:"Sevilla",data:"2027-05-15",euros:95,pagada:false,qui:"Àngel"},
{concepte:"Visita a l'Alcázar",ciutat:"Sevilla",data:"2027-05-16",euros:42,pagada:true,qui:"Núria"},
{concepte:"Sopar al Tablao",ciutat:"Sevilla",data:"2027-05-16",euros:78,pagada:false,qui:"Pau"},
{concepte:"Tren a Còrdova",ciutat:"Còrdova",data:"2027-05-17",euros:36,pagada:true,qui:"Èlia"},
{concepte:"Hostal Els Tres Pins",ciutat:"Còrdova",data:"2027-05-17",euros:110,pagada:false,qui:"Òscar"},
{concepte:"Vols de tornada",ciutat:"Sevilla",data:"2027-05-19",euros:174,pagada:true,qui:"Pau"}];
const idees=[
{proposta:"Passejada pel Guadalquivir",ciutat:"Sevilla",proposada_per:"Èlia",vots:5,cost_estimat:20},
{proposta:"Banys àrabs",ciutat:"Granada",proposada_per:"Àngel",vots:3,cost_estimat:35},
{proposta:"Dia a Ronda",ciutat:"Ronda",proposada_per:"Pau",vots:2,cost_estimat:60},
{proposta:"Flamenc a Triana",ciutat:"Sevilla",proposada_per:"Núria",vots:6,cost_estimat:30},
{proposta:"Mesquita de Còrdova",ciutat:"Còrdova",proposada_per:"Èlia",vots:4,cost_estimat:14},
{proposta:"Excursió a Doñana",ciutat:"Huelva",proposada_per:"Òscar",vots:1,cost_estimat:55},
{proposta:"Tapes a la Macarena",ciutat:"Sevilla",proposada_per:"Pau",vots:5,cost_estimat:25},
{proposta:"Alhambra",ciutat:"Granada",proposada_per:"Àngel",vots:4,cost_estimat:19}];
tools.push({name:"Viatge a Andalusia",queries:[
{name:"reserves",description:"Les reserves del viatge: concepte, ciutat, dia, euros, si està pagada i qui l'ha feta.",records:reserves},
{name:"idees",description:"Les idees de coses a fer al viatge: proposta, ciutat, qui l'ha proposada, vots i cost estimat en euros.",records:idees}]});
const R="reserves",I="idees";
E("Quin dia agafem el tren a Còrdova?",{dia:"d"},[R],`${first(R,has("concepte","tren"))} | {dia: .data}`);
E("Quant costa el lloguer del cotxe?",{euros:"n"},[R],`${first(R,has("concepte","cotxe"))} | {euros: .euros}`);
E("On dormirem a Còrdova?",{allotjament:"s"},[R],`${first(R,has("concepte","hostal"))} | {allotjament: .concepte}`);
E("Qui ha reservat l'Alcázar?",{qui:"s"},[R],`${first(R,has("concepte","alcázar"))} | {qui: .qui}`);
E("L'hotel ja està pagat?",{pagat:"b"},[R],`${first(R,has("concepte","hotel"))} | {pagat: .pagada}`);
E("Quants vots té el flamenc?",{vots:"i"},[I],`${first(I,has("proposta","flamenc"))} | {vots: .vots}`);
E("Qui ha tingut la idea de l'Alhambra?",{qui:"s"},[I],`${first(I,has("proposta","alhambra"))} | {qui: .proposada_per}`);
E("Quant puja més o menys l'entrada de la Mesquita?",{euros:"n"},[I],`${first(I,has("proposta","mesquita"))} | {euros: .cost_estimat}`);
E("Quantes coses tenim reservades?",{total:"i"},[R],`{total: (.reserves | length)}`);
E("Quantes idees hi ha apuntades?",{total:"i"},[I],`{total: (.idees | length)}`);
E("Quantes reserves falta pagar?",{total:"i"},[R],`{total: (${cnt(R,".pagada | not")})}`);
E("Quantes coses ha proposat l'Èlia?",{total:"i"},[I],`{total: (${cnt(I,eq("proposada_per","èlia"))})}`);
E("Quants vots sumen les idees de Sevilla?",{vots:"i"},[I],`{vots: (${sum(I,eq("ciutat","sevilla"),"vots")})}`);
E("Quant val tot el que tenim reservat?",{euros:"n"},[R],`{euros: ((.reserves | map(.euros) | add) // 0)}`);
E("Quant portem pagat del viatge?",{euros:"n"},[R],`{euros: (${sum(R,".pagada",'euros')})}`);
E("Quant queda per abonar?",{euros:"n"},[R],`{euros: (${sum(R,".pagada | not",'euros')})}`);
E("Quines idees té l'Àngel?",{idees:"l"},[I],`{idees: ${lst(I,eq("proposada_per","àngel"),"proposta")}}`);
E("Què tenim reservat a Sevilla?",{coses:"l"},[R],`{coses: ${lst(R,eq("ciutat","sevilla"),"concepte")}}`);
E("Quines idees tenen cinc vots o més?",{idees:"l"},[I],`{idees: ${lst(I,".vots >= 5","proposta")}}`);
E("Què és el que encara no hem pagat?",{coses:"l"},[R],`{coses: ${lst(R,".pagada | not","concepte")}}`);
E("Quina és la idea més votada?",{proposta:"s",vots:"i"},[I],`.idees | max_by(.vots) | {proposta: .proposta, vots: .vots}`);
E("Quina reserva és la més cara?",{concepte:"s",euros:"n"},[R],`.reserves | max_by(.euros) | {concepte: .concepte, euros: .euros}`);
E("I la idea més econòmica?",{proposta:"s",euros:"n"},[I],`.idees | min_by(.cost_estimat) | {proposta: .proposta, euros: .cost_estimat}`);
E("Què tenim reservat divendres de la setmana que ve?",{coses:"l"},[R],`{coses: ${lst(R,'.data == "2027-05-14"',"concepte")}}`);
E("Quant gastarem la setmana que ve?",{euros:"n"},[R],`{euros: (${sum(R,'.data >= "2027-05-10" and .data <= "2027-05-16"',"euros")})}`);
E("Quin dia marxem?",{dia:"d"},[R],`.reserves | min_by(.data) | {dia: .data}`);
E("Hi ha res reservat per demà?",{hi_ha_res:"b"},[R],`{hi_ha_res: ((${cnt(R,'.data == "2027-05-06"')}) > 0)}`);
E("Quant costa el lloguer del cotxe i qui l'ha reservat?",{euros:"n",qui:"s"},[R],`${first(R,has("concepte","cotxe"))} | {euros: .euros, qui: .qui}`);
E("Quant tenim reservat i quant tenim previst gastar a part?",{reservat:"n",previst:"n"},[R,"despeses_previstes"],`{reservat: ((.reserves | map(.euros) | add) // 0), previst: ((.despeses_previstes | map(.euros) | add) // 0)}`);
E("Quin temps farà a Sevilla?",{temps:"s"},[],null);

// ---------- 2 maleta
const per_portar=[
{cosa:"Crema solar",qui_ho_porta:"Èlia",categoria:"higiene",quantitat:2,urgent:true},
{cosa:"Passaports",qui_ho_porta:"Pau",categoria:"documents",quantitat:4,urgent:true},
{cosa:"Carregadors",qui_ho_porta:"Àngel",categoria:"electrònica",quantitat:3,urgent:false},
{cosa:"Paraigua",qui_ho_porta:"Núria",categoria:"roba",quantitat:1,urgent:false},
{cosa:"Gorres",qui_ho_porta:"Òscar",categoria:"roba",quantitat:4,urgent:false},
{cosa:"Banyadors",qui_ho_porta:"Èlia",categoria:"roba",quantitat:4,urgent:false},
{cosa:"Auriculars",qui_ho_porta:"Pau",categoria:"electrònica",quantitat:2,urgent:false},
{cosa:"Medicaments",qui_ho_porta:"Núria",categoria:"higiene",quantitat:1,urgent:true},
{cosa:"Targeta sanitària",qui_ho_porta:"Àngel",categoria:"documents",quantitat:4,urgent:true}];
const portat=[
{cosa:"Samarretes",qui_ho_ha_posat:"Èlia",categoria:"roba",data_preparada:"2027-05-01"},
{cosa:"Neceser",qui_ho_ha_posat:"Núria",categoria:"higiene",data_preparada:"2027-05-02"},
{cosa:"Bateria externa",qui_ho_ha_posat:"Pau",categoria:"electrònica",data_preparada:"2027-05-03"},
{cosa:"Sabatilles",qui_ho_ha_posat:"Òscar",categoria:"roba",data_preparada:"2027-05-03"},
{cosa:"Adaptador de corrent",qui_ho_ha_posat:"Àngel",categoria:"electrònica",data_preparada:"2027-05-04"},
{cosa:"Roba interior",qui_ho_ha_posat:"Pau",categoria:"roba",data_preparada:"2027-05-04"},
{cosa:"Guia de Sevilla",qui_ho_ha_posat:"Núria",categoria:"documents",data_preparada:"2027-05-05"},
{cosa:"Tovallola",qui_ho_ha_posat:"Èlia",categoria:"higiene",data_preparada:"2027-04-29"}];
tools.push({name:"Maleta del viatge",queries:[
{name:"per_portar",description:"Les coses que encara falta posar a la maleta: cosa, qui les porta, categoria, quantitat d'unitats i si són urgents.",records:per_portar},
{name:"portat",description:"Les coses que ja són a la maleta: cosa, qui l'hi ha posada, categoria i el dia que es va preparar.",records:portat}]});
const P="per_portar",G="portat";
E("Qui porta els passaports?",{qui:"s"},[P],`${first(P,has("cosa","passaport"))} | {qui: .qui_ho_porta}`);
E("Quantes gorres hem de portar?",{quantitat:"i"},[P],`${first(P,has("cosa","gorres"))} | {quantitat: .quantitat}`);
E("De quin tipus és el paraigua?",{categoria:"s"},[P],`${first(P,has("cosa","paraigua"))} | {categoria: .categoria}`);
E("Els medicaments són urgents?",{urgent:"b"},[P],`${first(P,has("cosa","medicaments"))} | {urgent: .urgent}`);
E("Qui ha posat la bateria externa a la maleta?",{qui:"s"},[G],`${first(G,has("cosa","bateria"))} | {qui: .qui_ho_ha_posat}`);
E("Quan va estar a punt el neceser?",{dia:"d"},[G],`${first(G,has("cosa","neceser"))} | {dia: .data_preparada}`);
E("Qui s'ha deixat els carregadors?",{qui:"s"},[P],`${first(P,has("cosa","carregadors"))} | {qui: .qui_ho_porta}`);
E("La tovallola ja és a la maleta?",{hi_es:"b"},[G],`{hi_es: ((${cnt(G,has("cosa","tovallola"))}) > 0)}`);
E("Hi ha els banyadors a la maleta?",{hi_son:"b"},[G],`{hi_son: ((${cnt(G,has("cosa","banyadors"))}) > 0)}`);
E("Quantes coses queden per posar?",{total:"i"},[P],`{total: (.per_portar | length)}`);
E("Quantes coses ja hi ha a la maleta?",{total:"i"},[G],`{total: (.portat | length)}`);
E("Quantes coses urgents falten?",{total:"i"},[P],`{total: (${cnt(P,".urgent")})}`);
E("Quantes coses de roba ja hi ha?",{total:"i"},[G],`{total: (${cnt(G,eq("categoria","roba"))})}`);
E("Quantes unitats falta preparar en total?",{unitats:"i"},[P],`{unitats: ((.per_portar | map(.quantitat) | add) // 0)}`);
E("Quantes peces ha de portar l'Èlia?",{unitats:"i"},[P],`{unitats: (${sum(P,eq("qui_ho_porta","èlia"),"quantitat")})}`);
E("Quantes unitats de roba falten?",{unitats:"i"},[P],`{unitats: (${sum(P,eq("categoria","roba"),"quantitat")})}`);
E("Quina quantitat mitjana té cada cosa?",{mitjana:"n"},[P],`{mitjana: ([.per_portar[] | .quantitat] | add / length)}`);
E("Què ha de portar el Pau?",{coses:"l"},[P],`{coses: ${lst(P,eq("qui_ho_porta","pau"),"cosa")}}`);
E("Què falta d'electrònica?",{coses:"l"},[P],`{coses: ${lst(P,eq("categoria","electrònica"),"cosa")}}`);
E("Què ha posat la Núria a la maleta?",{coses:"l"},[G],`{coses: ${lst(G,eq("qui_ho_ha_posat","núria"),"cosa")}}`);
E("Quines coses són urgents?",{coses:"l"},[P],`{coses: ${lst(P,".urgent","cosa")}}`);
E("Què es va preparar primer?",{cosa:"s",dia:"d"},[G],`.portat | min_by(.data_preparada) | {cosa: .cosa, dia: .data_preparada}`);
E("Què s'ha posat l'últim?",{cosa:"s"},[G],`[.portat[] | select(.data_preparada <= "${DATE}")] | max_by(.data_preparada) | {cosa: .cosa}`);
E("Què vam guardar abans-d'ahir?",{coses:"l"},[G],`{coses: ${lst(G,'.data_preparada == "2027-05-03"',"cosa")}}`);
E("Què hem posat ahir?",{coses:"l"},[G],`{coses: ${lst(G,'.data_preparada == "2027-05-04"',"cosa")}}`);
E("Què es va preparar dissabte passat?",{coses:"l"},[G],`{coses: ${lst(G,'.data_preparada == "2027-05-01"',"cosa")}}`);
E("Què hem preparat aquesta setmana?",{coses:"l"},[G],`{coses: ${lst(G,'.data_preparada >= "2027-05-03" and .data_preparada <= "2027-05-09"',"cosa")}}`);
E("Quantes coses falten i quantes ja hi ha?",{falten:"i",posades:"i"},[P,G],`{falten: (.per_portar | length), posades: (.portat | length)}`);
E("Quin dia marxem i qui porta els passaports?",{dia:"d",qui:"s"},[R,P],`{dia: (.reserves | min_by(.data) | .data), qui: (${first(P,has("cosa","passaport"))} | .qui_ho_porta)}`);
E("Quant pesa la maleta?",{quilos:"n"},[],null);

// ---------- 3 despeses
const prev=[
{concepte:"Entrades Alhambra",categoria:"oci",euros:38,qui_ho_paga:"Pau",data_limit:"2027-05-10"},
{concepte:"Gasolina",categoria:"transport",euros:60,qui_ho_paga:"Àngel",data_limit:"2027-05-17"},
{concepte:"Dinars",categoria:"menjar",euros:150,qui_ho_paga:"Èlia",data_limit:"2027-05-19"},
{concepte:"Peatges",categoria:"transport",euros:25,qui_ho_paga:"Àngel",data_limit:"2027-05-15"},
{concepte:"Souvenirs",categoria:"regals",euros:80,qui_ho_paga:"Núria",data_limit:"2027-05-18"},
{concepte:"Assegurança de viatge",categoria:"assegurança",euros:54,qui_ho_paga:"Òscar",data_limit:"2027-05-08"},
{concepte:"Sopars",categoria:"menjar",euros:180,qui_ho_paga:"Pau",data_limit:"2027-05-19"},
{concepte:"Taxi de l'aeroport",categoria:"transport",euros:35,qui_ho_paga:"Èlia",data_limit:"2027-05-14"}];
const fetes=[
{concepte:"Vols",categoria:"transport",euros:186,qui:"Pau",data:"2027-04-12"},
{concepte:"Hotel",categoria:"allotjament",euros:240,qui:"Èlia",data:"2027-04-20"},
{concepte:"Maletes noves",categoria:"compres",euros:65,qui:"Núria",data:"2027-04-28"},
{concepte:"Farmàcia",categoria:"salut",euros:18,qui:"Àngel",data:"2027-05-01"},
{concepte:"Adaptador",categoria:"compres",euros:12,qui:"Pau",data:"2027-05-01"},
{concepte:"Sopar de pizza",categoria:"menjar",euros:34,qui:"Òscar",data:"2027-05-04"},
{concepte:"Cafès",categoria:"menjar",euros:9,qui:"Núria",data:"2027-05-05"},
{concepte:"Pàrquing de l'aeroport",categoria:"transport",euros:48,qui:"Èlia",data:"2027-04-30"},
{concepte:"Llibre de viatges",categoria:"compres",euros:22,qui:"Àngel",data:"2027-03-30"}];
tools.push({name:"Despeses del viatge",queries:[
{name:"despeses_previstes",description:"Les despeses que encara s'han de pagar: concepte, categoria, euros, qui les paga i dia límit.",records:prev},
{name:"despeses_fetes",description:"Les despeses ja pagades: concepte, categoria, euros, qui les ha pagat i el dia.",records:fetes}]});
const DP="despeses_previstes",DF="despeses_fetes";
E("Quant val l'assegurança?",{euros:"n"},[DP],`${first(DP,has("concepte","assegurança"))} | {euros: .euros}`);
E("Qui paga els peatges?",{qui:"s"},[DP],`${first(DP,has("concepte","peatges"))} | {qui: .qui_ho_paga}`);
E("Fins quan hem de pagar el taxi?",{dia:"d"},[DP],`${first(DP,has("concepte","taxi"))} | {dia: .data_limit}`);
E("Qui va comprar les maletes?",{qui:"s"},[DF],`${first(DF,has("concepte","maletes"))} | {qui: .qui}`);
E("Quan vam pagar la farmàcia?",{dia:"d"},[DF],`${first(DF,has("concepte","farmàcia"))} | {dia: .data}`);
E("Quant van costar els vols?",{euros:"n"},[DF],`${first(DF,has("concepte","vols"))} | {euros: .euros}`);
E("Quin tipus de despesa és la gasolina?",{categoria:"s"},[DP],`${first(DP,has("concepte","gasolina"))} | {categoria: .categoria}`);
E("Ja hem pagat l'hotel?",{pagat:"b"},[DF],`{pagat: ((${cnt(DF,has("concepte","hotel"))}) > 0)}`);
E("Ja hem pagat el taxi de l'aeroport?",{pagat:"b"},[DF],`{pagat: ((${cnt(DF,has("concepte","taxi"))}) > 0)}`);
E("Quantes despeses queden per pagar?",{total:"i"},[DP],`{total: (.despeses_previstes | length)}`);
E("Quantes despeses portem fetes?",{total:"i"},[DF],`{total: (.despeses_fetes | length)}`);
E("Quantes coses ha pagat el Pau?",{total:"i"},[DF],`{total: (${cnt(DF,eq("qui","pau"))})}`);
E("Quantes despeses de menjar queden?",{total:"i"},[DP],`{total: (${cnt(DP,eq("categoria","menjar"))})}`);
E("Quant portem gastat?",{euros:"n"},[DF],`{euros: ((.despeses_fetes | map(.euros) | add) // 0)}`);
E("Quant ens queda per gastar?",{euros:"n"},[DP],`{euros: ((.despeses_previstes | map(.euros) | add) // 0)}`);
E("Quant ha avançat l'Èlia fins ara?",{euros:"n"},[DF],`{euros: (${sum(DF,eq("qui","èlia"),"euros")})}`);
E("Quant hi ha previst de transport?",{euros:"n"},[DP],`{euros: (${sum(DP,eq("categoria","transport"),"euros")})}`);
E("Quant ha costat de mitjana cada despesa?",{mitjana:"n"},[DF],`{mitjana: ([.despeses_fetes[] | .euros] | add / length)}`);
E("Què ha de pagar l'Àngel?",{despeses:"l"},[DP],`{despeses: ${lst(DP,eq("qui_ho_paga","àngel"),"concepte")}}`);
E("Quines despeses de menjar hi ha previstes?",{despeses:"l"},[DP],`{despeses: ${lst(DP,eq("categoria","menjar"),"concepte")}}`);
E("Què s'ha de pagar abans del 15?",{despeses:"l"},[DP],`{despeses: ${lst(DP,'.data_limit <= "2027-05-14"',"concepte")}}`);
E("Quina ha estat la despesa més cara?",{concepte:"s",euros:"n"},[DF],`.despeses_fetes | max_by(.euros) | {concepte: .concepte, euros: .euros}`);
E("Quina despesa prevista és la més petita?",{concepte:"s",euros:"n"},[DP],`.despeses_previstes | min_by(.euros) | {concepte: .concepte, euros: .euros}`);
E("Quina és l'última cosa que hem pagat?",{concepte:"s"},[DF],`[.despeses_fetes[] | select(.data <= "${DATE}")] | max_by(.data) | {concepte: .concepte}`);
E("Quant hem gastat aquest mes?",{euros:"n"},[DF],`{euros: (${sum(DF,'.data >= "2027-05-01" and .data <= "2027-05-31"',"euros")})}`);
E("Què es va pagar dissabte passat?",{despeses:"l"},[DF],`{despeses: ${lst(DF,'.data == "2027-05-01"',"concepte")}}`);
E("Hi ha res per pagar a finals de mes?",{hi_ha_res:"b"},[DP],`{hi_ha_res: ((${cnt(DP,'.data_limit >= "2027-05-25"')}) > 0)}`);
E("Quant portem gastat i quant queda per pagar?",{gastat:"n",pendent:"n"},[DF,DP],`{gastat: ((.despeses_fetes | map(.euros) | add) // 0), pendent: ((.despeses_previstes | map(.euros) | add) // 0)}`);
E("Quin dia entrem a l'hotel i quant el vam pagar?",{dia:"d",euros:"n"},[R,DF],`{dia: (${first(R,has("concepte","hotel"))} | .data), euros: (${first(DF,has("concepte","hotel"))} | .euros)}`);
E("A quin canvi està l'euro?",{canvi:"n"},[],null);

// ---------- 4 cotxe
const pend=[
{tasca:"Canvi d'oli",data_limit:"2027-05-20",euros_estimats:85,taller:"Taller Casals",urgent:false},
{tasca:"ITV",data_limit:"2027-05-12",euros_estimats:45,taller:"ITV de Vic",urgent:true},
{tasca:"Pneumàtics davanters",data_limit:"2027-06-02",euros_estimats:220,taller:"Pneus Ribes",urgent:false},
{tasca:"Frens",data_limit:"2027-05-08",euros_estimats:180,taller:"Taller Casals",urgent:true},
{tasca:"Bateria",data_limit:"2027-06-10",euros_estimats:140,taller:"Taller Vila",urgent:false},
{tasca:"Aire condicionat",data_limit:"2027-05-28",euros_estimats:70,taller:"Taller Vila",urgent:false},
{tasca:"Filtre d'habitacle",data_limit:"2027-05-06",euros_estimats:25,taller:"Taller Casals",urgent:false},
{tasca:"Escombretes",data_limit:"2027-05-30",euros_estimats:30,taller:"Pneus Ribes",urgent:false}];
const fet=[
{tasca:"Canvi de llums",data:"2027-05-04",euros:22,taller:"Taller Vila",kilometres:84210},
{tasca:"Alineació",data:"2027-04-22",euros:55,taller:"Pneus Ribes",kilometres:83600},
{tasca:"Rentat interior",data:"2027-05-01",euros:30,taller:"Rentat Ràpid",kilometres:84100},
{tasca:"Líquid de frens",data:"2027-04-10",euros:40,taller:"Taller Casals",kilometres:82900},
{tasca:"Revisió d'anys",data:"2027-03-30",euros:190,taller:"Taller Casals",kilometres:82100},
{tasca:"Neteja d'injectors",data:"2027-04-15",euros:65,taller:"Taller Vila",kilometres:83100},
{tasca:"Rentat exterior",data:"2027-05-05",euros:12,taller:"Rentat Ràpid",kilometres:84230},
{tasca:"Reparació de parabrisa",data:"2027-04-02",euros:120,taller:"Vidres Soler",kilometres:82300}];
tools.push({name:"Cotxe de la família",queries:[
{name:"revisions_pendents",description:"Les feines del cotxe que toca fer: tasca, dia límit, euros estimats, taller i si és urgent.",records:pend},
{name:"revisions_fetes",description:"Les feines del cotxe ja fetes: tasca, dia, euros, taller i quilòmetres del cotxe aquell dia.",records:fet}]});
const RP="revisions_pendents",RF="revisions_fetes";
E("On han de fer els frens?",{taller:"s"},[RP],`${first(RP,has("tasca","frens"))} | {taller: .taller}`);
E("Quan toca passar la ITV?",{dia:"d"},[RP],`${first(RP,has("tasca","itv"))} | {dia: .data_limit}`);
E("Quant costarà el canvi d'oli?",{euros:"n"},[RP],`${first(RP,has("tasca","oli"))} | {euros: .euros_estimats}`);
E("Quants quilòmetres tenia el cotxe quan vam fer l'alineació?",{kilometres:"i"},[RF],`${first(RF,has("tasca","alineació"))} | {kilometres: .kilometres}`);
E("On vam canviar els llums?",{taller:"s"},[RF],`${first(RF,has("tasca","llums"))} | {taller: .taller}`);
E("Quant va costar la revisió d'anys?",{euros:"n"},[RF],`${first(RF,has("tasca","revisió"))} | {euros: .euros}`);
E("La ITV és urgent?",{urgent:"b"},[RP],`${first(RP,has("tasca","itv"))} | {urgent: .urgent}`);
E("Ja hem fet l'alineació?",{feta:"b"},[RF],`{feta: ((${cnt(RF,has("tasca","alineació"))}) > 0)}`);
E("Ja hem canviat la bateria?",{feta:"b"},[RF],`{feta: ((${cnt(RF,has("tasca","bateria"))}) > 0)}`);
E("Quantes coses queden per fer al cotxe?",{total:"i"},[RP],`{total: (.revisions_pendents | length)}`);
E("Quantes feines hem fet?",{total:"i"},[RF],`{total: (.revisions_fetes | length)}`);
E("Quantes revisions són urgents?",{total:"i"},[RP],`{total: (${cnt(RP,".urgent")})}`);
E("Quantes feines toquen al Taller Casals?",{total:"i"},[RP],`{total: (${cnt(RP,eq("taller","taller casals"))})}`);
E("Quantes feines ha fet el Taller Vila?",{total:"i"},[RF],`{total: (${cnt(RF,eq("taller","taller vila"))})}`);
E("Quant ens costarà tot el que falta?",{euros:"n"},[RP],`{euros: ((.revisions_pendents | map(.euros_estimats) | add) // 0)}`);
E("Quant hem gastat en el cotxe?",{euros:"n"},[RF],`{euros: ((.revisions_fetes | map(.euros) | add) // 0)}`);
E("Quant hem pagat al Taller Casals?",{euros:"n"},[RF],`{euros: (${sum(RF,eq("taller","taller casals"),"euros")})}`);
E("Quant costen de mitjana les feines fetes?",{mitjana:"n"},[RF],`{mitjana: ([.revisions_fetes[] | .euros] | add / length)}`);
E("Què s'ha de fer a Pneus Ribes?",{feines:"l"},[RP],`{feines: ${lst(RP,eq("taller","pneus ribes"),"tasca")}}`);
E("Què s'ha de fer abans de dia 10?",{feines:"l"},[RP],`{feines: ${lst(RP,'.data_limit <= "2027-05-09"',"tasca")}}`);
E("Què vam fer al cotxe al març?",{feines:"l"},[RF],`{feines: ${lst(RF,'.data >= "2027-03-01" and .data <= "2027-03-31"',"tasca")}}`);
E("Què hem fet al cotxe aquest mes?",{feines:"l"},[RF],`{feines: ${lst(RF,'.data >= "2027-05-01" and .data <= "2027-05-31"',"tasca")}}`);
E("Quina és la feina més cara de les fetes?",{tasca:"s",euros:"n"},[RF],`.revisions_fetes | max_by(.euros) | {tasca: .tasca, euros: .euros}`);
E("Quina és la propera feina que toca?",{tasca:"s",dia:"d"},[RP],`[.revisions_pendents[] | select(.data_limit >= "${DATE}")] | min_by(.data_limit) | {tasca: .tasca, dia: .data_limit}`);
E("Què va ser l'últim que vam fer?",{tasca:"s"},[RF],`[.revisions_fetes[] | select(.data <= "${DATE}")] | max_by(.data) | {tasca: .tasca}`);
E("Què toca fer demà?",{feines:"l"},[RP],`{feines: ${lst(RP,'.data_limit == "2027-05-06"',"tasca")}}`);
E("Què toca fer la setmana que ve?",{feines:"l"},[RP],`{feines: ${lst(RP,'.data_limit >= "2027-05-10" and .data_limit <= "2027-05-16"',"tasca")}}`);
E("Quantes feines queden i quant costaran?",{feines:"i",euros:"n"},[RP],`{feines: (.revisions_pendents | length), euros: ((.revisions_pendents | map(.euros_estimats) | add) // 0)}`);
E("Quan toca la ITV i quan marxem?",{itv:"d",marxem:"d"},[RP,R],`{itv: (${first(RP,has("tasca","itv"))} | .data_limit), marxem: (.reserves | min_by(.data) | .data)}`);
E("Quin consum fa el cotxe?",{litres:"n"},[],null);

// ---------- 5 entrades
const comp=[
{esdeveniment:"Concert d'Els Amics de les Arts",lloc:"Palau Sant Jordi",data:"2027-05-22",preu_euros:38,per_a:["Èlia","Pau"]},
{esdeveniment:"Obra al Teatre Lliure",lloc:"Teatre Lliure",data:"2027-05-08",preu_euros:22,per_a:["Núria"]},
{esdeveniment:"Partit del Barça",lloc:"Camp Nou",data:"2027-05-09",preu_euros:55,per_a:["Àngel","Òscar"]},
{esdeveniment:"Cinema Verdi",lloc:"Verdi de Gràcia",data:"2027-05-06",preu_euros:9,per_a:["Èlia"]},
{esdeveniment:"Museu Picasso",lloc:"Museu Picasso",data:"2027-05-13",preu_euros:14,per_a:["Pau","Núria","Àngel"]},
{esdeveniment:"Festival de jazz",lloc:"Terrassa",data:"2027-05-29",preu_euros:30,per_a:["Òscar"]},
{esdeveniment:"Circ al Parc",lloc:"Parc de la Ciutadella",data:"2027-04-24",preu_euros:18,per_a:["Núria","Òscar"]},
{esdeveniment:"Concert de la Cobla",lloc:"Girona",data:"2027-05-01",preu_euros:12,per_a:["Èlia","Pau"]},
{esdeveniment:"Zoo de Barcelona",lloc:"Zoo de Barcelona",data:"2027-05-16",preu_euros:21,per_a:["Àngel"]}];
const desit=[
{esdeveniment:"Primavera Sound",lloc:"Parc del Fòrum",data:"2027-06-05",preu_estimat:280,qui_ho_vol:"Pau"},
{esdeveniment:"Òpera al Liceu",lloc:"Gran Teatre del Liceu",data:"2027-05-26",preu_estimat:90,qui_ho_vol:"Núria"},
{esdeveniment:"Castells a Tarragona",lloc:"Tarragona",data:"2027-05-23",preu_estimat:0,qui_ho_vol:"Èlia"},
{esdeveniment:"Cinema a la fresca",lloc:"Castell de Montjuïc",data:"2027-06-12",preu_estimat:6,qui_ho_vol:"Àngel"},
{esdeveniment:"Concert de Sopa de Cabra",lloc:"Razzmatazz",data:"2027-05-15",preu_estimat:35,qui_ho_vol:"Òscar"},
{esdeveniment:"Escape room",lloc:"Gràcia",data:"2027-05-11",preu_estimat:18,qui_ho_vol:"Àngel"},
{esdeveniment:"Monòleg",lloc:"Sala Beckett",data:"2027-05-20",preu_estimat:15,qui_ho_vol:"Núria"}];
tools.push({name:"Entrades i plans",queries:[
{name:"entrades_comprades",description:"Les entrades que ja hem comprat: esdeveniment, lloc, dia, preu total en euros i les persones que hi van.",records:comp},
{name:"entrades_desitjades",description:"Els plans que ens agradaria fer i encara no tenim entrada: esdeveniment, lloc, dia, preu estimat en euros i qui ho vol.",records:desit}]});
const EC="entrades_comprades",ED="entrades_desitjades";
E("On és el partit del Barça?",{lloc:"s"},[EC],`${first(EC,has("esdeveniment","barça"))} | {lloc: .lloc}`);
E("Quan va ser el concert de la Cobla?",{dia:"d"},[EC],`${first(EC,has("esdeveniment","cobla"))} | {dia: .data}`);
E("Quant ens va costar el circ?",{euros:"n"},[EC],`${first(EC,has("esdeveniment","circ"))} | {euros: .preu_euros}`);
E("Qui hi va al Museu Picasso?",{persones:"l"},[EC],`${first(EC,has("esdeveniment","picasso"))} | {persones: .per_a}`);
E("Qui vol anar a l'escape room?",{qui:"s"},[ED],`${first(ED,has("esdeveniment","escape"))} | {qui: .qui_ho_vol}`);
E("Quant costa l'òpera?",{euros:"n"},[ED],`${first(ED,has("esdeveniment","òpera"))} | {euros: .preu_estimat}`);
E("Tenim ja entrades pel Primavera Sound?",{tenim:"b"},[EC],`{tenim: ((${cnt(EC,has("esdeveniment","primavera"))}) > 0)}`);
E("Tenim entrada per al teatre Lliure?",{tenim:"b"},[EC],`{tenim: ((${cnt(EC,has("esdeveniment","teatre"))}) > 0)}`);
E("Quan és el monòleg?",{dia:"d"},[ED],`${first(ED,has("esdeveniment","monòleg"))} | {dia: .data}`);
E("Quantes entrades hem comprat?",{total:"i"},[EC],`{total: (.entrades_comprades | length)}`);
E("Quants plans queden per comprar?",{total:"i"},[ED],`{total: (.entrades_desitjades | length)}`);
E("Quantes coses tenim el dia 9 de maig?",{total:"i"},[EC],`{total: (${cnt(EC,'.data == "2027-05-09"')})}`);
E("Quants plans per comprar costen menys de 20 euros?",{total:"i"},[ED],`{total: (${cnt(ED,".preu_estimat < 20")})}`);
E("A quants actes va la Núria?",{total:"i"},[EC],`{total: (${cnt(EC,anyp("per_a","núria"))})}`);
E("Quant hem gastat en entrades?",{euros:"n"},[EC],`{euros: ((.entrades_comprades | map(.preu_euros) | add) // 0)}`);
E("Quant costaria tot el que volem anar a veure?",{euros:"n"},[ED],`{euros: ((.entrades_desitjades | map(.preu_estimat) | add) // 0)}`);
E("Quant han costat les entrades on va l'Òscar?",{euros:"n"},[EC],`{euros: (${sum(EC,anyp("per_a","òscar"),"preu_euros")})}`);
E("Quin preu mitjà tenen les entrades comprades?",{mitjana:"n"},[EC],`{mitjana: ([.entrades_comprades[] | .preu_euros] | add / length)}`);
E("Què ha comprat l'Èlia?",{plans:"l"},[EC],`{plans: ${lst(EC,anyp("per_a","èlia"),"esdeveniment")}}`);
E("Què vol veure l'Àngel?",{plans:"l"},[ED],`{plans: ${lst(ED,eq("qui_ho_vol","àngel"),"esdeveniment")}}`);
E("Què volem fer abans del 20?",{plans:"l"},[ED],`{plans: ${lst(ED,'.data <= "2027-05-19"',"esdeveniment")}}`);
E("Quin dels plans que volem és el més car?",{esdeveniment:"s",euros:"n"},[ED],`.entrades_desitjades | max_by(.preu_estimat) | {esdeveniment: .esdeveniment, euros: .preu_estimat}`);
E("Quina entrada comprada és la més barata?",{esdeveniment:"s",euros:"n"},[EC],`.entrades_comprades | min_by(.preu_euros) | {esdeveniment: .esdeveniment, euros: .preu_euros}`);
E("Què és el pròxim que tenim comprat?",{esdeveniment:"s",dia:"d"},[EC],`[.entrades_comprades[] | select(.data >= "${DATE}")] | min_by(.data) | {esdeveniment: .esdeveniment, dia: .data}`);
E("Què vam veure dissabte passat?",{esdeveniment:"s"},[EC],`${first(EC,'.data == "2027-05-01"')} | {esdeveniment: .esdeveniment}`);
E("Què tenim aquesta setmana?",{plans:"l"},[EC],`{plans: ${lst(EC,'.data >= "2027-05-03" and .data <= "2027-05-09"',"esdeveniment")}}`);
E("D'aquí a tres dies, què tenim?",{esdeveniment:"s"},[EC],`${first(EC,'.data == "2027-05-08"')} | {esdeveniment: .esdeveniment}`);
E("On és el concert de la Cobla i quant va costar?",{lloc:"s",euros:"n"},[EC],`${first(EC,has("esdeveniment","cobla"))} | {lloc: .lloc, euros: .preu_euros}`);
E("Quant portem gastat entre entrades i viatge?",{entrades:"n",viatge:"n"},[EC,DF],`{entrades: ((.entrades_comprades | map(.preu_euros) | add) // 0), viatge: ((.despeses_fetes | map(.euros) | add) // 0)}`);
E("A quina fila seiem al Palau?",{fila:"i"},[],null);

// ---------- 6 excursions
const prop=[
{ruta:"Cim del Pedraforca",comarca:"Berguedà",km:14,desnivell:1100,proposada_per:"Àngel"},
{ruta:"Camí dels Bons Homes",comarca:"Berguedà",km:22,desnivell:700,proposada_per:"Òscar"},
{ruta:"Salt de Sallent",comarca:"Osona",km:6,desnivell:250,proposada_per:"Íngrid"},
{ruta:"Montserrat per Sant Jeroni",comarca:"Bages",km:11,desnivell:800,proposada_per:"Núria"},
{ruta:"Cap de Creus",comarca:"Alt Empordà",km:16,desnivell:400,proposada_per:"Èlia"},
{ruta:"Ruta del Ferro",comarca:"Ripollès",km:18,desnivell:350,proposada_per:"Úrsula"},
{ruta:"Estany de Sant Maurici",comarca:"Pallars Sobirà",km:12,desnivell:500,proposada_per:"Íngrid"},
{ruta:"Les Agudes del Montseny",comarca:"Vallès Oriental",km:13,desnivell:750,proposada_per:"Pau"},
{ruta:"Congost de Mont-rebei",comarca:"Noguera",km:9,desnivell:300,proposada_per:"Úrsula"}];
const rfet=[
{ruta:"Castell de Montgrí",comarca:"Baix Empordà",data:"2027-05-01",km:7,qui_hi_va:["Èlia","Pau"]},
{ruta:"Serra de Collserola",comarca:"Barcelonès",data:"2027-05-02",km:10,qui_hi_va:["Núria","Àngel","Òscar"]},
{ruta:"Camí de Ronda de Tossa",comarca:"Selva",data:"2027-04-24",km:9,qui_hi_va:["Èlia","Íngrid"]},
{ruta:"Puigmal",comarca:"Ripollès",data:"2027-04-10",km:15,qui_hi_va:["Àngel","Pau"]},
{ruta:"Fonts del Llobregat",comarca:"Berguedà",data:"2027-04-17",km:8,qui_hi_va:["Núria","Úrsula"]},
{ruta:"Matagalls",comarca:"Osona",data:"2027-03-28",km:12,qui_hi_va:["Òscar","Pau","Íngrid"]},
{ruta:"Sant Llorenç del Munt",comarca:"Vallès Occidental",data:"2027-05-04",km:11,qui_hi_va:["Úrsula","Èlia"]},
{ruta:"Cingles de Bertí",comarca:"Vallès Oriental",data:"2027-04-30",km:13,qui_hi_va:["Pau","Núria"]}];
tools.push({name:"Rutes d'excursió",queries:[
{name:"rutes_proposades",description:"Les rutes de muntanya que algú ha proposat i encara no hem fet: ruta, comarca, quilòmetres, desnivell en metres i qui l'ha proposada.",records:prop},
{name:"rutes_fetes",description:"Les rutes que ja hem fet: ruta, comarca, dia, quilòmetres i les persones que hi van anar.",records:rfet}]});
const RPR="rutes_proposades",RFE="rutes_fetes";
E("Quants quilòmetres té la ruta del Cap de Creus?",{km:"n"},[RPR],`${first(RPR,has("ruta","cap de creus"))} | {km: .km}`);
E("Quin desnivell hi ha al Pedraforca?",{metres:"n"},[RPR],`${first(RPR,has("ruta","pedraforca"))} | {metres: .desnivell}`);
E("A quina comarca és el Congost de Mont-rebei?",{comarca:"s"},[RPR],`${first(RPR,has("ruta","mont-rebei"))} | {comarca: .comarca}`);
E("Qui va proposar la ruta del Ferro?",{qui:"s"},[RPR],`${first(RPR,has("ruta","ferro"))} | {qui: .proposada_per}`);
E("Quan vam fer el Puigmal?",{dia:"d"},[RFE],`${first(RFE,has("ruta","puigmal"))} | {dia: .data}`);
E("Qui va anar als Cingles de Bertí?",{persones:"l"},[RFE],`${first(RFE,has("ruta","cingles"))} | {persones: .qui_hi_va}`);
E("Hem fet ja el Matagalls?",{feta:"b"},[RFE],`{feta: ((${cnt(RFE,has("ruta","matagalls"))}) > 0)}`);
E("Hem fet la ruta de Montserrat?",{feta:"b"},[RFE],`{feta: ((${cnt(RFE,has("ruta","montserrat"))}) > 0)}`);
E("Quantes rutes hem fet?",{total:"i"},[RFE],`{total: (.rutes_fetes | length)}`);
E("Quantes rutes hi ha apuntades per fer?",{total:"i"},[RPR],`{total: (.rutes_proposades | length)}`);
E("Quantes rutes ha proposat la Íngrid?",{total:"i"},[RPR],`{total: (${cnt(RPR,eq("proposada_per","íngrid"))})}`);
E("Quantes vegades ha sortit el Pau?",{total:"i"},[RFE],`{total: (${cnt(RFE,anyp("qui_hi_va","pau"))})}`);
E("Quantes rutes de més de 15 quilòmetres queden?",{total:"i"},[RPR],`{total: (${cnt(RPR,".km > 15")})}`);
E("Quants quilòmetres hem caminat?",{km:"n"},[RFE],`{km: ((.rutes_fetes | map(.km) | add) // 0)}`);
E("Quants quilòmetres va caminar la Núria?",{km:"n"},[RFE],`{km: (${sum(RFE,anyp("qui_hi_va","núria"),"km")})}`);
E("Quin desnivell tenen de mitjana les rutes proposades?",{mitjana:"n"},[RPR],`{mitjana: ([.rutes_proposades[] | .desnivell] | add / length)}`);
E("Quines rutes ha proposat l'Úrsula?",{rutes:"l"},[RPR],`{rutes: ${lst(RPR,eq("proposada_per","úrsula"),"ruta")}}`);
E("Quines rutes hi ha al Berguedà per fer?",{rutes:"l"},[RPR],`{rutes: ${lst(RPR,eq("comarca","berguedà"),"ruta")}}`);
E("Què ha fet l'Èlia?",{rutes:"l"},[RFE],`{rutes: ${lst(RFE,anyp("qui_hi_va","èlia"),"ruta")}}`);
E("Quina és la ruta més llarga que queda?",{ruta:"s",km:"n"},[RPR],`.rutes_proposades | max_by(.km) | {ruta: .ruta, km: .km}`);
E("Quina és la ruta més curta que hem fet?",{ruta:"s",km:"n"},[RFE],`.rutes_fetes | min_by(.km) | {ruta: .ruta, km: .km}`);
E("Quina va ser l'última sortida?",{ruta:"s",dia:"d"},[RFE],`[.rutes_fetes[] | select(.data <= "${DATE}")] | max_by(.data) | {ruta: .ruta, dia: .data}`);
E("On vam anar ahir?",{ruta:"s"},[RFE],`${first(RFE,'.data == "2027-05-04"')} | {ruta: .ruta}`);
E("Què vam fer diumenge passat?",{rutes:"l"},[RFE],`{rutes: ${lst(RFE,'.data == "2027-05-02"',"ruta")}}`);
E("Quantes sortides hem fet els últims 7 dies?",{total:"i"},[RFE],`{total: (${cnt(RFE,'.data >= "2027-04-29" and .data <= "2027-05-05"')})}`);
E("Quines rutes vam fer la setmana passada?",{rutes:"l"},[RFE],`{rutes: ${lst(RFE,'.data >= "2027-04-26" and .data <= "2027-05-02"',"ruta")}}`);
E("Quina ruta vam fer al març?",{ruta:"s"},[RFE],`${first(RFE,'.data >= "2027-03-01" and .data <= "2027-03-31"')} | {ruta: .ruta}`);
E("Quants quilòmetres hem fet i quantes rutes?",{km:"n",rutes:"i"},[RFE],`{km: ((.rutes_fetes | map(.km) | add) // 0), rutes: (.rutes_fetes | length)}`);
E("Quants quilòmetres hem caminat i quant portem gastat del viatge?",{km:"n",euros:"n"},[RFE,DF],`{km: ((.rutes_fetes | map(.km) | add) // 0), euros: ((.despeses_fetes | map(.euros) | add) // 0)}`);
E("Hi haurà neu al Pedraforca?",{neu:"b"},[],null);

// ---------- verify
const lowerAcc=s=>s.replace(/[ÈÀÒÚÍÉÓÇ]/g,c=>c.toLowerCase());
const all={};for(const t of tools)for(const q of t.queries)all[q.name]=JSON.parse(lowerAcc(JSON.stringify(q.records)));
let kept=[],dropped=0;
for(const e of ex){
 if(e.filter===null){kept.push(e);continue;}
 const inp={};for(const q of e.queries)inp[q]=all[q];
 const r=spawnSync("jq",["-c",e.filter],{input:JSON.stringify(inp)});
 const out=r.stdout.toString().trim();let ok=r.status===0;
 let o;try{o=JSON.parse(out)}catch{ok=false}
 if(ok){const ks=Object.keys(o).sort().join(),ps=Object.keys(e.schema.properties).sort().join();
  if(ks!==ps||Object.values(o).some(v=>v===null))ok=false;}
 console.log((ok?"":"FAIL ")+e.question+" => "+(out||r.stderr.toString().trim()));
 if(ok)kept.push(e);else dropped++;
}
fs.writeFileSync(__dirname+"/t36.json",JSON.stringify({date:DATE,tools,examples:kept},null,1));
console.log("done",kept.length,"dropped",dropped);
