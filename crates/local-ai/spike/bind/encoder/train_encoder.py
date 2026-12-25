"""train_encoder.py <base model dir> <train.jsonl> <out dir> [epochs]: fine-tunes an NLI encoder to judge
whether two short texts match (entailment = yes, contradiction = no), leaving out pairs that are in a test."""
import json, random, sys, torch
from transformers import AutoTokenizer, AutoModelForSequenceClassification
base, train_path, out = sys.argv[1:4]; epochs = int(sys.argv[4]) if len(sys.argv) > 4 else 3
random.seed(0); torch.manual_seed(0)
def texts(pair):
    if pair["kind"] == "about": return pair["b"], "Això és: %s." % pair["a"]
    return "Aquesta persona, lloc o cosa es diu %s." % pair["a"], "Aquesta persona, lloc o cosa es diu %s." % pair["b"]
held = set()
for t in ("words.jsonl", "names.jsonl"):
    for line in open(t): x = json.loads(line); held.add((x["a"].lower(), x["b"].lower()))
rows = [json.loads(l) for l in open(train_path)]
rows = [r for r in rows if (str(r["a"]).lower(), str(r["b"]).lower()) not in held]
tok = AutoTokenizer.from_pretrained(base); m = AutoModelForSequenceClassification.from_pretrained(base).float().cuda()
ids = {v.lower(): k for k, v in m.config.id2label.items()}
for p in m.get_input_embeddings().parameters(): p.requires_grad = False
opt = torch.optim.AdamW([p for p in m.parameters() if p.requires_grad], lr=2e-5, weight_decay=0.01)
steps = epochs * ((len(rows) + 31) // 32); sched = torch.optim.lr_scheduler.OneCycleLR(opt, 2e-5, total_steps=steps, pct_start=0.1, anneal_strategy="linear")
m.train(); step = 0
for epoch in range(epochs):
    random.shuffle(rows)
    for i in range(0, len(rows), 32):
        batch = rows[i:i + 32]; pre, hyp = zip(*[texts(r) for r in batch])
        enc = tok(list(pre), list(hyp), return_tensors="pt", padding=True, truncation=True, max_length=96).to("cuda")
        z = m(**enc).logits[:, [ids["entailment"], ids["contradiction"]]]
        loss = torch.nn.functional.cross_entropy(z, torch.tensor([0 if r["label"] == "yes" else 1 for r in batch]).cuda())
        loss.backward(); torch.nn.utils.clip_grad_norm_(m.parameters(), 1.0); opt.step(); sched.step(); opt.zero_grad(); step += 1
        if step <= 5 or step % 50 == 0: print("step %d/%d loss %.4f" % (step, steps, loss.item()), flush=True)
m.save_pretrained(out); tok.save_pretrained(out); print("trained on", len(rows))
