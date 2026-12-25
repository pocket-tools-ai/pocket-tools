import json, subprocess, sys
DATE="2027-05-18"
def R(keys, rows): return [dict(zip(keys,r)) for r in rows]
F="encarrecs_foto";E="equip_estudi";I="comandes_impressio";RS="reserves_estudi";P="pagaments_clients";X="peces_exposicio"
data={
F:R("client tipus data euros hores urgent fotograf".split(),[
("Marta Puig","casament","2027-04-24",1200,9,False,"Sílvia"),
("Joan Ferrer","retrat","2027-05-03",180,2,False,"Pau"),
("Ajuntament de Vic","esdeveniment","2027-05-09",450,5,False,"Sílvia"),
("Núria Vidal","producte","2027-05-12",320,4,True,"Eulàlia"),
("Biel Soler","retrat","2027-05-17",150,1.5,True,"Pau"),
("Cooperativa del Camp","reportatge","2027-05-18",600,6,False,"Eulàlia"),
("Anna Roca","família","2027-05-20",220,2.5,False,"Sílvia"),
("Escola Mestral","orla","2027-05-22",380,3,False,"Pau"),
("Jordi Camps","casament","2027-06-05",1500,10,False,"Sílvia"),
("Hotel Montseny","producte","2027-05-26",540,6,True,"Eulàlia"),
("Laia Serra","retrat","2027-06-12",170,1,False,"Pau")]),
E:R("nom categoria valor tornat qui_ho_te revisio".split(),[
("Canon R5","càmera",3800,True,"estudi","2027-05-17"),
("Sony A7","càmera",2100,False,"Pau","2027-04-12"),
("Objectiu 50mm","òptica",450,True,"estudi","2027-05-18"),
("Objectiu 24-70","òptica",1300,False,"Eulàlia","2027-05-10"),
("Flaix Godox","llum",280,True,"estudi","2027-04-28"),
("Softbox gran","llum",160,False,"Sílvia","2027-05-04"),
("Trípode Manfrotto","suport",220,True,"estudi","2027-05-13"),
("Fons blanc","suport",90,True,"estudi","2027-04-20"),
("Dron Mavic","càmera",1100,False,"Pau","2027-05-11"),
("Reflector plegable","llum",45,True,"estudi","2027-05-16")]),
I:R("client format unitats preu entrega recollida".split(),[
("Marta Puig","àlbum",1,85,"2027-04-20",True),
("Escola Mestral","pòster",30,210,"2027-05-07",True),
("Anna Roca","quadre",2,96,"2027-05-12",True),
("Hotel Montseny","pòster",12,144,"2027-05-17",False),
("Joan Ferrer","còpia",20,40,"2027-05-18",False),
("Ajuntament de Vic","cartell",50,325,"2027-05-21",False),
("Núria Vidal","quadre",3,135,"2027-05-24",False),
("Biel Soler","còpia",15,30,"2027-05-14",True),
("Cooperativa del Camp","cartell",25,175,"2027-05-28",False),
("Laia Serra","àlbum",2,160,"2027-06-03",False),
("Jordi Camps","àlbum",3,255,"2027-06-10",False)]),
RS:R("dia qui sala hores fianca devolta".split(),[
("2027-04-15","Marta Puig","gran",3,60,True),
("2027-05-05","Oriol Pujol","petita",2,30,True),
("2027-05-11","Núria Vidal","gran",4,60,True),
("2027-05-14","Pau Giralt","petita",2.5,30,True),
("2027-05-18","Eulàlia Ribas","gran",5,60,False),
("2027-05-19","Biel Soler","petita",1.5,30,False),
("2027-05-22","Sílvia Costa","gran",6,80,False),
("2027-05-25","Pau Giralt","gran",3,60,False),
("2027-06-02","Anna Roca","petita",2,30,False),
("2027-06-09","Jordi Camps","gran",4,80,False)]),
P:R("client concepte euros venciment pagat".split(),[
("Marta Puig","casament",600,"2027-04-18",True),
("Jordi Camps","senyal",750,"2027-05-20",False),
("Hotel Montseny","producte",540,"2027-05-30",False),
("Ajuntament de Vic","esdeveniment",450,"2027-05-10",True),
("Núria Vidal","producte",320,"2027-05-14",True),
("Biel Soler","retrat",150,"2027-05-17",False),
("Anna Roca","família",220,"2027-05-25",False),
("Cooperativa del Camp","reportatge",300,"2027-05-18",False),
("Escola Mestral","orla",380,"2027-05-04",True),
("Joan Ferrer","retrat",90,"2027-05-08",True),
("Laia Serra","retrat",85,"2027-06-12",False)]),
X:R("titol autor any preu venuda penjada".split(),[
("Pluja a Olot","Sílvia Costa",2019,350,True,"2027-04-12"),
("El meu avi","Pau Giralt",2021,280,False,"2027-04-20"),
("Mar d'hivern","Eulàlia Ribas",2024,420,True,"2027-05-03"),
("Cims de Núria","Oriol Pujol",2018,500,False,"2027-05-08"),
("Taula parada","Sílvia Costa",2025,300,False,"2027-05-12"),
("Mercat de Vic","Pau Giralt",2023,260,True,"2027-05-17"),
("Hores baixes","Eulàlia Ribas",2026,610,False,"2027-05-18"),
("Nit al Ter","Oriol Pujol",2020,450,False,"2027-05-24"),
("Cara de pagès","Sílvia Costa",2022,380,True,"2027-05-27"),
("Dones del mercat","Pau Giralt",2017,220,False,"2027-06-01")]),
}
desc={
F:"Torna les feines de fotografia amb el client, el tipus de feina, la data, els euros que costa, les hores que dura, si és urgent i qui és el fotògraf.",
E:"Torna el material de l'estudi amb el nom, la categoria, el valor en euros, si ha tornat a l'estudi, qui el té ara i la data de l'última revisió.",
I:"Torna les comandes d'impressió amb el client, el format, les unitats, el preu en euros, la data d'entrega i si ja s'ha recollit.",
RS:"Torna les reserves de l'estudi amb el dia, qui reserva, la sala, les hores, la fiança en euros i si la fiança ja s'ha tornat.",
P:"Torna els pagaments dels clients amb el client, el concepte, els euros, la data de venciment i si ja ha pagat.",
X:"Torna les peces de l'exposició amb el títol, l'autor, l'any de l'obra, el preu, si s'ha venut i la data en què es penja.",
}
toolnames=[("Feines de fotografia",F),("Inventari d'equip",E),("Comandes d'impressió",I),("Reserves de l'estudi",RS),("Pagaments de clients",P),("Peces de l'exposició",X)]
tok={"@F":"."+F,"@E":"."+E,"@I":"."+I,"@R":"."+RS,"@P":"."+P,"@X":"."+X}
def sch(spec):
    pr={};req=[]
    for part in spec.split(","):
        n,t=part.split(":");req.append(n)
        if t=="n":pr[n]={"type":"number"}
        elif t=="i":pr[n]={"type":"integer"}
        elif t=="s":pr[n]={"type":"string"}
        elif t=="b":pr[n]={"type":"boolean"}
        elif t=="l":pr[n]={"type":"array","items":{"type":"string"}}
        elif t=="d":pr[n]={"type":"string","description":"AAAA-MM-DD"}
    return {"type":"object","properties":pr,"required":req}
