const R = String.raw;
const tools = [], examples = [];
const ex = (question, schema, queries, filter) => examples.push({ question, schema, queries, filter });

// ---------- Tool 1: Assemblea del barri ----------
tools.push({ name: "Assemblea del barri", queries: [
 { name: "acords_assemblea", description: "Llista dels acords de l'assemblea del barri, amb el text de l'acord, la data límit, qui se n'encarrega, l'estat (fet, en curs o pendent) i els vots a favor.",
  records: [
  {acord:"Pintar la façana de la plaça",data_limit:"2026-08-20",responsable:"Montserrat Puig",estat:"fet",vots_a_favor:42},
  {acord:"Comprar bancs per al parc",data_limit:"2026-08-27",responsable:"Jordi Ferrer",estat:"en curs",vots_a_favor:35},
  {acord:"Organitzar la festa major",data_limit:"2026-09-03",responsable:"Núria Soler",estat:"fet",vots_a_favor:51},
  {acord:"Demanar més il·luminació al carrer",data_limit:"2026-09-10",responsable:"Jordi Ferrer",estat:"pendent",vots_a_favor:28},
  {acord:"Fer un horari de silenci a la nit",data_limit:"2026-09-17",responsable:"Pau Vidal",estat:"en curs",vots_a_favor:39},
  {acord:"Instal·lar un contenidor de compost",data_limit:"2026-09-22",responsable:"Montserrat Puig",estat:"pendent",vots_a_favor:33},
  {acord:"Reparar la porta del local",data_limit:"2026-09-24",responsable:"Pau Vidal",estat:"pendent",vots_a_favor:25},
  {acord:"Crear un grup de menjar compartit",data_limit:"2026-10-01",responsable:"Núria Soler",estat:"pendent",vots_a_favor:47},
  {acord:"Reservar la plaça per al mercat",data_limit:"2026-10-08",responsable:"Laia Roca",estat:"pendent",vots_a_favor:44},
  {acord:"Pressupost de la castanyada",data_limit:"2026-10-22",responsable:"Laia Roca",estat:"pendent",vots_a_favor:30}]},
 { name: "reunions_assemblea", description: "Llista de les assemblees del barri, passades i properes, amb la data, el lloc, quanta gent ha confirmat i qui les ha convocades.",
  records: [
  {data:"2026-08-19",lloc:"Local del barri",confirmats:38,convocada_per:"Jordi Ferrer"},
  {data:"2026-09-02",lloc:"Pati de l'escola",confirmats:55,convocada_per:"Núria Soler"},
  {data:"2026-09-16",lloc:"Local del barri",confirmats:41,convocada_per:"Pau Vidal"},
  {data:"2026-09-23",lloc:"Plaça Major",confirmats:29,convocada_per:"Laia Roca"},
  {data:"2026-10-07",lloc:"Local del barri",confirmats:36,convocada_per:"Montserrat Puig"},
  {data:"2026-10-14",lloc:"Pati de l'escola",confirmats:44,convocada_per:"Jordi Ferrer"},
  {data:"2026-10-28",lloc:"Plaça Major",confirmats:22,convocada_per:"Núria Soler"}]}]});

