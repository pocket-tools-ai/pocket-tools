"""run_nli.py <model dir> <pairs.jsonl>: P(entailment), against contradiction, that the stored value is what is asked."""
import json, sys, torch
from transformers import AutoTokenizer, AutoModelForSequenceClassification
model_dir, pairs_path = sys.argv[1:3]
tok = AutoTokenizer.from_pretrained(model_dir); m = AutoModelForSequenceClassification.from_pretrained(model_dir).eval()
ids = {v.lower(): k for k, v in m.config.id2label.items()}
for line in open(pairs_path):
    pair = json.loads(line)
    if pair["kind"] == "about": premise, hypothesis = pair["b"], "Això és: %s." % pair["a"]
    else: premise, hypothesis = "Aquesta persona, lloc o cosa es diu %s." % pair["a"], "Aquesta persona, lloc o cosa es diu %s." % pair["b"]
    with torch.no_grad(): z = m(**tok(premise, hypothesis, return_tensors="pt", truncation=True)).logits[0]
    print(torch.softmax(z[[ids["entailment"], ids["contradiction"]]], -1)[0].item(), flush=True)