ex=[]
def add(q,spec,qs,f):
    if f is None: ex.append({"question":q,"schema":sch(spec),"queries":[],"filter":None});return
    for k,v in tok.items(): f=f.replace(k,v)
    ex.append({"question":q,"schema":sch(spec),"queries":qs,"filter":f})
def w(a,b): return f'.{{}} >= "{a}" and .{{}} <= "{b}"'
def wk(field,a,b): return f'{field} >= "{a}" and {field} <= "{b}"'
def sumf(key,sel,out): return "{%s: (([%s | select(%s) | .%s] | add) // 0)}"%(out,"@@",sel,key)
def cnt(sel,out="total"): return "{%s: ([%s | select(%s)] | length)}"%(out,"@@",sel)
def S(tool,key,sel,out): return sumf(key,sel,out).replace("@@","@"+tool+"[]")
def C(tool,sel,out="total"): return cnt(sel,out).replace("@@","@"+tool+"[]")
def LS(tool,sel,key,out): return "{%s: [@%s[] | select(%s) | .%s]}"%(out,tool,sel,key)
def ONE(tool,sel,out,key): return 'first(@%s[] | select(%s)) | {%s: .%s}'%(tool,sel,out,key)
def has(field,txt): return '.%s | ascii_downcase | contains("%s")'%(field,txt)
def eq(field,txt): return '(.%s | ascii_downcase) == "%s"'%(field,txt)
def ne(field,txt): return '(.%s | ascii_downcase) != "%s"'%(field,txt)
def MX(tool,fn,f,body): return '@%s | %s(.%s) | %s'%(tool,fn,f,body)
def AVG(tool,sel,key,out): return '{%s: ([@%s[] | select(%s) | .%s] | add / length)}'%(out,tool,sel,key)
# date windows
TW=("2027-05-17","2027-05-23");NW=("2027-05-24","2027-05-30");LW=("2027-05-10","2027-05-16")
TM=("2027-05-01","2027-05-31");LM=("2027-04-01","2027-04-30");L7=("2027-05-11","2027-05-18")
def win(field,w_): return wk("."+field,*w_)
q=[F]
# ---------- T1 ----------
t="F"
add("Qui va fer la sessió del Biel?","fotograf:s",q,ONE(t,has("client","biel"),"fotograf","fotograf"))
add("Quant va costar el reportatge de la cooperativa?","euros:n",q,ONE(t,has("client","cooperativa"),"euros","euros"))
add("Quan és la feina de l'escola?","data:d",q,ONE(t,has("client","escola"),"data","data"))
add("Quants diners entraran per les feines de la Sílvia?","euros:n",q,S(t,"euros",eq("fotograf","sílvia"),"euros"))
add("Quantes feines porta la Sílvia?","total:i",q,C(t,eq("fotograf","sílvia")))
add("Quantes hores hi ha dedicat l'Eulàlia?","hores:n",q,S(t,"hores",eq("fotograf","eulàlia"),"hores"))
add("Quant sumen els urgents?","euros:n",q,S(t,"euros",".urgent","euros"))
add("Quants n'hi ha d'urgents?","total:i",q,C(t,".urgent"))
add("Quantes feines no corren pressa?","total:i",q,C(t,".urgent | not"))
add("Quant puja tot el que no són retrats?","euros:n",q,S(t,"euros",ne("tipus","retrat"),"euros"))
add("Quina és la feina que paga més i quant?","client:s,euros:n",q,MX(t,"max_by","euros","{client: .client, euros: .euros}"))
add("Quina és la que paga menys i quant?","client:s,euros:n",q,MX(t,"min_by","euros","{client: .client, euros: .euros}"))
add("Quina va ser l'última feina feta fins avui i de quin tipus era?","client:s,tipus:s",q,'[@F[] | select(.data <= "2027-05-18")] | max_by(.data) | {client: .client, tipus: .tipus}')
add("Quina és la feina més llunyana al calendari i quan és?","client:s,data:d",q,MX(t,"max_by","data","{client: .client, data: .data}"))
add("Quina sessió és la més curta i quantes hores dura?","client:s,hores:n",q,MX(t,"min_by","hores","{client: .client, hores: .hores}"))
add("Quantes feines tenim aquesta setmana?","total:i",q,C(t,win("data",TW)))
add("Quants diners entraran la setmana que ve?","euros:n",q,S(t,"euros",win("data",NW),"euros"))
add("Quant vam facturar el mes passat?","euros:n",q,S(t,"euros",win("data",LM),"euros"))
add("Quantes hores de feina tenim aquest mes?","hores:n",q,S(t,"hores",win("data",TM),"hores"))
add("Tenim res demà?","hi_ha:b",q,'{hi_ha: any(@F[]; .data == "2027-05-19")}')
add("Quantes feines hem fet els últims 7 dies?","total:i",q,C(t,win("data",L7)))
add("Quantes feines hi ha i quants diners fan en total?","total:i,euros:n",q,'{total: (@F | length), euros: (([@F[] | .euros] | add) // 0)}')
add("Quant val la feina del Jordi Camps i ja l'ha pagada?","euros:n,pagat:b",[F,P],'{euros: (first(@F[] | select(%s)) | .euros), pagat: (first(@P[] | select(%s)) | .pagat)}'%(has("client","jordi camps"),has("client","jordi camps")))
add("Quin color de fons va demanar el Biel?","color:s",[],None)
add("Què em queda per fer aquesta setmana?","clients:l",q,'{clients: [@F[] | select(.data >= "2027-05-18" and .data <= "2027-05-23") | .client]}')
add("Qui ens ha demanat un casament?","clients:l",q,LS(t,has("tipus","casament"),"client","clients"))
add("Quants seguidors té l'estudi a Instagram?","seguidors:i",[],None)
add("Quant cobrem de mitjana per un retrat?","euros:n",q,AVG(t,eq("tipus","retrat"),"euros","euros"))
add("Quantes feines no les porta la Sílvia?","total:i",q,C(t,ne("fotograf","sílvia")))
add("Quantes hores sumen els casaments?","hores:n",q,S(t,"hores",eq("tipus","casament"),"hores"))
# ---------- T2 ----------
t="E";q=[E]
add("Quant val el dron?","euros:n",q,ONE(t,has("nom","dron"),"euros","valor"))
add("Qui té ara el Sony?","qui:s",q,ONE(t,has("nom","sony"),"qui","qui_ho_te"))
add("Quan es va revisar el trípode?","data:d",q,ONE(t,has("nom","trípode"),"data","revisio"))
add("Quant val tot plegat?","euros:n",q,S(t,"valor","true","euros"))
add("Quants trastos tenim?","total:i",q,'{total: (@E | length)}')
add("Quants diners tenim en llums?","euros:n",q,S(t,"valor",eq("categoria","llum"),"euros"))
add("Quants objectes de llum hi ha?","total:i",q,C(t,eq("categoria","llum")))
add("Què no ha tornat encara?","noms:l",q,LS(t,".tornat | not","nom","noms"))
add("Quants no han tornat?","total:i",q,C(t,".tornat | not"))
add("Quant val el que encara no ha tornat?","euros:n",q,S(t,"valor",".tornat | not","euros"))
add("Què té fora algú que no sigui el Pau?","noms:l",q,LS(t,"(.tornat | not) and "+ne("qui_ho_te","pau"),"nom","noms"))
add("Quines coses que no siguin càmeres valen més de 1000 euros?","noms:l",q,LS(t,ne("categoria","càmera")+" and .valor > 1000","nom","noms"))
add("Quina peça val més i quant?","nom:s,euros:n",q,MX(t,"max_by","valor","{nom: .nom, euros: .valor}"))
add("Quina és la més barata i quant val?","nom:s,euros:n",q,MX(t,"min_by","valor","{nom: .nom, euros: .valor}"))
add("Quina cosa fa més temps que no es revisa i quan va ser?","nom:s,revisio:d",q,MX(t,"min_by","revisio","{nom: .nom, revisio: .revisio}"))
add("Què s'ha revisat més recentment?","nom:s",q,'[@E[] | select(.revisio <= "2027-05-18")] | max_by(.revisio) | {nom: .nom}')
add("Quantes coses s'han revisat aquesta setmana?","total:i",q,C(t,win("revisio",TW)))
add("Quants diners en material es va revisar la setmana passada?","euros:n",q,S(t,"valor",win("revisio",LW),"euros"))
add("Quantes coses s'han revisat aquest mes?","total:i",q,C(t,win("revisio",TM)))
add("Quant val el material que es va revisar el mes passat?","euros:n",q,S(t,"valor",win("revisio",LM),"euros"))
add("Quantes coses hem revisat els últims 7 dies?","total:i",q,C(t,win("revisio",L7)))
add("Què s'ha revisat avui?","noms:l",q,LS(t,'.revisio == "2027-05-18"',"nom","noms"))
add("Quantes coses hi ha i quantes han tornat?","total:i,tornats:i",q,'{total: (@E | length), tornats: ([@E[] | select(.tornat)] | length)}')
add("Quina és la peça més cara i qui la té?","nom:s,qui:s",q,MX(t,"max_by","valor","{nom: .nom, qui: .qui_ho_te}"))
add("Què té el Pau de material i quantes hores ha reservat l'estudi?","material:l,hores:n",[E,RS],'{material: [@E[] | select(%s) | .nom], hores: (([@R[] | select(%s) | .hores] | add) // 0)}'%(eq("qui_ho_te","pau"),has("qui","pau")))
add("Quin és el número de sèrie de la Canon?","serie:s",[],None)
add("Quant val de mitjana una òptica?","euros:n",q,AVG(t,eq("categoria","òptica"),"valor","euros"))
add("Quantes coses no són càmeres?","total:i",q,C(t,ne("categoria","càmera")))
add("Quants diners hi ha en material que ja és a l'estudi?","euros:n",q,S(t,"valor",".tornat","euros"))
add("Quant costa assegurar el dron?","euros:n",[],None)
# ---------- T3 ----------
t="I";q=[I]
add("Quan estarà llesta la comanda del Joan?","entrega:d",q,ONE(t,has("client","joan"),"entrega","entrega"))
add("Quant costa el que va demanar l'Anna?","euros:n",q,ONE(t,has("client","anna"),"euros","preu"))
add("Quin format ha triat el Jordi?","format:s",q,ONE(t,has("client","jordi"),"format","format"))
add("Quant val tot el que encara no han vingut a buscar?","euros:n",q,S(t,"preu",".recollida | not","euros"))
add("Quantes comandes encara no han passat a recollir?","total:i",q,C(t,".recollida | not"))
add("Quants exemplars sumen totes les comandes?","unitats:i",q,S(t,"unitats","true","unitats"))
add("Quantes comandes tenim?","total:i",q,'{total: (@I | length)}')
add("Quants pòsters hem d'imprimir?","unitats:i",q,S(t,"unitats",eq("format","pòster"),"unitats"))
add("Quantes comandes són de pòsters?","total:i",q,C(t,eq("format","pòster")))
add("Quant sumen les comandes que no són àlbums?","euros:n",q,S(t,"preu",ne("format","àlbum"),"euros"))
add("Qui ja ha recollit la seva comanda?","clients:l",q,LS(t,".recollida","client","clients"))
add("Quantes comandes ja s'han recollit?","total:i",q,C(t,".recollida"))
add("Quina és la comanda més grossa i de quants exemplars?","client:s,unitats:i",q,MX(t,"max_by","unitats","{client: .client, unitats: .unitats}"))
add("Quina és la comanda més barata i quant val?","client:s,euros:n",q,MX(t,"min_by","preu","{client: .client, euros: .preu}"))
add("Quina és la comanda més antiga que encara no han recollit i quan s'havia d'entregar?","client:s,entrega:d",q,'[@I[] | select(.recollida | not)] | min_by(.entrega) | {client: .client, entrega: .entrega}')
add("Què és el següent que toca entregar?","client:s",q,'[@I[] | select(.entrega >= "2027-05-18")] | min_by(.entrega) | {client: .client}')
add("Quina és l'última comanda de la cua i quant costa?","client:s,euros:n",q,MX(t,"max_by","entrega","{client: .client, euros: .preu}"))
add("Quantes comandes s'entreguen aquesta setmana?","total:i",q,C(t,win("entrega",TW)))
add("Quants diners sumen les comandes de la setmana que ve?","euros:n",q,S(t,"preu",win("entrega",NW),"euros"))
add("Quants exemplars s'han d'imprimir aquest mes?","unitats:i",q,S(t,"unitats",win("entrega",TM),"unitats"))
add("Quantes comandes es van entregar la setmana passada?","total:i",q,C(t,win("entrega",LW)))
add("Qui va tenir una comanda el mes passat?","clients:l",q,LS(t,win("entrega",LM),"client","clients"))
add("Quant van sumar les comandes dels últims 7 dies?","euros:n",q,S(t,"preu",win("entrega",L7),"euros"))
add("Què s'entrega avui?","clients:l",q,LS(t,'.entrega == "2027-05-18"',"client","clients"))
add("Quantes comandes tenim i quant sumen plegades?","total:i,euros:n",q,'{total: (@I | length), euros: (([@I[] | .preu] | add) // 0)}')
add("Quant costa de mitjana una comanda?","euros:n",q,'{euros: ([@I[] | .preu] | add / length)}')
add("Quant val la comanda de l'hotel i ja ens ha pagat?","euros:n,pagat:b",[I,P],'{euros: (first(@I[] | select(%s)) | .preu), pagat: (first(@P[] | select(%s)) | .pagat)}'%(has("client","hotel"),has("client","hotel")))
add("Quants exemplars queden per recollir?","unitats:i",q,S(t,"unitats",".recollida | not","unitats"))
add("Quin paper fem servir per als pòsters?","paper:s",[],None)
add("Quant tarda l'impressora a fer un pòster?","minuts:n",[],None)
# ---------- T4 ----------
t="R";q=[RS]
add("Quina sala té reservada el Biel?","sala:s",q,ONE(t,has("qui","biel"),"sala","sala"))
add("Quantes hores té reservades l'Eulàlia?","hores:n",q,ONE(t,has("qui","eulàlia"),"hores","hores"))
add("Quan ve la Sílvia?","dia:d",q,ONE(t,has("qui","sílvia"),"dia","dia"))
add("Quanta fiança tenim en joc?","euros:n",q,S(t,"fianca",".devolta | not","euros"))
add("Quantes fiances falten per tornar?","total:i",q,C(t,".devolta | not"))
add("Quantes hores d'estudi s'han llogat en total?","hores:n",q,S(t,"hores","true","hores"))
add("Quantes reserves hi ha?","total:i",q,'{total: (@R | length)}')
add("Quanta fiança hem cobrat per la sala gran?","euros:n",q,S(t,"fianca",eq("sala","gran"),"euros"))
add("Quantes reserves són de la sala petita?","total:i",q,C(t,eq("sala","petita")))
add("Quantes hores han reservat els que no són el Pau?","hores:n",q,S(t,"hores",has("qui","pau")+" | not","hores"))
add("Qui encara no ha rebut la fiança?","noms:l",q,LS(t,".devolta | not","qui","noms"))
add("Quines reserves de la sala gran encara no han passat?","noms:l",q,LS(t,eq("sala","gran")+' and .dia >= "2027-05-18"',"qui","noms"))
add("Quina és la reserva més llarga i de qui?","qui:s,hores:n",q,MX(t,"max_by","hores","{qui: .qui, hores: .hores}"))
add("Quina és la reserva més curta i de qui?","qui:s,hores:n",q,MX(t,"min_by","hores","{qui: .qui, hores: .hores}"))
add("Qui és el següent a venir?","qui:s",q,'[@R[] | select(.dia >= "2027-05-18")] | min_by(.dia) | {qui: .qui}')
add("Quina és la reserva més llunyana i quan és?","qui:s,dia:d",q,MX(t,"max_by","dia","{qui: .qui, dia: .dia}"))
add("Quina és la reserva més antiga i quan va ser?","qui:s,dia:d",q,MX(t,"min_by","dia","{qui: .qui, dia: .dia}"))
add("Quantes hores d'estudi hi ha aquesta setmana?","hores:n",q,S(t,"hores",win("dia",TW),"hores"))
add("Quanta fiança entrarà la setmana que ve?","euros:n",q,S(t,"fianca",win("dia",NW),"euros"))
add("Quantes hores es van llogar la setmana passada?","hores:n",q,S(t,"hores",win("dia",LW),"hores"))
add("Quantes hores hem llogat aquest mes?","hores:n",q,S(t,"hores",win("dia",TM),"hores"))
add("Quanta fiança vam cobrar el mes passat?","euros:n",q,S(t,"fianca",win("dia",LM),"euros"))
add("Qui ve demà?","noms:l",q,LS(t,'.dia == "2027-05-19"',"qui","noms"))
add("Quantes reserves hi ha hagut els últims 7 dies?","total:i",q,C(t,win("dia",L7)))
add("Quantes reserves hi ha i quantes hores fan?","total:i,hores:n",q,'{total: (@R | length), hores: (([@R[] | .hores] | add) // 0)}')
add("Quanta fiança falta tornar i de quantes reserves és?","euros:n,total:i",q,'{euros: (([@R[] | select(.devolta | not) | .fianca] | add) // 0), total: ([@R[] | select(.devolta | not)] | length)}')
add("Quantes hores dura de mitjana una reserva?","hores:n",q,'{hores: ([@R[] | .hores] | add / length)}')
add("Quina és la contrasenya de la porta?","contrasenya:s",[],None)
add("Quanta fiança sumen les reserves que no són de la sala gran?","euros:n",q,S(t,"fianca",ne("sala","gran"),"euros"))
add("Quant costa llogar l'estudi per hora?","euros:n",[],None)
# ---------- T5 ----------
t="P";q=[P]
add("Quant ha de pagar l'Anna?","euros:n",q,ONE(t,has("client","anna"),"euros","euros"))
add("Quan venç el pagament de la Laia?","venciment:d",q,ONE(t,has("client","laia"),"venciment","venciment"))
add("Per què paga el Jordi?","concepte:s",q,ONE(t,has("client","jordi"),"concepte","concepte"))
add("Quants diners entraran encara?","euros:n",q,S(t,"euros",".pagat | not","euros"))
add("Quants clients no han pagat?","total:i",q,C(t,".pagat | not"))
add("Quant hem cobrat ja?","euros:n",q,S(t,"euros",".pagat","euros"))
add("Quant puja tot plegat?","euros:n",q,S(t,"euros","true","euros"))
add("Quants han pagat?","total:i",q,C(t,".pagat"))
add("Qui s'ha endarrerit?","noms:l",q,LS(t,'(.pagat | not) and .venciment < "2027-05-18"',"client","noms"))
add("Quant ens deuen dels que ja han passat de data?","euros:n",q,S(t,"euros",'(.pagat | not) and .venciment < "2027-05-18"',"euros"))
add("Quant sumen els pagaments que no són retrats?","euros:n",q,S(t,"euros",ne("concepte","retrat"),"euros"))
add("Quins clients no han pagat i no són de retrat?","noms:l",q,LS(t,"(.pagat | not) and "+ne("concepte","retrat"),"client","noms"))
add("Quin és el pagament més gros i de qui?","client:s,euros:n",q,MX(t,"max_by","euros","{client: .client, euros: .euros}"))
add("Quin és el més petit i de qui?","client:s,euros:n",q,MX(t,"min_by","euros","{client: .client, euros: .euros}"))
add("Quin pagament venç més tard i quan?","client:s,venciment:d",q,MX(t,"max_by","venciment","{client: .client, venciment: .venciment}"))
add("Quin va vèncer primer i quan?","client:s,venciment:d",q,MX(t,"min_by","venciment","{client: .client, venciment: .venciment}"))
add("Quants diners vencen aquesta setmana?","euros:n",q,S(t,"euros",win("venciment",TW),"euros"))
add("Quants pagaments vencen la setmana que ve?","total:i",q,C(t,win("venciment",NW)))
add("Quant vencia la setmana passada?","euros:n",q,S(t,"euros",win("venciment",LW),"euros"))
add("Quant ens falta cobrar aquest mes?","euros:n",q,S(t,"euros",win("venciment",TM)+" and (.pagat | not)","euros"))
add("Quants pagaments vencien el mes passat?","total:i",q,C(t,win("venciment",LM)))
add("Quants pagaments han vençut els últims 7 dies?","total:i",q,C(t,win("venciment",L7)))
add("Qui ha de pagar avui?","noms:l",q,LS(t,'.venciment == "2027-05-18"',"client","noms"))
add("Quants n'hi ha d'impagats i quant sumen?","total:i,euros:n",q,'{total: ([@P[] | select(.pagat | not)] | length), euros: (([@P[] | select(.pagat | not) | .euros] | add) // 0)}')
add("Quant hem cobrat i quant falta?","cobrat:n,pendent:n",q,'{cobrat: (([@P[] | select(.pagat) | .euros] | add) // 0), pendent: (([@P[] | select(.pagat | not) | .euros] | add) // 0)}')
add("Què va demanar la Marta i ja ho ha pagat?","tipus:s,pagat:b",[F,P],'{tipus: (first(@F[] | select(%s)) | .tipus), pagat: (first(@P[] | select(%s)) | .pagat)}'%(has("client","marta"),has("client","marta")))
add("Quant paga de mitjana cada client?","euros:n",q,'{euros: ([@P[] | .euros] | add / length)}')
add("Quin banc fa servir el Jordi?","banc:s",[],None)
add("Quants clients han pagat que no siguin retrats?","total:i",q,C(t,".pagat and "+ne("concepte","retrat")))
add("Quin percentatge d'IVA hi ha a les factures?","iva:n",[],None)
# ---------- T6 ----------
t="X";q=[X]
add("Quant val el Mar d'hivern?","euros:n",q,ONE(t,has("titol","mar d'hivern"),"euros","preu"))
add("Qui ha fet Cims de Núria?","autor:s",q,ONE(t,has("titol","cims de núria"),"autor","autor"))
add("De quin any és la peça del mercat de Vic?","any:i",q,ONE(t,has("titol","mercat de vic"),"any","any"))
add("Quants diners hem tret de les vendes?","euros:n",q,S(t,"preu",".venuda","euros"))
add("Quantes peces s'han venut?","total:i",q,C(t,".venuda"))
add("Quantes peces queden per vendre?","total:i",q,C(t,".venuda | not"))
add("Quant valen les que encara no s'han venut?","euros:n",q,S(t,"preu",".venuda | not","euros"))
add("Quant val tot el que penja?","euros:n",q,S(t,"preu","true","euros"))
add("Quant sumen les peces de la Sílvia?","euros:n",q,S(t,"preu",has("autor","sílvia"),"euros"))
add("Quantes peces té la Sílvia?","total:i",q,C(t,has("autor","sílvia")))
add("Quantes peces no són del Pau?","total:i",q,C(t,has("autor","pau")+" | not"))
add("Quines no s'han venut i no són de la Sílvia?","titols:l",q,LS(t,"(.venuda | not) and ("+has("autor","sílvia")+" | not)","titol","titols"))
add("Quina és la que val més i de quin any és?","titol:s,any:i",q,MX(t,"max_by","preu","{titol: .titol, any: .any}"))
add("Quina és la més barata i quant val?","titol:s,preu:n",q,MX(t,"min_by","preu","{titol: .titol, preu: .preu}"))
add("Quina és la peça més antiga i de qui?","titol:s,autor:s",q,MX(t,"min_by","any","{titol: .titol, autor: .autor}"))
add("Quina és la peça més nova?","titol:s",q,MX(t,"max_by","any","{titol: .titol}"))
add("Quina es va penjar l'última fins avui i quan?","titol:s,penjada:d",q,'[@X[] | select(.penjada <= "2027-05-18")] | max_by(.penjada) | {titol: .titol, penjada: .penjada}')
add("Quina és l'última que s'ha de penjar i quan?","titol:s,penjada:d",q,MX(t,"max_by","penjada","{titol: .titol, penjada: .penjada}"))
add("Quant valen les peces que es pengen aquesta setmana?","euros:n",q,S(t,"preu",win("penjada",TW),"euros"))
add("Quantes peces entren la setmana que ve?","total:i",q,C(t,win("penjada",NW)))
add("Quant sumen les que es van penjar la setmana passada?","euros:n",q,S(t,"preu",win("penjada",LW),"euros"))
add("Quant valen les que es pengen aquest mes?","euros:n",q,S(t,"preu",win("penjada",TM),"euros"))
add("Quantes peces es van penjar el mes passat?","total:i",q,C(t,win("penjada",LM)))
add("Quantes peces s'han penjat els últims 7 dies?","total:i",q,C(t,win("penjada",L7)))
add("Què es penja avui?","titols:l",q,LS(t,'.penjada == "2027-05-18"',"titol","titols"))
add("Quantes peces hi ha i quant valen totes?","total:i,euros:n",q,'{total: (@X | length), euros: (([@X[] | .preu] | add) // 0)}')
add("Quan ve la Sílvia a l'estudi i quantes peces té penjades?","dia:d,peces:i",[RS,X],'{dia: (first(@R[] | select(%s)) | .dia), peces: ([@X[] | select(%s)] | length)}'%(has("qui","sílvia"),has("autor","sílvia")))
add("Quant val de mitjana una peça?","euros:n",q,'{euros: ([@X[] | .preu] | add / length)}')
add("Quanta gent ha vingut a veure l'exposició?","visitants:i",[],None)
add("Quin horari té l'exposició?","horari:s",[],None)
# ---------- write & verify ----------
out={"date":DATE,"tools":[{"name":n,"queries":[{"name":k,"description":desc[k],"records":data[k]}]} for n,k in toolnames],"examples":[]}
keep=[];dropped=0
for e in ex:
    if e["filter"] is None: keep.append(e);continue
    inp={k:data[k] for k in e["queries"]}
    r=subprocess.run(["jq","-c",e["filter"]],input=json.dumps(inp),capture_output=True,text=True)
    ok=r.returncode==0
    if ok:
        o=json.loads(r.stdout)
        ok=isinstance(o,dict) and set(o)==set(e["schema"]["properties"]) and all(v is not None for v in o.values())
    print(("OK  " if ok else "BAD ")+e["question"],"=>",r.stdout.strip() if ok else r.stderr.strip()+r.stdout.strip())
    if ok: keep.append(e)
    else: dropped+=1
out["examples"]=keep
json.dump(out,open("/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/t54.json","w"),ensure_ascii=False,indent=1)
print("done",len(keep),"dropped",dropped,"total",len(ex))