ex("Qui s'encarrega de pintar la façana?","responsable:s",["acords_assemblea"],R`first(.acords_assemblea[] | select(.acord | ascii_downcase | contains("façana"))) | {responsable: .responsable}`);
ex("Quanta gent va votar a favor dels bancs del parc?","vots:i",["acords_assemblea"],R`first(.acords_assemblea[] | select(.acord | ascii_downcase | contains("bancs"))) | {vots: .vots_a_favor}`);
ex("Com va lo del compost?","estat:s",["acords_assemblea"],R`first(.acords_assemblea[] | select(.acord | ascii_downcase | contains("compost"))) | {estat: .estat}`);
ex("Per quan s'havia de tenir feta la festa major?","data_limit:d",["acords_assemblea"],R`first(.acords_assemblea[] | select(.acord | ascii_downcase | contains("festa major"))) | {data_limit: .data_limit}`);
ex("On és l'assemblea del 14 d'octubre?","lloc:s",["reunions_assemblea"],R`first(.reunions_assemblea[] | select(.data == "2026-10-14")) | {lloc: .lloc}`);
ex("Qui va convocar l'assemblea del 16 de setembre?","convocada_per:s",["reunions_assemblea"],R`first(.reunions_assemblea[] | select(.data == "2026-09-16")) | {convocada_per: .convocada_per}`);
ex("Quanta gent s'ha apuntat a l'assemblea del 7 d'octubre?","confirmats:i",["reunions_assemblea"],R`first(.reunions_assemblea[] | select(.data == "2026-10-07")) | {confirmats: .confirmats}`);
ex("Quants acords ens queden pendents?","total:i",["acords_assemblea"],R`{total: ([.acords_assemblea[] | select(.estat == "pendent")] | length)}`);
ex("Quants acords tenim en total?","total:i",["acords_assemblea"],R`{total: (.acords_assemblea | length)}`);
ex("Quantes assemblees hi ha a la plaça major?","total:i",["reunions_assemblea"],R`{total: ([.reunions_assemblea[] | select((.lloc | ascii_downcase) == "plaça major")] | length)}`);
ex("Quants acords té assignats la Laia?","total:i",["acords_assemblea"],R`{total: ([.acords_assemblea[] | select(.responsable | ascii_downcase | contains("laia"))] | length)}`);
ex("Quants vots a favor sumen els acords que ja estan fets?","vots:i",["acords_assemblea"],R`{vots: (([.acords_assemblea[] | select(.estat == "fet") | .vots_a_favor] | add) // 0)}`);
ex("Quants vots a favor té un acord de mitjana?","mitjana:n",["acords_assemblea"],R`{mitjana: ([.acords_assemblea[] | .vots_a_favor] | add / length)}`);
ex("Quanta gent hi ha apuntada en total a les assemblees que vénen?","confirmats:i",["reunions_assemblea"],R`{confirmats: (([.reunions_assemblea[] | select(.data >= "2026-09-25") | .confirmats] | add) // 0)}`);
ex("Quanta gent de mitjana ve a les assemblees de la plaça?","mitjana:n",["reunions_assemblea"],R`{mitjana: ([.reunions_assemblea[] | select((.lloc | ascii_downcase) == "plaça major") | .confirmats] | add / length)}`);
ex("Quins acords porta en Jordi?","acords:a",["acords_assemblea"],R`{acords: [.acords_assemblea[] | select(.responsable | ascii_downcase | contains("jordi")) | .acord]}`);
ex("Què té pendent el Pau?","acords:a",["acords_assemblea"],R`{acords: [.acords_assemblea[] | select((.estat == "pendent") and (.responsable | ascii_downcase | contains("pau"))) | .acord]}`);
ex("On hem fet assemblees?","llocs:a",["reunions_assemblea"],R`{llocs: ([.reunions_assemblea[] | .lloc] | unique)}`);
ex("Quins acords han passat de 40 vots?","acords:a",["acords_assemblea"],R`{acords: [.acords_assemblea[] | select(.vots_a_favor > 40) | .acord]}`);
ex("Quin és l'acord que més gent ha recolzat?","acord:s,vots:i",["acords_assemblea"],R`.acords_assemblea | max_by(.vots_a_favor) | {acord: .acord, vots: .vots_a_favor}`);
ex("Quan i on és la propera assemblea?","data:d,lloc:s",["reunions_assemblea"],R`[.reunions_assemblea[] | select(.data >= "2026-09-24")] | min_by(.data) | {data: .data, lloc: .lloc}`);
ex("On va ser l'última assemblea?","lloc:s",["reunions_assemblea"],R`[.reunions_assemblea[] | select(.data <= "2026-09-24")] | max_by(.data) | {lloc: .lloc}`);
ex("Què s'ha de tenir enllestit aquesta setmana?","acords:a",["acords_assemblea"],R`{acords: [.acords_assemblea[] | select(.data_limit >= "2026-09-21" and .data_limit <= "2026-09-27") | .acord]}`);
ex("Hi ha assemblea demà?","hi_ha_assemblea:b",["reunions_assemblea"],R`{hi_ha_assemblea: any(.reunions_assemblea[]; .data == "2026-09-25")}`);
ex("Quants acords caduquen la setmana que ve?","total:i",["acords_assemblea"],R`{total: ([.acords_assemblea[] | select(.data_limit >= "2026-09-28" and .data_limit <= "2026-10-04")] | length)}`);
ex("Quants vots a favor sumen els acords d'aquest mes?","vots:i",["acords_assemblea"],R`{vots: (([.acords_assemblea[] | select(.data_limit >= "2026-09-01" and .data_limit <= "2026-09-30") | .vots_a_favor] | add) // 0)}`);
ex("Quants acords estan pendents i quants fets?","pendents:i,fets:i",["acords_assemblea"],R`{pendents: ([.acords_assemblea[] | select(.estat == "pendent")] | length), fets: ([.acords_assemblea[] | select(.estat == "fet")] | length)}`);
ex("Quan és la propera assemblea i quanta gent hi ha apuntada?","data:d,confirmats:i",["reunions_assemblea"],R`[.reunions_assemblea[] | select(.data >= "2026-09-24")] | min_by(.data) | {data: .data, confirmats: .confirmats}`);
ex("Quants acords pendents hi ha i quantes parcel·les de l'hort no han pagat?","acords_pendents:i,parceles_sense_pagar:i",["acords_assemblea","parceles_hort"],R`{acords_pendents: ([.acords_assemblea[] | select(.estat == "pendent")] | length), parceles_sense_pagar: ([.parceles_hort[] | select(.quota_pagada == false)] | length)}`);
ex("Quin és el telèfon del president de l'assemblea?","telefon:s",[],null);

