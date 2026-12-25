"""run_laya.py <laya code dir> <model dir> <pairs.jsonl> <wording>: P(yes) per pair, one per line."""
import json, sys
code, model_dir, pairs_path, wording = sys.argv[1:5]
sys.path.insert(0, code)
from rl_agent_api import RLAgent

WORDINGS = {
    "en": {
        "about": ("Someone asks for a kind of thing and an app has stored a value. Is the stored value what is asked for? True when it is the same thing said differently, a specific case of what is asked, or a broader category that includes it. False when it is a different thing of the same family or only related.",
                  {"true": "the stored value is what is asked for", "false": "it is something else"}),
        "refers": ("Two apps each wrote a name in their own way. Do both names refer to the same person, place or thing?",
                   {"true": "they are the same person, place or thing", "false": "they are different"}),
    },
    "ca": {
        "about": ("Algú demana una mena de cosa i una eina té un valor guardat. El valor guardat és el que es demana? És cert quan és la mateixa cosa dita d'una altra manera, un cas concret del que es demana, o una categoria més àmplia que ho inclou. És fals quan és una altra cosa de la mateixa família o només hi té relació.",
                  {"true": "el valor guardat és el que es demana", "false": "és una altra cosa"}),
        "refers": ("Dues eines han escrit un nom cadascuna a la seva manera. Els dos noms parlen de la mateixa persona, lloc o cosa?",
                   {"true": "són la mateixa persona, lloc o cosa", "false": "són diferents"}),
    },
}
STATE = {"about": ("asked", "stored"), "refers": ("one_app_says", "another_app_says")}
agent = RLAgent(model_dir)
for line in open(pairs_path):
    pair = json.loads(line)
    instructions, criteria = WORDINGS[wording][pair["kind"]]
    ka, kb = STATE[pair["kind"]]
    answer = agent.system_one({ka: pair["a"], kb: pair["b"]}, {"q": {"type": "noul", "instructions": instructions, "criteria": criteria}})
    print(answer["answers"]["q"]["noul"], flush=True)
