"""Builds the filler's training and test examples: tools' read results, a
schema to fill and its right answer, all computed here. Only the instruction
is left to write, from each example's `spec`, by Sonnet (write_instructions).

python3 specs.py <out.jsonl> <count> <seed>
"""

import json
import random
import re
import sys
from datetime import date, timedelta
from pathlib import Path

HERE = Path(__file__).parent
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
HELD_OUT_TOOLS = 6  # invented tools seen only in the test set

NOMS = ["Marta", "Pau", "Laia", "Jordi", "Núria", "Arnau", "Clara", "Pol", "Anna", "Marc", "Júlia", "Oriol", "Berta", "Xavi", "Mireia", "Roger"]
MOODS = ["content", "trist", "cansat", "tranquil", "nerviós", "emocionat"]
DIES = ["dilluns", "dimarts", "dimecres", "dijous", "divendres", "dissabte", "diumenge"]
MESOS = ["gener", "febrer", "març", "abril", "maig", "juny", "juliol", "agost", "setembre", "octubre", "novembre", "desembre"]


def say_date(d):
    return f"{DIES[d.weekday()]} {d.day} de {MESOS[d.month - 1]} de {d.year}"


def iso(d):
    return d.isoformat()


# The ten tools of the catalog get new data every time.
def catalog_records(read, today, rnd):
    around = lambda lo, hi: today + timedelta(days=rnd.randint(lo, hi))
    people = rnd.sample(NOMS, 4)
    n = rnd.randint(4, 9)
    pick = rnd.choice
    if read == "compra_pendent":
        items = rnd.sample(["llet", "ous", "pa", "tomàquets", "arròs", "pasta", "oli", "pomes", "formatge", "cafè", "iogurts", "pollastre", "patates", "cebes", "torrons"], n)
        return [{"producte": i, "quantitat": rnd.randint(1, 6), "qui_ho_porta": pick(people)} for i in items]
    if read == "compra_feta":
        items = rnd.sample(["llet", "ous", "pa", "tomàquets", "arròs", "pasta", "oli", "pomes", "formatge", "cafè"], n)
        return [{"producte": i, "comprat_per": pick(people), "data": iso(around(-10, 0))} for i in items]
    if read == "esdeveniments":
        titles = rnd.sample(["Sopar amb l'Anna", "Dentista", "Assaig de teatre", "Partit de bàsquet", "Cinema", "Reunió de veïns", "Dinar familiar", "Classe de ioga", "Concert", "Tutoria de l'escola"], n)
        return [{"titol": t, "dia": iso(around(-3, 10)), "hora": f"{rnd.randint(8, 21)}:{pick(['00', '30'])}", "lloc": pick(["casa", "Gràcia", "el Raval", "l'escola", "el centre cívic", "Sants"]), "amb": rnd.sample(people, rnd.randint(1, 2))} for t in titles]
    if read == "entrades_diari":
        days = sorted(rnd.sample(range(-20, 0), n))
        texts = ["Excursió al Montseny", "Mal dia a la feina", "Sopar amb amics", "He anat a córrer", "Tarda de lectura", "Visita a l'àvia", "Mercat de Nadal", "He dormit poc", "Platja amb la colla", "Dia de pluja a casa"]
        return [{"data": iso(today + timedelta(days=d)), "anim": pick(MOODS), "text": pick(texts)} for d in days]
    if read == "pagaments":
        return [{"concepte": pick(["Súper", "Llum", "Aigua", "Internet", "Gas", "Sopar", "Farmàcia", "Bombetes"]), "euros": round(rnd.uniform(5, 120), 2), "pagat_per": pick(people + ["jo"]), "data": iso(around(-25, 0)), "entre": rnd.sample(people + ["jo"], rnd.randint(2, 4))} for _ in range(n)]
    if read == "saldos":
        return [{"persona": p, "saldo_euros": round(rnd.uniform(-60, 60), 2)} for p in people[:3] + ["jo"]]
    if read == "receptes":
        dishes = rnd.sample(["truita de patates", "pa amb tomàquet", "escalivada", "arròs al forn", "crema catalana", "macarrons", "fideuà", "canelons", "amanida", "sopa de galets"], n)
        return [{"plat": d, "ingredients": rnd.sample(["ous", "patates", "ceba", "tomàquet", "pa", "oli", "arròs", "llet", "sucre", "pasta", "carn", "pebrot"], 3), "minuts": rnd.choice([10, 15, 20, 30, 45, 60, 90])} for d in dishes]
    if read == "tasques_obertes":
        jobs = rnd.sample(["fregar els plats", "netejar el bany", "treure les escombraries", "escombrar", "regar les plantes", "posar rentadores", "netejar la nevera", "aspirar"], min(n, 8))
        return [{"tasca": j, "a_qui_li_toca": pick(people), "per_a": iso(around(0, 7))} for j in jobs]
    if read == "tasques_fetes":
        jobs = rnd.sample(["fregar els plats", "netejar el bany", "treure les escombraries", "escombrar", "regar les plantes", "posar rentadores"], min(n, 6))
        return [{"tasca": j, "feta_per": pick(people), "data": iso(around(-7, 0))} for j in jobs]
    if read == "aniversaris":
        who = rnd.sample(NOMS + ["l'avi", "la tieta Roser", "el cosí Biel"], n)
        return [{"persona": w, "data": iso(around(-30, 60)), "idea_regal": pick(["un llibre", "entrades de teatre", "una planta", "un sopar", "un jersei", "un joc de taula"])} for w in who]
    if read == "registres_habits":
        days = sorted(rnd.sample(range(-14, 1), n))
        out = []
        for d in days:
            h = pick(["córrer", "meditar", "beure aigua"])
            amount = {"córrer": round(rnd.uniform(3, 12), 1), "meditar": rnd.choice([5, 10, 15, 20]), "beure aigua": rnd.randint(3, 10)}[h]
            out.append({"habit": h, "data": iso(today + timedelta(days=d)), "quantitat": amount})
        return out
    if read == "propostes_tallers":
        topics = rnd.sample(["astronomia", "ceràmica", "fotografia", "psicologia", "cuina", "guitarra", "programació", "jardineria", "escacs"], n)
        return [{"tema": t, "proposat_per": pick(people), "minim_persones": rnd.randint(4, 8), "apuntats": rnd.sample(NOMS, rnd.randint(1, 6))} for t in topics]
    if read == "enquestes":
        qs = rnd.sample(["On anem de vacances?", "Quin dia fem el sopar de Nadal?", "Quina pel·lícula mirem?", "Qui porta el pastís?", "On fem la festa?"], min(n, 5))
        return [{"pregunta": q, "guanyadora": pick(["Pirineu", "Costa Brava", "divendres", "dissabte", "comèdia", "la Marta", "a casa"]), "vots": rnd.randint(3, 15), "tancada": rnd.random() < 0.5} for q in qs]
    raise KeyError(read)


