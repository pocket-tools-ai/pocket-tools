import json, subprocess, sys
D = "/home/guillem/projects/einesdebutxaca/crates/local-ai/spike/plan/wave5/"
def R(keys, rows): return [dict(zip(keys, r)) for r in rows]

assajos = R(["data","lloc","persones","castells_provats","pisos_maxim","es_general"], [
 ["2027-02-11","Local",38,3,6,False],["2027-02-13","Plaça",62,5,8,True],["2027-02-18","Local",41,4,6,False],
 ["2027-02-20","Plaça",70,6,9,True],["2027-02-25","Local",35,2,5,False],["2027-02-27","Pavelló",58,5,8,True],
 ["2027-03-04","Local",44,4,7,False],["2027-03-06","Plaça",66,6,9,True],["2027-03-08","Local",40,3,6,False],
 ["2027-03-09","Pavelló",52,4,7,False]])
verema = R(["data","parcella","quilos","caixes","collidors","ha_plogut"], [
 ["2027-02-12","Costers",820,41,6,False],["2027-02-14","Vinya Vella",540,27,5,False],["2027-02-17","Pla del Mas",1100,55,8,False],
 ["2027-02-21","Costers",960,48,7,True],["2027-02-24","Vinya Vella",610,31,5,False],["2027-02-28","Pla del Mas",1250,62,9,False],
 ["2027-03-02","Costers",700,35,6,True],["2027-03-05","Vinya Vella",480,24,4,True],["2027-03-08","Pla del Mas",1380,69,10,False],
 ["2027-03-09","Costers",890,45,7,False]])
plantes = R(["data","planta","aigua_ml","adob_grams","alcada_cm"], [
 ["2027-02-10","Ficus",300,0,85],["2027-02-13","Monstera",450,5,120],["2027-02-16","Aloe",100,0,40],
 ["2027-02-19","Ficus",350,4,86],["2027-02-23","Orquidia",150,2,35],["2027-02-26","Monstera",500,6,122],
 ["2027-03-01","Pothos",250,3,60],["2027-03-03","Ficus",320,0,87],["2027-03-07","Orquidia",180,2,36],
 ["2027-03-09","Monstera",480,5,125]])
recollides = R(["data","lloc","quilos","caixes","voluntaris","campanya"], [
 ["2027-02-12","Bonpreu",310,18,5,False],["2027-02-14","Escola",180,10,3,False],["2027-02-19","Parroquia",220,12,4,False],
 ["2027-02-21","Bonpreu",290,16,5,False],["2027-02-26","Escola",450,25,9,True],["2027-02-28","Bonpreu",520,30,10,True],
 ["2027-03-02","Parroquia",200,11,4,False],["2027-03-05","Escola",240,13,4,False],["2027-03-06","Bonpreu",330,19,6,False],
 ["2027-03-08","Parroquia",260,14,5,False]])
bici = R(["data","motiu","km","minuts","temperatura","amb_pluja"], [
 ["2027-02-10","feina",12,38,6,False],["2027-02-12","feina",13,41,5,False],["2027-02-14","oci",35,118,11,False],
 ["2027-02-17","feina",14,46,4,True],["2027-02-22","compres",6,22,9,False],["2027-02-25","feina",12,37,8,False],
 ["2027-02-28","oci",42,135,12,False],["2027-03-03","feina",13,44,5,True],["2027-03-06","oci",28,95,10,False],
 ["2027-03-08","feina",12,39,7,False]])
aport = R(["data","familia","aniversariat","euros","nens","pagat_en_ma"], [
 ["2027-02-11","Garcia","Pau",10,1,False],["2027-02-11","Puig","Pau",20,2,True],["2027-02-13","Soler","Pau",10,1,False],
 ["2027-02-18","Garcia","Laia",12,1,False],["2027-02-18","Roca","Laia",24,2,True],["2027-02-25","Puig","Laia",24,2,False],
 ["2027-03-01","Soler","Nil",15,1,False],["2027-03-02","Roca","Nil",30,2,True],["2027-03-05","Garcia","Nil",15,1,False],
 ["2027-03-08","Puig","Nil",30,2,False]])