// ---------- Tool 2: Incidències de l'edifici ----------
tools.push({ name: "Incidències de l'edifici", queries: [
 { name: "incidencies_edifici", description: "Llista d'incidències de l'edifici, amb la descripció, el pis, la data de l'avís, l'estat (oberta, en revisió o resolta), el cost en euros (estimat o final) i qui va avisar.",
  records: [
  {descripcio:"Llum de l'escala cremat",pis:"3r 1a",data:"2026-08-18",estat:"resolta",cost_euros:12,avisat_per:"Marta Cases"},
  {descripcio:"Gotera al sostre del replà",pis:"2n 2a",data:"2026-08-25",estat:"resolta",cost_euros:240,avisat_per:"Joan Serra"},
  {descripcio:"Ascensor encallat",pis:"5è 1a",data:"2026-09-01",estat:"resolta",cost_euros:180,avisat_per:"Anna Mas"},
  {descripcio:"Porta del carrer no tanca",pis:"baixos",data:"2026-09-08",estat:"en revisió",cost_euros:95,avisat_per:"Marta Cases"},
  {descripcio:"Cable de la llum penjant al pati",pis:"1r 1a",data:"2026-09-10",estat:"resolta",cost_euros:60,avisat_per:"Pau Vidal"},
  {descripcio:"Pudor de clavegueram al garatge",pis:"soterrani",data:"2026-09-14",estat:"oberta",cost_euros:420,avisat_per:"Joan Serra"},
  {descripcio:"Timbre del portal espatllat",pis:"baixos",data:"2026-09-18",estat:"oberta",cost_euros:35,avisat_per:"Pau Vidal"},
  {descripcio:"Gotera a la terrassa comunitària",pis:"àtic",data:"2026-09-21",estat:"en revisió",cost_euros:300,avisat_per:"Anna Mas"},
  {descripcio:"Ascensor fa sorolls estranys",pis:"5è 1a",data:"2026-09-23",estat:"oberta",cost_euros:210,avisat_per:"Laia Roca"},
  {descripcio:"Vidre trencat al portal",pis:"baixos",data:"2026-09-24",estat:"oberta",cost_euros:150,avisat_per:"Marta Cases"}]}]});
