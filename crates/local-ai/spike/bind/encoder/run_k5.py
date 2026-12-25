"""run_k5.py <jevk5 client dir> <server url> <temperature> pairs|decisions <file> [wording]: asks a Jev-style
model served by llama-server, and prints one probability per input line.

pairs: {kind, a, b} lines -> P(yes) of a yes/no question.
decisions: build_decisions.cjs lines, grouped -> the probability the model gives each line's option when
the group is asked as one choice question (queries get a "none of them" option)."""
import json, sys
client, url, temperature, mode, path = sys.argv[1:6]; wording = sys.argv[6] if len(sys.argv) > 6 else "en"
sys.path.insert(0, client)
from jevk5.gguf import JevK5GGUF
model = JevK5GGUF(url, temperature=float(temperature))
PAIRS = {
    "en": {"about": ("Someone asks for a kind of thing and an app has stored a value. Is the stored value what is asked for? True when it is the same thing said differently, a specific case of what is asked, or a broader category that includes it. False when it is a different thing of the same family or only related to it.", ("asked_for", "stored_value")),
           "refers": ("Two apps each wrote a name in their own way. Do both names refer to the same person, place or thing?", ("one_app_wrote", "another_app_wrote"))},
    "ca": {"about": ("Algú demana una mena de cosa i una eina té un valor guardat. El valor guardat és el que es demana? És cert quan és la mateixa cosa dita d'una altra manera, un cas concret del que es demana, o una categoria més àmplia que ho inclou. És fals quan és una altra cosa de la mateixa família o només hi té relació.", ("es_demana", "valor_guardat")),
           "refers": ("Dues eines han escrit un nom cadascuna a la seva manera. Els dos noms parlen de la mateixa persona, lloc o cosa?", ("una_eina_diu", "una_altra_diu"))},
}
rows = [json.loads(l) for l in open(path)]
if mode == "fits":
    # each line is [condition, record as JSON]: does the condition, written in words, hold for the record?
    for condition, row in rows:
        question = {"type": "noul", "instructions": "Does this statement hold for the record? Statement: " + condition,
                    "criteria": {"true": "the statement holds for this record", "false": "the statement does not hold for this record"}}
        print(model.decide(json.loads(row), question)["noul"], flush=True)
elif mode == "pairs":
    for r in rows:
        instructions, (ka, kb) = PAIRS[wording][r["kind"]]
        print(model.decide({ka: r["a"], kb: r["b"]}, {"type": "noul", "instructions": instructions})["noul"], flush=True)
else:
    groups, order = {}, []
    for r in rows:
        if r["group"] not in groups: groups[r["group"]] = []; order.append(r["group"])
        groups[r["group"]].append(r)
    for g in order:
        options = groups[g]; query = options[0]["task"] == "query"
        criteria = {"o%d" % i: o["b"] for i, o in enumerate(options)}
        if query: criteria["none"] = "None of these queries holds what is asked."
        instructions = "An app asks a question (in Catalan) and wants the listed answer fields. Which query of the installed tools holds the records needed to answer it?" if query else "An app asks a question (in Catalan). How is this answer field computed from the records?"
        probs = model.decide(options[0]["a"], {"type": "choice", "instructions": instructions, "criteria": criteria})["probabilities"]
        for i in range(len(options)): print(probs["o%d" % i], flush=True)
