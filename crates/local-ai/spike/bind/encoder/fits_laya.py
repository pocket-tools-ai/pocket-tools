"""fits_laya.py <laya code dir> <model dir> <fits.jsonl>: P(the condition holds for the record), a line each.
Each input line is [condition, record as JSON]."""
import json, sys
code, model_dir, path = sys.argv[1:4]
sys.path.insert(0, code)
from rl_agent_api import RLAgent
agent = RLAgent(model_dir)
for line in open(path):
    condition, row = json.loads(line)
    question = {"type": "noul", "instructions": "Aquesta afirmació és certa per a aquest registre? Afirmació: " + condition,
                "criteria": {"true": "l'afirmació és certa per a aquest registre", "false": "l'afirmació no és certa per a aquest registre"}}
    print(agent.system_one(json.loads(row), {"q": question})["answers"]["q"]["noul"], flush=True)
