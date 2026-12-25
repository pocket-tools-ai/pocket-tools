"""run_gliner.py <model dir> <pairs.jsonl> <wording>: P(yes) per pair."""
import json, sys
from gliner2 import AutoExtractor
model_dir, pairs_path, wording = sys.argv[1:4]
W = {
  "en": {"about": ("Asked for: {a}. Stored value: {b}.", "the stored value is what is asked for", "the stored value is something else"),
         "refers": ("One app says: {a}. Another app says: {b}.", "both names are the same person, place or thing", "they are different people, places or things")},
  "ca": {"about": ("Es demana: {a}. Valor guardat: {b}.", "el valor guardat és el que es demana", "el valor guardat és una altra cosa"),
         "refers": ("Una eina diu: {a}. Una altra diu: {b}.", "els dos noms són la mateixa persona, lloc o cosa", "són persones, llocs o coses diferents")},
}
m = AutoExtractor.from_pretrained(model_dir)
for line in open(pairs_path):
    pair = json.loads(line)
    text, yes, no = W[wording][pair["kind"]]
    got = m.classify_text(text.format(a=pair["a"], b=pair["b"]), {"match": [yes, no]}, include_confidence=True)["match"]
    print(got["confidence"] if got["label"] == yes else 1 - got["confidence"], flush=True)