def load_tools():
    catalog = json.loads((HERE.parent / "catalog.json").read_text())
    tools = [{"id": tid, "catalog": True, **t} for tid, t in catalog.items()]
    invented = []
    for name in ["invented_a.json", "invented_b.json"]:
        path = HERE / name
        if path.exists():
            invented += [{**t, "catalog": False} for t in json.loads(path.read_text())["tools"]]
    invented.sort(key=lambda t: t["id"])
    random.Random(7).shuffle(invented)
    return tools, invented[HELD_OUT_TOOLS:], invented[:HELD_OUT_TOOLS]


def records_of(tool, read, today, rnd):
    if tool["catalog"]:
        return catalog_records(read["name"], today, rnd)
    records = [dict(r) for r in read["records"]]
    rnd.shuffle(records)
    keep = max(3, int(len(records) * rnd.uniform(0.7, 1.0)))
    return records[:keep]


def kinds_of(records):
    fields = {}
    for key in records[0]:
        values = [r.get(key) for r in records]
        if any(v is None for v in values):
            continue
        if all(isinstance(v, bool) for v in values):
            fields[key] = "bool"
        elif all(isinstance(v, (int, float)) and not isinstance(v, bool) for v in values):
            fields[key] = "int" if all(isinstance(v, int) for v in values) else "num"
        elif all(isinstance(v, str) and DATE.match(v) for v in values):
            fields[key] = "date"
        elif all(isinstance(v, str) for v in values):
            fields[key] = "id" if len(set(values)) == len(values) else "cat"
        elif all(isinstance(v, list) for v in values):
            fields[key] = "list"
    return fields


def schema_type(kind):
    return {"bool": {"type": "boolean"}, "int": {"type": "integer"}, "num": {"type": "number"}, "date": {"type": "string", "description": "AAAA-MM-DD"}, "id": {"type": "string"}, "cat": {"type": "string"}, "list": {"type": "array", "items": {"type": "string"}}}[kind]


