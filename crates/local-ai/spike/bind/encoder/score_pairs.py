"""score_pairs.py <model dir> <pairs.jsonl>: P(yes) per {a, b} pair, a line each."""
import json, sys, torch
from transformers import AutoTokenizer, AutoModelForSequenceClassification
model_dir, pairs_path = sys.argv[1:3]
device = "cuda" if torch.cuda.is_available() else "cpu"
tok = AutoTokenizer.from_pretrained(model_dir); m = AutoModelForSequenceClassification.from_pretrained(model_dir).float().to(device).eval()
ids = {v.lower(): k for k, v in m.config.id2label.items()}
rows = [json.loads(l) for l in open(pairs_path)]
for i in range(0, len(rows), 64):
    batch = rows[i:i + 64]
    with torch.no_grad(): z = m(**tok([r["a"] for r in batch], [r["b"] for r in batch], return_tensors="pt", padding=True, truncation=True, max_length=192).to(device)).logits
    for p in torch.softmax(z[:, [ids["entailment"], ids["contradiction"]]], -1)[:, 0].tolist(): print(p, flush=True)