tools = [
 ("Assajos de la colla castellera","assajos","Retorna els assajos de la colla: data, lloc, persones que han vingut, castells provats, pisos de l'alçada màxima i si era assaig general.",assajos),
 ("Verema de la vinya","dies_verema","Retorna els dies de verema: data, parcella, quilos de raïm collits, caixes omplertes, nombre de collidors i si va ploure.",verema),
 ("Reg de les plantes","reg_plantes","Retorna cada reg de les plantes de casa: data, planta, mil·lilitres d'aigua, grams d'adob i alçada de la planta en centímetres.",plantes),
 ("Banc d'aliments","recollides","Retorna les recollides d'aliments: data, lloc, quilos recollits, caixes, voluntaris que hi han anat i si era una campanya gran.",recollides),
 ("Bici al dia","sortides_bici","Retorna les sortides en bici: data, motiu de la sortida, quilòmetres, minuts, temperatura en graus i si plovia.",bici),
 ("Aniversari de la classe","aportacions","Retorna les aportacions de les famílies a la festa d'aniversari: data, família, nen aniversariat, euros pagats, nombre de nens de la família i si ho ha pagat en mà.",aport),
]
data = {t[1]: t[3] for t in tools}

def eq(f,v): return f'(.{f} | ascii_downcase) == "{v}"'
def ct(f,v): return f'(.{f} | ascii_downcase | contains("{v}"))'
def rng(a,b): return f'.data >= "{a}" and .data <= "{b}"'
def AND(*c): return " and ".join(c)
THIS=rng("2027-03-08","2027-03-14"); LAST=rng("2027-03-01","2027-03-07")

def sel(q,c): return f".{q}[] | select({c})" if c else f".{q}[]"
def expr(kind,q,f=None,c=None):
    if kind=="count": return f"([{sel(q,c)}] | length)" if c else f"(.{q} | length)"
    if kind=="sum": return f"(([{sel(q,c)} | .{f}] | add) // 0)"
    if kind=="avg": return f"([{sel(q,c)} | .{f}] | add / length)"
    if kind=="list": return f"[{sel(q,c)} | .{f}]"
    if kind=="yes": return f"(([{sel(q,c)}] | length) > 0)"
TY={"count":{"type":"integer"},"sum":{"type":"number"},"avg":{"type":"number"},"yes":{"type":"boolean"},"list":{"type":"array","items":{"type":"string"}}}
examples=[]
def E(q,question,kind,key,f=None,c=None,of=None,ot=None,ofield=None):
    if kind in ("max","min"):
        src = f"[{sel(q,c)}]" if c else f".{q}"
        flt=f"{src} | {kind}_by(.{f}) | {{{key}: .{ofield}}}"
        sch=ot
    else:
        flt="{"+key+": "+expr(kind,q,f,c)+"}"; sch=TY[kind]
    examples.append({"question":question,"schema":{"type":"object","properties":{key:sch},"required":[key]},"queries":[q],"filter":flt})
DATE={"type":"string","description":"AAAA-MM-DD"}
def M(q,question,kind,key,f,ofield,c=None,ot=DATE): E(q,question,kind,key,f,c,ot=ot,ofield=ofield)

q="assajos"
E(q,"Quantes vegades hem assajat en total?","count","assajos")
E(q,"Quanta gent ha vingut entre tots els assajos?","sum","persones_total","persones")
E(q,"quants castells hem provat en tots els assajos junts","sum","castells_total","castells_provats")
E(q,"Per terme mitjà, quants castells provem a cada assaig?","avg","castells_mitjana","castells_provats")
c=eq("lloc","plaça")
E(q,"Quants cops hem assajat a la plaça?","count","assajos",c=c)
E(q,"Quantes persones han passat per la plaça en total?","sum","persones_total","persones",c)
E(q,"I quants castells hem provat a la plaça?","sum","castells_total","castells_provats",c)
E(q,"Quins dies hem assajat a la plaça?","list","dates","data",c)
c="(.es_general)"
E(q,"Quants assajos generals hem fet?","count","assajos_generals",c="(.es_general)")
E(q,"Quanta gent ha vingut als generals, sumant-los tots?","sum","persones_total","persones",c)
E(q,"Quants castells hem intentat als assajos generals?","sum","castells_total","castells_provats",c)
M(q,"Quin general va tenir més gent?","max","data_general","persones","data",c)
E(q,"Quants assajos hem fet aquesta setmana?","count","assajos",c=THIS)
E(q,"Aquesta setmana, quanta gent ha vingut en total?","sum","persones_total","persones",THIS)
E(q,"Quants castells hem provat aquesta setmana?","sum","castells_total","castells_provats",THIS)
M(q,"Quin dia d'aquesta setmana va venir més gent?","max","data_assaig","persones","data",THIS)
c=eq("lloc","local")
E(q,"quantes vegades hem assajat al local?","count","assajos",c=c)
E(q,"Quanta gent ha vingut al local en total?","sum","persones_total","persones",c)
E(q,"Quants castells hem provat al local entre tots els dies?","sum","castells_total","castells_provats",c)
E(q,"Normalment, quanta gent ve als assajos del local?","avg","persones_mitjana","persones",c)