def plural(word):
    if word.endswith("s"):
        return word
    if word.endswith("a"):
        return word[:-1] + "es"
    return word + "s"


def obj(props, rnd):
    keys = list(props)
    return {"type": "object", "properties": props, "required": keys}


def unique_extreme(records, key, highest):
    values = [r[key] for r in records]
    best = max(values) if highest else min(values)
    hits = [r for r in records if r[key] == best]
    return hits[0] if len(hits) == 1 else None


def spec_for(kind, read, records, fields, today, rnd):
    """(spec text, schema, expected) or None when the data doesn't allow it."""
    by = lambda k: [f for f, t in fields.items() if t == k]
    ids, cats, nums, dates, bools = by("id"), by("cat"), by("int") + by("num"), by("date"), by("bool")
    name = read["name"]
    if kind == "lookup" and ids:
        k = rnd.choice(ids)
        r = rnd.choice(records)
        others = [f for f in fields if f != k]
        if not others:
            return None
        asked = rnd.sample(others, min(len(others), rnd.choice([1, 1, 2, 2, 3])))
        props = {f: schema_type(fields[f]) for f in asked}
        return (f"Del registre de «{name}» on {k} és «{r[k]}», vol saber: {', '.join(asked)}.", obj(props, rnd), {f: r[f] for f in asked}, [{"op": "busca", "consulta": name, "filtres": [{"camp": k, "valor": r[k]}]}])
    if kind == "count" and cats:
        c = rnd.choice(cats)
        v = rnd.choice(records)[c]
        n = sum(1 for r in records if r[c] == v)
        key = rnd.choice(["quantitat", "nombre", "total"])
        return (f"Quants registres de «{name}» tenen {c} = «{v}».", obj({key: {"type": "integer"}}, rnd), {key: n}, [{"op": "compte", "consulta": name, "filtres": [{"camp": c, "valor": v}]}])
    if kind == "sum" and cats and nums:
        c, s = rnd.choice(cats), rnd.choice(nums)
        v = rnd.choice(records)[c]
        total = round(sum(r[s] for r in records if r[c] == v), 2)
        key = f"total_{s}"
        return (f"La suma de {s} dels registres de «{name}» amb {c} = «{v}».", obj({key: {"type": "number"}}, rnd), {key: total}, [{"op": "suma", "consulta": name, "camp": s, "filtres": [{"camp": c, "valor": v}]}])
    if kind == "list" and cats and ids:
        c, k = rnd.choice(cats), rnd.choice(ids)
        v = rnd.choice(records)[c]
        values = [r[k] for r in records if r[c] == v]
        key = plural(k)
        return (f"La llista de {k} dels registres de «{name}» amb {c} = «{v}».", obj({key: {"type": "array", "items": {"type": "string"}}}, rnd), {key: values}, [{"op": "llista", "consulta": name, "camp": k, "filtres": [{"camp": c, "valor": v}]}])
    if kind == "extreme" and nums and ids:
        s, k = rnd.choice(nums), rnd.choice(ids)
        highest = rnd.random() < 0.6
        r = unique_extreme(records, s, highest)
        if r is None:
            return None
        props = {k: {"type": "string"}, s: schema_type(fields[s])}
        word = "més alt" if highest else "més baix"
        return (f"El registre de «{name}» amb {s} {word}: vol {k} i {s}.", obj(props, rnd), {k: r[k], s: r[s]}, [{"op": "maxim" if highest else "minim", "consulta": name, "camp": s, "filtres": []}])
    if kind == "latest" and dates and ids:
        d, k = rnd.choice(dates), rnd.choice(ids)
        past = [r for r in records if r[d] <= iso(today)]
        if not past:
            return None
        r = unique_extreme(past, d, True)
        if r is None:
            return None
        props = {k: {"type": "string"}, d: schema_type("date")}
        return (f"L'últim registre de «{name}» fins avui segons {d} (el més recent que no és futur): vol {k} i {d}.", obj(props, rnd), {k: r[k], d: r[d]}, [{"op": "mes_recent", "consulta": name, "camp": d, "filtres": []}])
    if kind == "upcoming" and dates and ids:
        d, k = rnd.choice(dates), rnd.choice(ids)
        future = [r for r in records if r[d] >= iso(today)]
        if not future:
            return None
        r = unique_extreme(future, d, False)
        if r is None:
            return None
        props = {k: {"type": "string"}, d: schema_type("date")}
        return (f"El proper registre de «{name}» a partir d'avui segons {d} (el més proper que no és passat): vol {k} i {d}.", obj(props, rnd), {k: r[k], d: r[d]}, [{"op": "proper", "consulta": name, "camp": d, "filtres": []}])
    if kind == "bool" and bools and ids:
        b, k = rnd.choice(bools), rnd.choice(ids)
        want = rnd.random() < 0.6
        values = [r[k] for r in records if r[b] == want]
        key = plural(k)
        return (f"La llista de {k} dels registres de «{name}» amb {b} = {str(want).lower()}.", obj({key: {"type": "array", "items": {"type": "string"}}}, rnd), {key: values}, [{"op": "llista", "consulta": name, "camp": k, "filtres": [{"camp": b, "valor": want}]}])
    texts_list = {"type": "array", "items": {"type": "string"}}
    if kind == "count_all":
        key = rnd.choice(["quantitat", "nombre", "total"])
        return (f"Quants registres hi ha en total a «{name}» (tots, sense cap condició).", obj({key: {"type": "integer"}}, rnd), {key: len(records)}, [{"op": "compte", "consulta": name, "filtres": []}])
    if kind == "sum_all" and nums:
        s = rnd.choice(nums)
        key = f"total_{s}"
        return (f"La suma de {s} de tots els registres de «{name}» (sense cap condició).", obj({key: {"type": "number"}}, rnd), {key: round(sum(r[s] for r in records), 2)}, [{"op": "suma", "consulta": name, "camp": s, "filtres": []}])
    if kind == "list_all" and ids:
        k = rnd.choice(ids)
        key = plural(k)
        return (f"La llista de {k} de tots els registres de «{name}».", obj({key: texts_list}, rnd), {key: [r[k] for r in records]}, [{"op": "llista", "consulta": name, "camp": k, "filtres": []}])
    if kind == "range" and dates:
        d = rnd.choice(dates)
        day = timedelta(days=1)
        monday = today - today.weekday() * day
        month_end = (today.replace(day=28) + 4 * day).replace(day=1) - day
        named = date.fromisoformat(rnd.choice(records)[d])
        label, lo, hi = rnd.choice([
            ("aquesta setmana (de dilluns a diumenge)", monday, monday + 6 * day),
            ("aquesta setmana (de dilluns a diumenge)", monday, monday + 6 * day),
            ("avui", today, today),
            ("ahir", today - day, today - day),
            ("demà", today + day, today + day),
            ("aquest mes", today.replace(day=1), month_end),
            ("la setmana que ve", monday + 7 * day, monday + 13 * day),
            ("la setmana passada", monday - 7 * day, monday - day),
            ("els últims 7 dies comptant avui", today - 6 * day, today),
            ("d'avui en endavant", today, None),
            ("fins ahir (ja passats)", None, today - day),
            (f"des del dia {iso(named)}, aquell dia inclòs", named, None),
            (f"abans del dia {iso(named)}, aquell dia no", None, named - day),
        ])
        kept = [r for r in records if (lo is None or r[d] >= iso(lo)) and (hi is None or r[d] <= iso(hi))]
        if lo == hi:
            where = [{"camp": d, "valor": iso(lo)}]
        else:
            where = ([{"camp": d, "valor": iso(lo), "op": "des_de"}] if lo else []) + ([{"camp": d, "valor": iso(hi), "op": "fins_a"}] if hi else [])
        what = rnd.choice(["count", "list", "list", "sum"])
        if what == "list" and ids and kept:
            k = rnd.choice(ids)
            key = plural(k)
            return (f"La llista de {k} dels registres de «{name}» amb {d} {label}.", obj({key: texts_list}, rnd), {key: [r[k] for r in kept]}, [{"op": "llista", "consulta": name, "camp": k, "filtres": where}])
        if what == "sum" and nums and kept:
            s = rnd.choice(nums)
            key = f"total_{s}"
            return (f"La suma de {s} dels registres de «{name}» amb {d} {label}.", obj({key: {"type": "number"}}, rnd), {key: round(sum(r[s] for r in kept), 2)}, [{"op": "suma", "consulta": name, "camp": s, "filtres": where}])
        key = rnd.choice(["quantitat", "nombre", "total"])
        return (f"Quants registres de «{name}» tenen {d} {label}.", obj({key: {"type": "integer"}}, rnd), {key: len(kept)}, [{"op": "compte", "consulta": name, "filtres": where}])
    if kind == "two" and cats and nums:
        c, s = rnd.choice(cats), rnd.choice(nums)
        v = rnd.choice(records)[c]
        kept = [r for r in records if r[c] == v]
        where = [{"camp": c, "valor": v}]
        how_many = rnd.choice(["quantitat", "nombre"])
        count = {"op": "compte", "consulta": name, "filtres": where}
        if rnd.random() < 0.6 or not ids:
            key = f"total_{s}"
            total = round(sum(r[s] for r in kept), 2)
            return (f"La suma de {s} i també quants registres són, dels registres de «{name}» amb {c} = «{v}».", obj({key: {"type": "number"}, how_many: {"type": "integer"}}, rnd), {key: total, how_many: len(kept)}, [{"op": "suma", "consulta": name, "camp": s, "filtres": where}, count])
        k = rnd.choice(ids)
        key = plural(k)
        return (f"La llista de {k} i també quants són, dels registres de «{name}» amb {c} = «{v}».", obj({key: {"type": "array", "items": {"type": "string"}}, how_many: {"type": "integer"}}, rnd), {key: [r[k] for r in kept], how_many: len(kept)}, [{"op": "llista", "consulta": name, "camp": k, "filtres": where}, count])
    if kind == "text":
        texts = [f for f, t in fields.items() if t in ("id", "cat") and any(len(str(r[f]).split()) >= 3 for r in records)]
        if not texts:
            return None
        f = rnd.choice(texts)
        r = rnd.choice(records)
        words = [w.strip(".,;:!?()«»'\"").lower() for w in str(r[f]).split()]
        words = [w for w in words if len(w) >= 5 and w.isalpha()]
        words = [w for w in words if sum(1 for o in records if w in str(o[f]).lower()) == 1]
        others = [o for o in fields if o != f]
        if not words or not others:
            return None
        word = rnd.choice(words)
        asked = rnd.sample(others, min(len(others), rnd.choice([1, 2])))
        return (f"Del registre de «{name}» on {f} parla de «{word}» (la paraula hi surt), vol saber: {', '.join(asked)}.", obj({o: schema_type(fields[o]) for o in asked}, rnd), {o: r[o] for o in asked}, [{"op": "busca", "consulta": name, "filtres": [{"camp": f, "valor": word, "op": "conté"}]}])
    if kind == "missing" and ids:
        k = rnd.choice(ids)
        present = {r[k] for r in records}
        fake = rnd.choice([n for n in NOMS + ["el Biel", "la Fina", "Can Ribes", "la bici vermella", "el taller de dibuix"] if n not in present])
        others = [f for f in fields if f != k] or [k]
        asked = rnd.sample(others, 1)
        return (f"Pregunta per {', '.join(asked)} del registre de «{name}» on {k} és «{fake}», que NO hi és a les dades.", obj({f: schema_type(fields[f]) for f in asked}, rnd), None, [])
    return None


