D = "2027-02-02"
def R(keys, rows):
    return [dict(zip(keys, r)) for r in rows]

lliuraments = R("data qui cistella euros pagat punt_recollida".split(), [
 ("2027-01-05","Marta","mitjana",14,True,"Cal Jordi"),
 ("2027-01-12","Pau","gran",20,True,"Plaça Major"),
 ("2027-01-19","Núria","petita",9,True,"Cal Jordi"),
 ("2027-01-26","Marta","mitjana",14,True,"Cal Jordi"),
 ("2027-01-27","Oriol","gran",20,False,"Plaça Major"),
 ("2027-01-30","Laia","petita",9,True,"Local de l'AMPA"),
 ("2027-02-01","Pau","gran",20,False,"Plaça Major"),
 ("2027-02-02","Núria","petita",9,False,"Cal Jordi"),
 ("2027-02-03","Montse","mitjana",14,False,"Local de l'AMPA"),
 ("2027-02-09","Marta","mitjana",14,False,"Cal Jordi"),
 ("2027-02-10","Quim","gran",20,False,"Plaça Major")])

entregues = R("data soci varietat quilos litres".split(), [
 ("2026-12-28","Josep","arbequina",850,170),
 ("2027-01-04","Carme","farga",620,118),
 ("2027-01-11","Ramon","arbequina",1200,250),
 ("2027-01-18","Josep","picual",400,84),
 ("2027-01-25","Teresa","arbequina",950,195),
 ("2027-01-29","Carme","arbequina",700,140),
 ("2027-02-01","Ramon","farga",500,95),
 ("2027-02-02","Teresa","picual",300,63),
 ("2027-02-04","Josep","arbequina",1100,230),
 ("2027-02-11","Carme","picual",450,94),
 ("2027-02-16","Ramon","arbequina",600,125)])
comandes = R("data qui garrafes euros recollit".split(), [
 ("2027-01-10","Marta",2,60,True),
 ("2027-01-22","Pau",1,30,True),
 ("2027-01-28","Laia",3,90,True),
 ("2027-02-02","Núria",2,60,False),
 ("2027-02-05","Marta",1,30,False),
 ("2027-02-08","Oriol",4,120,False),
 ("2027-02-15","Pau",2,60,False)])

lots = R("data qui tipus litres_llet formatges estat".split(), [
 ("2026-12-30","Anna","cabra",40,16,"venut"),
 ("2027-01-06","Ferran","ovella",60,20,"venut"),
 ("2027-01-13","Anna","vaca",80,24,"llest"),
 ("2027-01-20","Ferran","cabra",50,20,"llest"),
 ("2027-01-27","Berta","ovella",70,22,"madurant"),
 ("2027-01-29","Anna","cabra",45,18,"madurant"),
 ("2027-02-02","Ferran","vaca",90,28,"madurant"),
 ("2027-02-04","Berta","cabra",55,21,"madurant"),
 ("2027-02-09","Anna","ovella",65,21,"madurant"),
 ("2027-02-12","Ferran","cabra",40,15,"madurant")])

sortides = R("data lloc amb quilos especie feta".split(), [
 ("2026-12-27","Montseny",["Pere","Rosa"],3,"camagroc",True),
 ("2027-01-03","Solsonès",["Pere","Anna"],5,"rovelló",True),
 ("2027-01-10","Berguedà",["Rosa","Jordi","Mar"],8,"cep",True),
 ("2027-01-17","Montseny",["Pere","Mar"],2,"camagroc",True),
 ("2027-01-24","La Garrotxa",["Rosa","Anna"],6,"rovelló",True),
 ("2027-01-31","Solsonès",["Jordi","Pere"],4,"cep",True),
 ("2027-02-01","Berguedà",["Mar","Anna"],1,"llengua de bou",True),
 ("2027-02-06","Montseny",["Pere","Rosa","Jordi"],0,"pendent",False),
 ("2027-02-13","La Garrotxa",["Anna","Mar"],0,"pendent",False),
 ("2027-02-20","Solsonès",["Rosa","Pere"],0,"pendent",False)])

torns = R("data qui vinya tasca hores dinar".split(), [
 ("2026-12-26","Joan","Vinya Vella","collir",6,True),
 ("2027-01-02","Maria","La Costa","collir",5,False),
 ("2027-01-09","Joan","La Costa","transportar",4,True),
 ("2027-01-16","Eulàlia","Vinya Vella","premsar",7,True),
 ("2027-01-25","Maria","Pla de Sant Joan","collir",6,False),
 ("2027-01-28","Joan","Pla de Sant Joan","collir",8,True),
 ("2027-02-02","Eulàlia","La Costa","collir",5,True),
 ("2027-02-03","Joan","Vinya Vella","transportar",4,False),
 ("2027-02-05","Maria","Vinya Vella","premsar",6,True),
 ("2027-02-08","Eulàlia","Pla de Sant Joan","collir",7,True),
 ("2027-02-15","Joan","La Costa","premsar",5,False)])

alimentacions = R("data qui farina grams resultat".split(), [
 ("2026-12-29","Clara","blat",100,"ha pujat"),
 ("2027-01-05","Clara","sègol",80,"ha pujat"),
 ("2027-01-12","Biel","blat",100,"no ha pujat"),
 ("2027-01-19","Clara","espelta",120,"ha pujat"),
 ("2027-01-26","Biel","blat",100,"ha pujat"),
 ("2027-01-30","Mònica","sègol",60,"ha pujat"),
 ("2027-02-01","Biel","espelta",120,"no ha pujat"),
 ("2027-02-02","Clara","blat",100,"pendent"),
 ("2027-02-03","Mònica","blat",90,"pendent"),
 ("2027-02-08","Biel","sègol",80,"pendent"),
 ("2027-02-10","Clara","espelta",120,"pendent")])

TOOLS = [
 ("Caixa de verdura", [("lliuraments","Llista de les cistelles de verdura lliurades o per lliurar, amb el dia, qui la recull, la mida, els euros, si està pagada i el punt de recollida.", lliuraments)]),
 ("Cooperativa d'oli", [
   ("entregues","Les entregues d'olives dels socis de la cooperativa, amb el dia, el soci, la varietat, els quilos portats i els litres d'oli que n'han sortit.", entregues),
   ("comandes","Les comandes de garrafes d'oli, amb el dia, qui les demana, quantes garrafes, els euros i si ja s'han recollit.", comandes)]),
 ("Formatgeria", [("lots","Els lots de formatge, amb el dia, qui els fa, el tipus de llet, els litres de llet, quants formatges en surten i en quin estat estan.", lots)]),
 ("Sortides de bolets", [("sortides","Les sortides a collir bolets, amb el dia, el lloc, la gent que hi va, els quilos collits, l'espècie principal i si ja s'ha fet.", sortides)]),
 ("Verema", [("torns","Els torns de feina a la verema, amb el dia, qui treballa, la vinya, la tasca, les hores i si hi ha dinar.", torns)]),
 ("Mare de pa", [("alimentacions","Les alimentacions de la mare del pa, amb el dia, qui les fa, la farina, els grams i el resultat.", alimentacions)]),
]