q="dies_verema"
c=eq("parcella","costers")
E(q,"Quants dies hem collit als Costers?","count","dies",c=c)
E(q,"Quants quilos de raïm han sortit dels Costers?","sum","quilos_total","quilos",c)
E(q,"Quantes caixes hem omplert als Costers en total?","sum","caixes_total","caixes",c)
E(q,"Quants quilos collim per dia als Costers, de mitjana?","avg","quilos_mitjana","quilos",c)
c=ct("parcella","pla del mas")
E(q,"Quantes jornades hem fet al Pla del Mas?","count","dies",c=c)
E(q,"Quants quilos hem collit al Pla del Mas?","sum","quilos_total","quilos",c)
E(q,"quantes caixes ens ha donat el pla del mas","sum","caixes_total","caixes",c)
M(q,"Quin dia es va collir més al Pla del Mas?","max","data_maxim","quilos","data",c)
c="(.ha_plogut)"
E(q,"Quants dies de verema ha plogut?","count","dies",c=c)
E(q,"Quants quilos vam collir els dies de pluja?","sum","quilos_total","quilos",c)
E(q,"Quantes caixes vam omplir amb pluja?","sum","caixes_total","caixes",c)
E(q,"Quins dies ha plogut mentre collíem?","list","dates","data",c)
E(q,"Quants dies hem collit aquesta setmana?","count","dies",c=THIS)
E(q,"Quants quilos portem aquesta setmana?","sum","quilos_total","quilos",THIS)
E(q,"Quantes caixes portem aquesta setmana?","sum","caixes_total","caixes",THIS)
E(q,"Quants collidors hem estat de mitjana aquesta setmana?","avg","collidors_mitjana","collidors",THIS)
E(q,"Quants dies vam collir la setmana passada?","count","dies",c=LAST)
E(q,"Quants quilos vam collir la setmana passada?","sum","quilos_total","quilos",LAST)
E(q,"I caixes, quantes vam omplir la setmana passada?","sum","caixes_total","caixes",LAST)
E(q,"Va ploure algun dia de la setmana passada mentre collíem?","yes","ha_plogut",None,AND(LAST,".ha_plogut"))

q="reg_plantes"
c=eq("planta","ficus")
E(q,"Quantes vegades he regat el ficus?","count","regs",c=c)
E(q,"Quanta aigua li he posat al ficus entre tots els regs?","sum","aigua_total","aigua_ml",c)
E(q,"Quants grams d'adob porta ja el ficus?","sum","adob_total","adob_grams",c)
E(q,"Quants centímetres fa el ficus de mitjana?","avg","alcada_mitjana","alcada_cm",c)
c=eq("planta","monstera")
E(q,"Quants cops he regat la monstera?","count","regs",c=c)
E(q,"Quants ml d'aigua ha rebut la monstera en total?","sum","aigua_total","aigua_ml",c)
E(q,"quants grams d'adob li he posat a la monstera","sum","adob_total","adob_grams",c)
M(q,"Quin dia vaig regar més la monstera?","max","data_reg","aigua_ml","data",c)
E(q,"Quants regs he apuntat en total?","count","regs")
E(q,"Quanta aigua he gastat regant en total?","sum","aigua_total","aigua_ml")
E(q,"Quant adob he gastat en total?","sum","adob_total","adob_grams")
E(q,"Quants ml d'aigua poso de mitjana a cada reg?","avg","aigua_mitjana","aigua_ml")
c=".adob_grams > 0"
E(q,"Quantes vegades he adobat les plantes?","count","adobats",c=c)
E(q,"Quanta aigua he donat els dies que he adobat?","sum","aigua_total","aigua_ml",c)
E(q,"Quants grams d'adob he posat en total quan he adobat?","sum","adob_total","adob_grams",c)
E(q,"Quins dies he adobat?","list","dates","data",c)
E(q,"Quants regs vaig fer la setmana passada?","count","regs",c=LAST)
E(q,"Quanta aigua vaig gastar la setmana passada?","sum","aigua_total","aigua_ml",LAST)
E(q,"Quant adob vaig gastar la setmana passada?","sum","adob_total","adob_grams",LAST)
E(q,"Quina alçada mitjana tenien les plantes que vaig regar la setmana passada?","avg","alcada_mitjana","alcada_cm",LAST)