KINDS = [("lookup", 20), ("count", 11), ("sum", 9), ("list", 11), ("extreme", 8), ("latest", 7), ("upcoming", 7), ("bool", 4), ("missing", 7), ("absent_tool", 7), ("cross", 9)]

# The second batch: also two calculations in one question and words found in
# a text. Kept apart so the first batch, whose instructions are written,
# comes out the same.
BATCH = "a"
KINDS_B = KINDS + [("two", 9), ("text", 7)]
# The third: what people ask that the first two never did, a whole list
# counted or added up with no condition, and ranges of dates.
KINDS_C = [("count_all", 14), ("sum_all", 12), ("list_all", 8), ("range", 50), ("lookup", 6), ("count", 5), ("missing", 5)]


def example(tools, rnd, index):
    today = date(2026, 11, 25) + timedelta(days=rnd.randint(0, 45))
    kinds = {"a": KINDS, "b": KINDS_B, "c": KINDS_C}[BATCH]
    kind = rnd.choices([k for k, _ in kinds], [w for _, w in kinds])[0]
    tool = rnd.choice(tools)
    read = rnd.choice(tool["reads"])
    records = records_of(tool, read, today, rnd)
    if not records:
        return None
    fields = kinds_of(records)
    reads = []
    if kind == "absent_tool":
        # The router brought tools that don't hold the answer.
        made = spec_for(rnd.choice(["lookup", "count", "sum", "list"]), read, records, fields, today, rnd)
        if not made:
            return None
        spec, schema, _, _ = made
        calc = []
        spec = f"(La pregunta és sobre l'eina «{tool['name']}»: {tool['description']}) " + spec
        expected = None
    elif kind == "cross":
        other = rnd.choice([t for t in tools if t is not tool])
        oread = rnd.choice(other["reads"])
        orecords = records_of(other, oread, today, rnd)
        ofields = kinds_of(orecords) if orecords else {}
        ids_a = [f for f, t in fields.items() if t == "id"]
        dates_a = [f for f, t in fields.items() if t == "date"]
        dates_b = [f for f, t in ofields.items() if t == "date"]
        ids_b = [f for f, t in ofields.items() if t in ("id", "cat")]
        if not (ids_a and dates_a and dates_b and ids_b):
            return None
        ka, da, db, kb = rnd.choice(ids_a), rnd.choice(dates_a), rnd.choice(dates_b), rnd.choice(ids_b)
        ra = rnd.choice(records)
        rb = rnd.choice(orecords)
        rb[db] = ra[da]
        if sum(1 for r in orecords if r[db] == ra[da]) != 1:
            return None
        spec = f"Primer, a «{read['name']}», el registre on {ka} és «{ra[ka]}» té {da} = {ra[da]}. Després, a «{oread['name']}», el registre del mateix dia ({db}): vol {kb} d'aquell registre i el dia."
        key_day = "data" if kb != "data" else "dia"
        schema = obj({kb: {"type": "string"}, key_day: {"type": "string", "description": "AAAA-MM-DD"}}, rnd)
        expected = {kb: rb[kb], key_day: ra[da]}
        calc = [{"op": "llista", "consulta": oread["name"], "camp": kb, "filtres": [{"camp": db, "valor": ra[da]}]}]
        reads.append({"name": oread["name"], "tool": other["name"], "description": oread["description"], "result": orecords})
    else:
        made = spec_for(kind, read, records, fields, today, rnd)
        if not made:
            return None
        spec, schema, expected, calc = made
    if kind != "absent_tool":
        reads.append({"name": read["name"], "tool": tool["name"], "description": read["description"], "result": records})
    # Distractors: the router gives up to four tools.
    for _ in range(rnd.choice([0, 1, 1, 2, 2, 3])):
        if len(reads) >= 4:
            break
        d_tool = rnd.choice([t for t in tools if t is not tool])
        d_read = rnd.choice(d_tool["reads"])
        if any(r["name"] == d_read["name"] for r in reads):
            continue
        d_records = records_of(d_tool, d_read, today, rnd)
        reads.append({"name": d_read["name"], "tool": d_tool["name"], "description": d_read["description"], "result": d_records})
    if not reads:
        d_tool = rnd.choice([t for t in tools if t is not tool])
        d_read = rnd.choice(d_tool["reads"])
        reads.append({"name": d_read["name"], "tool": d_tool["name"], "description": d_read["description"], "result": records_of(d_tool, d_read, today, rnd)})
    needs = [r["name"] for r in reads[: 1 + (kind == "cross")]] if kind != "absent_tool" else []
    rnd.shuffle(reads)
    rnd.shuffle(needs)
    return {
        "id": index,
        "kind": kind,
        "tool": tool["id"],
        "spec": spec,
        "ask": {"today": say_date(today), "date": iso(today), "instruction": None, "schema": schema, "queries": [{"name": r["name"], "tool": r["tool"], "description": r["description"]} for r in reads]},
        "results": {r["name"]: r["result"] for r in reads},
        "needs": needs,
        "calc": calc,
        "expected": expected,
    }


def main():
    out, count, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
    which = sys.argv[4] if len(sys.argv) > 4 else "seen"
    global BATCH
    BATCH = sys.argv[5] if len(sys.argv) > 5 else "a"
    catalog, seen, held_out = load_tools()
    tools = catalog + seen if which == "seen" else held_out + catalog
    rnd = random.Random(seed)
    made = []
    while len(made) < count:
        if which == "unseen":
            # The question is always about a tool never trained on.
            e = None
            while e is None:
                e = example(tools, rnd, len(made))
                if e and e["tool"] not in {t["id"] for t in held_out}:
                    e = None
        else:
            e = example(tools, rnd, len(made))
        if e:
            made.append(e)
    with open(out, "w") as f:
        for e in made:
            f.write(json.dumps(e, ensure_ascii=False) + "\n")
    kinds = {}
    for e in made:
        kinds[e["kind"]] = kinds.get(e["kind"], 0) + 1
    print(len(made), kinds, file=sys.stderr)


if __name__ == "__main__":
    main()