const I = ".incidencies_edifici";
ex("De quin pis és la gotera del replà?","pis:s",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("replà"))) | {pis: .pis}`);
ex("Quant ens costarà arreglar el timbre?","euros:n",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("timbre"))) | {euros: .cost_euros}`);
ex("Qui va avisar del soroll de l'ascensor?","qui:s",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("sorolls"))) | {qui: .avisat_per}`);
ex("En quin punt està lo del vidre del portal?","estat:s",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("vidre"))) | {estat: .estat}`);
ex("Quin dia van avisar del llum de l'escala?","data:d",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("llum de l'escala"))) | {data: .data}`);
ex("Què passa al soterrani?","descripcio:s",["incidencies_edifici"],R`first(.incidencies_edifici[] | select((.pis | ascii_downcase) == "soterrani")) | {descripcio: .descripcio}`);
ex("La gotera de la terrassa, ja està arreglada?","resolta:b",["incidencies_edifici"],R`first(.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("terrassa"))) | {resolta: (.estat == "resolta")}`);
ex("Quantes incidències hi ha obertes?","total:i",["incidencies_edifici"],R`{total: ([.incidencies_edifici[] | select(.estat == "oberta")] | length)}`);
ex("Quants avisos ha fet la Marta?","total:i",["incidencies_edifici"],R`{total: ([.incidencies_edifici[] | select(.avisat_per | ascii_downcase | contains("marta"))] | length)}`);
ex("Quantes incidències tenim apuntades?","total:i",["incidencies_edifici"],R`{total: (.incidencies_edifici | length)}`);
ex("Quantes coses van mal als baixos?","total:i",["incidencies_edifici"],R`{total: ([.incidencies_edifici[] | select((.pis | ascii_downcase) == "baixos")] | length)}`);
ex("Quants diners hem gastat en arreglar el que ja està resolt?","euros:n",["incidencies_edifici"],R`{euros: (([.incidencies_edifici[] | select(.estat == "resolta") | .cost_euros] | add) // 0)}`);
ex("Quant sumen les incidències obertes?","euros:n",["incidencies_edifici"],R`{euros: (([.incidencies_edifici[] | select(.estat == "oberta") | .cost_euros] | add) // 0)}`);
ex("Quant costa una incidència de mitjana?","mitjana:n",["incidencies_edifici"],R`{mitjana: ([.incidencies_edifici[] | .cost_euros] | add / length)}`);
ex("Quants euros sumen els avisos de l'Anna?","euros:n",["incidencies_edifici"],R`{euros: (([.incidencies_edifici[] | select(.avisat_per | ascii_downcase | contains("anna")) | .cost_euros] | add) // 0)}`);
ex("Què falla al cinquè?","descripcions:a",["incidencies_edifici"],R`{descripcions: [.incidencies_edifici[] | select(.pis | ascii_downcase | contains("5è")) | .descripcio]}`);
ex("Quines incidències costen més de 200 euros?","descripcions:a",["incidencies_edifici"],R`{descripcions: [.incidencies_edifici[] | select(.cost_euros > 200) | .descripcio]}`);
ex("Qui ha avisat d'alguna cosa que encara està oberta?","noms:a",["incidencies_edifici"],R`{noms: ([.incidencies_edifici[] | select(.estat == "oberta") | .avisat_per] | unique)}`);
ex("A quins pisos tenim goteres?","pisos:a",["incidencies_edifici"],R`{pisos: [.incidencies_edifici[] | select(.descripcio | ascii_downcase | contains("gotera")) | .pis]}`);
ex("Quina és la incidència més cara?","descripcio:s,euros:n",["incidencies_edifici"],R`.incidencies_edifici | max_by(.cost_euros) | {descripcio: .descripcio, euros: .cost_euros}`);
ex("Què és el darrer que ens han avisat?","descripcio:s,data:d",["incidencies_edifici"],R`[.incidencies_edifici[] | select(.data <= "2026-09-24")] | max_by(.data) | {descripcio: .descripcio, data: .data}`);
ex("Quina és la incidència més antiga?","descripcio:s,data:d",["incidencies_edifici"],R`.incidencies_edifici | min_by(.data) | {descripcio: .descripcio, data: .data}`);
ex("Què han avisat aquesta setmana?","descripcions:a",["incidencies_edifici"],R`{descripcions: [.incidencies_edifici[] | select(.data >= "2026-09-21" and .data <= "2026-09-27") | .descripcio]}`);
ex("Què ha passat avui a l'edifici?","descripcions:a",["incidencies_edifici"],R`{descripcions: [.incidencies_edifici[] | select(.data == "2026-09-24") | .descripcio]}`);
ex("Quants avisos va haver-hi la setmana passada?","total:i",["incidencies_edifici"],R`{total: ([.incidencies_edifici[] | select(.data >= "2026-09-14" and .data <= "2026-09-20")] | length)}`);
ex("Quants euros sumen les incidències d'aquest mes?","euros:n",["incidencies_edifici"],R`{euros: (([.incidencies_edifici[] | select(.data >= "2026-09-01" and .data <= "2026-09-30") | .cost_euros] | add) // 0)}`);
ex("Quantes incidències hi ha obertes i quant sumen?","total:i,euros:n",["incidencies_edifici"],R`{total: ([.incidencies_edifici[] | select(.estat == "oberta")] | length), euros: (([.incidencies_edifici[] | select(.estat == "oberta") | .cost_euros] | add) // 0)}`);
ex("Quin és l'arreglo més car i qui n'ha avisat?","descripcio:s,avisat_per:s",["incidencies_edifici"],R`.incidencies_edifici | max_by(.cost_euros) | {descripcio: .descripcio, avisat_per: .avisat_per}`);
ex("Quantes incidències obertes hi ha i qui neteja l'escala aquesta setmana?","incidencies_obertes:i,qui_neteja:s",["incidencies_edifici","torns_neteja"],R`{incidencies_obertes: ([.incidencies_edifici[] | select(.estat == "oberta")] | length), qui_neteja: (first(.torns_neteja[] | select(.setmana_inici == "2026-09-21")) | .qui)}`);
ex("Quin és el telèfon del lampista?","telefon:s",[],null);

module.exports = { tools, examples };