q="recollides"
c=eq("lloc","bonpreu")
E(q,"Quantes recollides hem fet al Bonpreu?","count","recollides",c=c)
E(q,"Quants quilos hem aconseguit al Bonpreu?","sum","quilos_total","quilos",c)
E(q,"Quantes caixes ens hem endut del Bonpreu?","sum","caixes_total","caixes",c)
E(q,"Quants voluntaris vam ser de mitjana al Bonpreu?","avg","voluntaris_mitjana","voluntaris",c)
c="(.campanya)"
E(q,"Quantes campanyes grans hem fet?","count","campanyes",c=c)
E(q,"Quants quilos van entrar en les campanyes grans?","sum","quilos_total","quilos",c)
E(q,"Quantes caixes van omplir en les campanyes?","sum","caixes_total","caixes",c)
E(q,"On es van fer les campanyes grans?","list","llocs","lloc",c)
E(q,"Quantes recollides vam fer la setmana passada?","count","recollides",c=LAST)
E(q,"Quants quilos vam recollir la setmana passada?","sum","quilos_total","quilos",LAST)
E(q,"Quantes caixes vam omplir la setmana passada?","sum","caixes_total","caixes",LAST)
M(q,"Quin dia de la setmana passada vam recollir més?","max","data_maxim","quilos","data",LAST)
E(q,"Quantes recollides portem en total?","count","recollides")
E(q,"Quants quilos hem recollit en total?","sum","quilos_total","quilos")
E(q,"Quantes caixes portem entre totes les recollides?","sum","caixes_total","caixes")
E(q,"Quants voluntaris vénen a cada recollida, de mitjana?","avg","voluntaris_mitjana","voluntaris")
c=eq("lloc","escola")
E(q,"Quantes vegades hem anat a l'escola?","count","recollides",c=c)
E(q,"Quants quilos ens ha donat l'escola?","sum","quilos_total","quilos",c)
E(q,"Quantes caixes hem carregat a l'escola?","sum","caixes_total","caixes",c)
E(q,"Hem anat a l'escola algun dia amb més de 8 voluntaris?","yes","hi_ha",None,AND(c,".voluntaris > 8"))

q="sortides_bici"
c=eq("motiu","feina")
E(q,"Quants cops he anat en bici a la feina?","count","sortides",c=c)
E(q,"Quants quilòmetres he fet anant a la feina?","sum","km_total","km",c)
E(q,"Quants minuts he passat pedalant cap a la feina?","sum","minuts_total","minuts",c)
E(q,"Quant tardo de mitjana a arribar a la feina?","avg","minuts_mitjana","minuts",c)
c=eq("motiu","oci")
E(q,"Quantes sortides d'oci he fet?","count","sortides",c=c)
E(q,"Quants km he fet d'oci?","sum","km_total","km",c)
E(q,"quants minuts he estat pedalant per plaer","sum","minuts_total","minuts",c)
M(q,"Quin dia vaig fer la sortida d'oci més llarga?","max","data_sortida","km","data",c)
c="(.amb_pluja)"
E(q,"Quantes vegades he sortit amb pluja?","count","sortides",c=c)
E(q,"Quants quilòmetres he fet sota la pluja?","sum","km_total","km",c)
E(q,"Quants minuts he passat mullant-me?","sum","minuts_total","minuts",c)
E(q,"Amb quina temperatura he sortit de mitjana quan plovia?","avg","temperatura_mitjana","temperatura",c)
E(q,"Quantes sortides porto apuntades?","count","sortides")
E(q,"Quants quilòmetres porto en total?","sum","km_total","km")
E(q,"Quants minuts he passat en total damunt la bici?","sum","minuts_total","minuts")
E(q,"Quants km faig de mitjana per sortida?","avg","km_mitjana","km")
E(q,"Quantes sortides vaig fer la setmana passada?","count","sortides",c=LAST)
E(q,"Quants km vaig fer la setmana passada?","sum","km_total","km",LAST)
E(q,"Quants minuts vaig pedalar la setmana passada?","sum","minuts_total","minuts",LAST)
M(q,"Quin dia de la setmana passada vaig fer la sortida més llarga?","max","data_sortida","km","data",LAST)

q="aportacions"
c=eq("aniversariat","pau")
E(q,"Quantes famílies han pagat per l'aniversari del Pau?","count","aportacions",c=c)
E(q,"Quants euros hem recollit pel Pau?","sum","euros_total","euros",c)
E(q,"Quants nens compten les famílies que han pagat pel Pau?","sum","nens_total","nens",c)
E(q,"Quines famílies han pagat pel Pau?","list","families","familia",c)
c=eq("aniversariat","nil")
E(q,"Quantes aportacions tenim per la festa del Nil?","count","aportacions",c=c)
E(q,"Quants diners portem arreplegats pel Nil?","sum","euros_total","euros",c)
E(q,"Quants nens hi ha en total darrere les aportacions del Nil?","sum","nens_total","nens",c)
E(q,"Quant ha pagat de mitjana cada família pel Nil?","avg","euros_mitjana","euros",c)
c="(.pagat_en_ma)"
E(q,"Quantes famílies han pagat en mà?","count","aportacions",c=c)
E(q,"Quants euros s'han entregat en mà?","sum","euros_total","euros",c)
E(q,"Quants nens corresponen a les famílies que han pagat en mà?","sum","nens_total","nens",c)
E(q,"Quins dies s'ha pagat en mà?","list","dates","data",c)
c=eq("familia","puig")
E(q,"Quantes vegades ha pagat la família Puig?","count","aportacions",c=c)
E(q,"Quants euros ha aportat la família Puig en total?","sum","euros_total","euros",c)
E(q,"Quin és l'import mitjà que paga la família Puig?","avg","euros_mitjana","euros",c)
M(q,"Quin dia va pagar més la família Puig?","max","data_pagament","euros","data",c)
E(q,"Quantes aportacions portem?","count","aportacions")
E(q,"Quants euros tenim a la guardiola de la classe?","sum","euros_total","euros")
E(q,"Quants nens han quedat coberts sumant tots els pagaments?","sum","nens_total","nens")
E(q,"Quants euros paga cada família de mitjana?","avg","euros_mitjana","euros")

for qq in ["Quin temps farà demà a la tarda?","Quants gols va marcar el Barça diumenge?","Quants castells de vuit hem descarregat?",
 "Quin preu té el quilo de raïm al mercat?","Quant va costar el regal del Pau?","Quantes calories he cremat amb la bici?",
 "Qui és el president de la colla?","Quin fertilitzant va millor per a les orquídies?"]:
    examples.append({"question":qq,"schema":{"type":"object","properties":{"resposta":{"type":"number"}},"required":["resposta"]},"queries":[],"filter":None})

out={"tools":[{"name":n,"queries":[{"name":qn,"description":d,"records":r}]} for n,qn,d,r in tools],"examples":examples}
json.dump(out,open(D+"t65.json","w"),ensure_ascii=False,indent=1)
inp=json.dumps(data)
bad=0
for e in examples:
    if e["filter"] is None: continue
    r=subprocess.run(["jq","-c",e["filter"]],input=inp,capture_output=True,text=True)
    k=list(e["schema"]["properties"])[0]
    try: v=json.loads(r.stdout)
    except Exception: v=None
    ok = isinstance(v,dict) and k in v and v[k] is not None
    if not ok: bad+=1
    print("OK " if ok else "BAD", e["question"][:45].ljust(45), r.stdout.strip(), r.stderr.strip()[:80])
print("bad",bad,"total",len(examples))
